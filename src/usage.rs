use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MeterStatus {
    Ok,
    RateLimited,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meter {
    pub status: MeterStatus,
    pub percent: f64,
    #[serde(rename = "resetsAt")]
    pub resets_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub rolling: Meter,
    pub weekly: Meter,
    pub monthly: Meter,
}

#[derive(Deserialize)]
struct UsageEnvelope {
    usage: Usage,
}

/// 解析 `GET /…/v1/usage` 的响应体。任何缺字段、未知状态、非法时间或
/// percent 越界都会整体失败，调用方保留上一次成功数据。
pub fn parse_usage(body: &str) -> Result<Usage, String> {
    let envelope: UsageEnvelope =
        serde_json::from_str(body).map_err(|err| format!("用量响应格式异常：{err}"))?;
    let usage = envelope.usage;
    for meter in [&usage.rolling, &usage.weekly, &usage.monthly] {
        if !meter.percent.is_finite() || !(0.0..=100.0).contains(&meter.percent) {
            return Err("用量响应格式异常：percent 超出 0–100。".to_string());
        }
    }
    Ok(usage)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Ok,
    Warning,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AggStatus {
    Ok,
    High,
    Limited,
}

/// 剩余百分比：限流按 0 处理，否则对 100 - percent 向下取整。
pub fn remaining_percent(m: &Meter) -> u8 {
    if m.status == MeterStatus::RateLimited {
        return 0;
    }
    (100.0 - m.percent).floor().clamp(0.0, 100.0) as u8
}

pub fn severity(m: &Meter) -> Severity {
    if m.status == MeterStatus::RateLimited || m.percent >= 100.0 {
        Severity::Danger
    } else if m.percent >= 80.0 {
        Severity::Warning
    } else {
        Severity::Ok
    }
}

pub fn aggregate_status(u: &Usage) -> AggStatus {
    let meters = [&u.rolling, &u.weekly, &u.monthly];
    if meters
        .iter()
        .any(|m| m.status == MeterStatus::RateLimited || m.percent >= 100.0)
    {
        AggStatus::Limited
    } else if meters.iter().any(|m| m.percent >= 80.0) {
        AggStatus::High
    } else {
        AggStatus::Ok
    }
}

/// 距重置时间的天数，向上取整，过期返回 0。
pub fn days_left(reset: DateTime<Utc>, now: DateTime<Utc>) -> i64 {
    if reset <= now {
        return 0;
    }
    let seconds = (reset - now).num_seconds();
    (seconds + 86_399) / 86_400
}

pub fn format_duration(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds < 60 {
        format!("{seconds} 秒")
    } else if seconds < 3_600 {
        format!("{} 分", seconds / 60)
    } else if seconds < 86_400 {
        let hours = seconds / 3_600;
        let minutes = (seconds % 3_600) / 60;
        if minutes == 0 {
            format!("{hours} 小时")
        } else {
            format!("{hours} 小时 {minutes} 分")
        }
    } else {
        let days = seconds / 86_400;
        let hours = (seconds % 86_400) / 3_600;
        if hours == 0 {
            format!("{days} 天")
        } else {
            format!("{days} 天 {hours} 小时")
        }
    }
}

pub fn format_reset_relative(reset: DateTime<Utc>, now: DateTime<Utc>) -> String {
    if reset <= now {
        return "等待重置".to_string();
    }
    format!("{}后重置", format_duration((reset - now).num_seconds()))
}

pub fn format_local(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local)
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

pub fn format_clock(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local).format("%H:%M").to_string()
}

/// 主界面剩余额度文案；限流或 100% 显示“已用尽”。
pub fn remaining_text(m: &Meter) -> String {
    if m.status == MeterStatus::RateLimited || m.percent >= 100.0 {
        "已用尽".to_string()
    } else {
        format!("剩余 {}%", remaining_percent(m))
    }
}

/// 头部 / 侧栏状态文案，按计划规定的优先级判定。
pub fn status_text(usage: Option<&Usage>, error: Option<&str>, fetching: bool) -> &'static str {
    match usage {
        None => {
            if fetching {
                "获取中"
            } else if error.is_some() {
                "未连接"
            } else {
                "等待数据"
            }
        }
        Some(u) => {
            if error.is_some() {
                "更新失败"
            } else {
                match aggregate_status(u) {
                    AggStatus::Limited => "已限流",
                    AggStatus::High => "用量偏高",
                    AggStatus::Ok => "正常",
                }
            }
        }
    }
}

pub fn rolling_subtitle(m: &Meter, now: DateTime<Utc>) -> String {
    let clock = format_clock(m.resets_at);
    let relative = format_reset_relative(m.resets_at, now);
    if m.percent == 0.0 {
        format!("5 小时额度未使用 · {clock} · {relative}")
    } else {
        format!("已用 {}% · {clock} · {relative}", m.percent)
    }
}

pub fn weekly_subtitle(m: &Meter, now: DateTime<Utc>) -> String {
    format!(
        "已用 {}% · {} · {}",
        m.percent,
        format_local(m.resets_at),
        format_reset_relative(m.resets_at, now)
    )
}

pub fn monthly_subtitle(m: &Meter) -> String {
    format!("已用 {}% · 本期额度", m.percent)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "usage": {
        "rolling": { "status": "ok", "percent": 30, "resetsAt": "2026-11-21T15:00:00.000Z" },
        "weekly": { "status": "rate-limited", "percent": 100, "resetsAt": "2026-11-23T00:00:00.000Z" },
        "monthly": { "status": "ok", "percent": 50, "resetsAt": "2026-12-01T00:00:00.000Z" }
      }
    }"#;

    fn utc(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    #[test]
    fn parses_documented_sample() {
        let usage = parse_usage(SAMPLE).unwrap();
        assert_eq!(usage.rolling.status, MeterStatus::Ok);
        assert_eq!(usage.rolling.percent, 30.0);
        assert_eq!(usage.weekly.status, MeterStatus::RateLimited);
        assert_eq!(usage.weekly.percent, 100.0);
        assert_eq!(usage.monthly.percent, 50.0);
        assert_eq!(remaining_percent(&usage.rolling), 70);
        assert_eq!(remaining_percent(&usage.weekly), 0);
        assert_eq!(remaining_percent(&usage.monthly), 50);
        assert_eq!(aggregate_status(&usage), AggStatus::Limited);
    }

    #[test]
    fn rejects_percent_above_range() {
        let body = SAMPLE.replace("\"percent\": 50", "\"percent\": 101");
        let err = parse_usage(&body).unwrap_err();
        assert_eq!(err, "用量响应格式异常：percent 超出 0–100。");
    }

    #[test]
    fn rejects_unknown_status() {
        let body = SAMPLE.replace("\"status\": \"ok\"", "\"status\": \"weird\"");
        assert!(parse_usage(&body).is_err());
    }

    #[test]
    fn rejects_missing_weekly() {
        let body = r#"{
          "usage": {
            "rolling": { "status": "ok", "percent": 30, "resetsAt": "2026-11-21T15:00:00.000Z" },
            "monthly": { "status": "ok", "percent": 50, "resetsAt": "2026-12-01T00:00:00.000Z" }
          }
        }"#;
        assert!(parse_usage(body).is_err());
    }

    #[test]
    fn days_left_ceils_and_clamps() {
        assert_eq!(
            days_left(utc("2026-12-19T08:00:00Z"), utc("2026-12-01T00:00:00Z")),
            19
        );
        assert_eq!(
            days_left(utc("2026-12-01T00:00:00Z"), utc("2026-12-19T08:00:00Z")),
            0
        );
    }

    #[test]
    fn formats_durations_at_boundaries() {
        assert_eq!(format_duration(0), "0 秒");
        assert_eq!(format_duration(59), "59 秒");
        assert_eq!(format_duration(60), "1 分");
        assert_eq!(format_duration(3661), "1 小时 1 分");
        assert_eq!(format_duration(86400), "1 天");
        assert_eq!(format_duration(90061), "1 天 1 小时");
        assert_eq!(format_duration(3600), "1 小时");
        assert_eq!(format_duration(-5), "0 秒");
    }

    #[test]
    fn reset_relative_handles_expired() {
        assert_eq!(
            format_reset_relative(utc("2026-01-01T00:00:00Z"), utc("2026-01-02T00:00:00Z")),
            "等待重置"
        );
        assert_eq!(
            format_reset_relative(utc("2026-01-02T00:00:00Z"), utc("2026-01-01T00:00:00Z")),
            "1 天后重置"
        );
    }

    #[test]
    fn severity_and_aggregate_follow_thresholds() {
        let base = parse_usage(SAMPLE).unwrap();
        let mut usage = base.clone();
        usage.weekly.status = MeterStatus::Ok;
        usage.weekly.percent = 79.0;
        assert_eq!(aggregate_status(&usage), AggStatus::Ok);
        usage.weekly.percent = 80.0;
        assert_eq!(aggregate_status(&usage), AggStatus::High);
        assert_eq!(severity(&usage.weekly), Severity::Warning);
        usage.weekly.percent = 100.0;
        assert_eq!(aggregate_status(&usage), AggStatus::Limited);
        assert_eq!(severity(&usage.weekly), Severity::Danger);
    }

    #[test]
    fn status_text_priority() {
        let usage = parse_usage(SAMPLE).unwrap();
        assert_eq!(status_text(None, None, true), "获取中");
        assert_eq!(status_text(None, Some("x"), false), "未连接");
        assert_eq!(status_text(None, None, false), "等待数据");
        assert_eq!(status_text(Some(&usage), Some("x"), false), "更新失败");
        assert_eq!(status_text(Some(&usage), None, true), "已限流");
    }

    #[test]
    fn remaining_text_marks_exhausted() {
        let usage = parse_usage(SAMPLE).unwrap();
        assert_eq!(remaining_text(&usage.rolling), "剩余 70%");
        assert_eq!(remaining_text(&usage.weekly), "已用尽");
        assert_eq!(remaining_text(&usage.monthly), "剩余 50%");
    }
}
