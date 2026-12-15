//! 服务快照：把应用内的账户适配成与提供商无关的 UI 数据模型。
//!
//! 新平台只需构造同样的 `ServiceSnapshot`，面板代码无需改动。

use chrono::{DateTime, Local, Utc};

use crate::app::Account;
use crate::usage::{self, AggStatus, Meter, MeterStatus, Severity};

/// 服务整体健康度，决定状态点与文字颜色。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServiceHealth {
    Ok,
    Warning,
    Limited,
    Offline,
    Pending,
}

/// 单档配额的展示数据。
#[derive(Clone)]
pub struct MeterView {
    /// 档位名：5 小时 / 每周 / 月度。
    pub label: &'static str,
    /// 已用百分比，限流时固定为 100。
    pub used_percent: u8,
    /// 剩余百分比，沿用 `usage::remaining_percent`。
    pub remaining_percent: u8,
    pub health: ServiceHealth,
    /// 例如「2 小时 59 分后重置」。
    pub reset_text: String,
    /// 距重置天数。
    pub reset_days: i64,
}

/// 单个服务的完整快照。
#[derive(Clone)]
pub struct ServiceSnapshot {
    pub id: u64,
    pub name: String,
    /// 套餐标签，当前固定为 `Go`。
    pub plan: &'static str,
    pub health: ServiceHealth,
    pub status: &'static str,
    /// 已用百分比最高的档位；平手保留更靠后的档位。
    pub hero_index: Option<usize>,
    /// 固定顺序 rolling / weekly / monthly，无数据时为空。
    pub meters: Vec<MeterView>,
    pub updated: String,
    pub cached: bool,
    pub error: Option<String>,
    pub fetching: bool,
    /// API 暂未提供，保留字段供后续数据源填充。
    pub today_tokens: Option<u64>,
    pub today_cost: Option<f64>,
    /// API 暂未提供，保留字段供后续数据源填充。
    pub week_tokens: Option<u64>,
    pub week_cost: Option<f64>,
}

/// 收起态最多展示的环形进度条数量。
pub const RING_MAX: usize = 5;

/// 全部账户的月额度总体状态，决定胶囊左侧状态点颜色。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuotaState {
    /// 至少一个账户的月度额度仍有剩余。
    Available,
    /// 所有有月度数据的账户都已用完。
    Exhausted,
    /// 没有任何账户拿到月度数据。
    Unknown,
}

/// 收起态胶囊里的一个账户环形进度；`name` 同时用于无障碍标签区分账户。
#[derive(Clone)]
pub struct CollapsedRing {
    pub name: String,
    pub remaining_percent: u8,
    pub health: ServiceHealth,
}

/// 按输入顺序为每个账户生成快照。
pub fn snapshots(accounts: &[Account]) -> Vec<ServiceSnapshot> {
    accounts.iter().map(snapshot).collect()
}

/// 有月度数据的账户全部保留（用完的也会显示，环以红色标记），
/// 按剩余降序、最多 5 个。
pub fn collapsed_rings(accounts: &[Account]) -> Vec<CollapsedRing> {
    let snaps = snapshots(accounts);
    let mut rows: Vec<(usize, u8)> = snaps
        .iter()
        .enumerate()
        .filter_map(|(index, snapshot)| {
            let monthly = snapshot.meters.get(2)?;
            Some((index, monthly.remaining_percent))
        })
        .collect();
    // 稳定排序：剩余相同的账户保持原有顺序。
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    rows.truncate(RING_MAX);
    rows.into_iter()
        .map(|(index, remaining_percent)| CollapsedRing {
            name: snaps[index].name.clone(),
            remaining_percent,
            health: snaps[index].meters[2].health,
        })
        .collect()
}

/// 任一月度额度仍有剩余 → `Available`；否则若有任何月度数据 → `Exhausted`；
/// 否则 `Unknown`。
pub fn quota_state(accounts: &[Account]) -> QuotaState {
    let snaps = snapshots(accounts);
    let mut any_monthly = false;
    for snapshot in &snaps {
        let Some(monthly) = snapshot.meters.get(2) else {
            continue;
        };
        any_monthly = true;
        if monthly.remaining_percent != 0 {
            return QuotaState::Available;
        }
    }
    if any_monthly {
        QuotaState::Exhausted
    } else {
        QuotaState::Unknown
    }
}

fn snapshot(account: &Account) -> ServiceSnapshot {
    let now = Utc::now();
    let (meters, hero_index) = match &account.usage {
        Some(u) => (meter_views(u, now), hero_index(u)),
        None => (Vec::new(), None),
    };
    let health = if account.error.is_some() {
        ServiceHealth::Offline
    } else {
        match &account.usage {
            Some(u) => match usage::aggregate_status(u) {
                AggStatus::Limited => ServiceHealth::Limited,
                AggStatus::High => ServiceHealth::Warning,
                AggStatus::Ok => ServiceHealth::Ok,
            },
            None => ServiceHealth::Pending,
        }
    };

    ServiceSnapshot {
        id: account.id,
        name: account.name.clone(),
        plan: "Go",
        health,
        status: usage::status_text(
            account.usage.as_ref(),
            account.error.as_deref(),
            account.fetching,
        ),
        hero_index,
        meters,
        updated: updated_text(account),
        cached: account.from_cache && !account.fetching,
        error: account.error.clone(),
        fetching: account.fetching,
        today_tokens: None,
        today_cost: None,
        week_tokens: None,
        week_cost: None,
    }
}

fn meter_views(usage: &usage::Usage, now: DateTime<Utc>) -> Vec<MeterView> {
    let tiers = [
        ("5 小时", &usage.rolling),
        ("每周", &usage.weekly),
        ("月度", &usage.monthly),
    ];
    tiers
        .into_iter()
        .map(|(label, meter)| meter_view(label, meter, now))
        .collect()
}

fn meter_view(label: &'static str, meter: &Meter, now: DateTime<Utc>) -> MeterView {
    MeterView {
        label,
        used_percent: used_percent(meter),
        remaining_percent: usage::remaining_percent(meter),
        health: health_of(meter),
        reset_text: usage::format_reset_relative(meter.resets_at, now),
        reset_days: usage::days_left(meter.resets_at, now),
    }
}

/// 限流时强制 100，其余取四舍五入后夹到 0–100。
fn used_percent(meter: &Meter) -> u8 {
    if meter.status == MeterStatus::RateLimited {
        return 100;
    }
    meter.percent.round().clamp(0.0, 100.0) as u8
}

fn health_of(meter: &Meter) -> ServiceHealth {
    match usage::severity(meter) {
        Severity::Ok => ServiceHealth::Ok,
        Severity::Warning => ServiceHealth::Warning,
        Severity::Danger => ServiceHealth::Limited,
    }
}

/// 先取月度，再依次比较每周与 5 小时；平手保留更靠后的档位。
fn hero_index(usage: &usage::Usage) -> Option<usize> {
    let mut index = 2;
    let mut best = usage.monthly.percent;
    if usage.weekly.percent > best {
        best = usage.weekly.percent;
        index = 1;
    }
    if usage.rolling.percent > best {
        index = 0;
    }
    Some(index)
}

fn updated_text(account: &Account) -> String {
    if account.fetching {
        return "正在更新…".to_string();
    }
    if let Some(dt) = account.last_updated {
        let seconds = (Local::now() - dt).num_seconds().max(0);
        if seconds < 60 {
            "刚刚更新".to_string()
        } else if seconds < 3_600 {
            format!("{} 分钟前", seconds / 60)
        } else {
            format!("{} 小时前", seconds / 3_600)
        }
    } else if account.error.is_some() {
        "连接失败".to_string()
    } else {
        "等待数据".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{parse_usage, Usage};

    fn usage_with(rolling: &str, weekly: &str, monthly: &str) -> Usage {
        let body =
            format!(r#"{{"usage":{{"rolling":{rolling},"weekly":{weekly},"monthly":{monthly}}}}}"#);
        parse_usage(&body).expect("示例用量应可解析")
    }

    fn meter_json(status: &str, percent: u8) -> String {
        format!(r#"{{"status":"{status}","percent":{percent},"resetsAt":"2026-12-10T18:00:00Z"}}"#)
    }

    fn account(usage: Option<Usage>, error: Option<&str>) -> Account {
        Account {
            id: 7,
            name: "WorkBuddy".to_string(),
            api_key_enc: String::new(),
            key: Some("key".to_string()),
            usage,
            last_updated: None,
            from_cache: false,
            error: error.map(str::to_string),
            auth_blocked: false,
            fetching: false,
            revision: 0,
            preferred_path: 0,
        }
    }

    #[test]
    fn snapshot_prefers_monthly_on_tie() {
        let usage = usage_with(
            &meter_json("ok", 10),
            &meter_json("ok", 90),
            &meter_json("ok", 90),
        );
        let snapshot = &snapshots(&[account(Some(usage), None)])[0];
        assert_eq!(snapshot.hero_index, Some(2));
        assert_eq!(snapshot.health, ServiceHealth::Warning);
        assert_eq!(snapshot.status, "用量偏高");
        assert_eq!(snapshot.meters.len(), 3);
        assert_eq!(snapshot.meters[1].used_percent, 90);
        assert_eq!(snapshot.plan, "Go");
    }

    #[test]
    fn snapshot_marks_rate_limited_monthly() {
        let usage = usage_with(
            &meter_json("ok", 10),
            &meter_json("ok", 20),
            &meter_json("rate-limited", 100),
        );
        let snapshot = &snapshots(&[account(Some(usage), None)])[0];
        let monthly = &snapshot.meters[2];
        assert_eq!(monthly.used_percent, 100);
        assert_eq!(monthly.remaining_percent, 0);
        assert_eq!(monthly.health, ServiceHealth::Limited);
        assert_eq!(snapshot.health, ServiceHealth::Limited);
        assert_eq!(snapshot.status, "已限流");
    }

    #[test]
    fn snapshot_reports_offline_with_cached_data() {
        let usage = usage_with(
            &meter_json("ok", 10),
            &meter_json("ok", 20),
            &meter_json("ok", 30),
        );
        let mut acc = account(Some(usage), Some("boom"));
        acc.from_cache = true;
        let snapshot = &snapshots(&[acc])[0];
        assert_eq!(snapshot.health, ServiceHealth::Offline);
        assert_eq!(snapshot.meters.len(), 3);
        assert_eq!(snapshot.status, "更新失败");
        assert!(snapshot.cached);
        assert_eq!(snapshot.error.as_deref(), Some("boom"));
    }

    #[test]
    fn snapshot_fixture_payload_maps_monthly_hero() {
        // 与 `OPENCODE_GO_MONITOR_FIXTURE` 调试文件完全一致的载荷。
        let payload = r#"{"usage":{"rolling":{"status":"ok","percent":30,"resetsAt":"2026-12-10T18:00:00Z"},"weekly":{"status":"ok","percent":55,"resetsAt":"2026-12-14T00:00:00Z"},"monthly":{"status":"ok","percent":76,"resetsAt":"2026-12-29T00:00:00Z"}}}"#;
        let usage = parse_usage(payload).expect("调试载荷应可解析");
        let snapshot = &snapshots(&[account(Some(usage), None)])[0];
        assert_eq!(snapshot.hero_index, Some(2));
        assert_eq!(snapshot.meters.len(), 3);
        assert_eq!(snapshot.meters[0].label, "5 小时");
        assert_eq!(snapshot.meters[0].used_percent, 30);
        assert_eq!(snapshot.meters[1].used_percent, 55);
        assert_eq!(snapshot.meters[2].label, "月度");
        assert_eq!(snapshot.meters[2].used_percent, 76);
        assert_eq!(snapshot.meters[2].remaining_percent, 24);
        assert_eq!(snapshot.status, "正常");
        assert_eq!(snapshot.health, ServiceHealth::Ok);
        assert!(snapshot.today_tokens.is_none() && snapshot.today_cost.is_none());
    }

    #[test]
    fn snapshot_without_usage_is_pending() {
        let snapshot = &snapshots(&[account(None, None)])[0];
        assert_eq!(snapshot.hero_index, None);
        assert!(snapshot.meters.is_empty());
        assert_eq!(snapshot.status, "等待数据");
        assert_eq!(snapshot.health, ServiceHealth::Pending);
        assert_eq!(snapshot.updated, "等待数据");
    }

    #[test]
    fn snapshot_fetching_state_is_not_cached() {
        let mut acc = account(None, None);
        acc.fetching = true;
        acc.from_cache = true;
        let snapshot = &snapshots(&[acc])[0];
        assert_eq!(snapshot.updated, "正在更新…");
        assert!(!snapshot.cached);
    }

    fn monthly_account(id: u64, name: &str, remaining: u8) -> Account {
        let usage = usage_with(
            &meter_json("ok", 0),
            &meter_json("ok", 0),
            &meter_json("ok", 100 - remaining),
        );
        let mut acc = account(Some(usage), None);
        acc.id = id;
        acc.name = name.to_string();
        acc
    }

    #[test]
    fn collapsed_rings_sort_by_remaining_and_limit_to_five() {
        let accounts: Vec<Account> = [89u8, 87, 0, 55, 100, 75]
            .iter()
            .enumerate()
            .map(|(index, remaining)| {
                monthly_account(index as u64, &format!("账户{index}"), *remaining)
            })
            .collect();
        let rings = collapsed_rings(&accounts);
        assert_eq!(rings.len(), RING_MAX);
        assert_eq!(
            rings
                .iter()
                .map(|ring| ring.remaining_percent)
                .collect::<Vec<_>>(),
            vec![100, 89, 87, 75, 55]
        );
        assert_eq!(
            rings
                .iter()
                .map(|ring| ring.name.as_str())
                .collect::<Vec<_>>(),
            vec!["账户4", "账户0", "账户1", "账户5", "账户3"]
        );
        // 剩余为 0 的账户（下标 2）因 5 个上限被挤掉，而非被过滤。
        assert!(rings.iter().all(|ring| ring.name != "账户2"));
        assert_eq!(rings[0].health, ServiceHealth::Ok);
    }

    #[test]
    fn collapsed_rings_keep_exhausted_accounts() {
        let accounts: Vec<Account> = [89u8, 87, 0, 15]
            .iter()
            .enumerate()
            .map(|(index, remaining)| {
                monthly_account(index as u64, &format!("账户{index}"), *remaining)
            })
            .collect();
        let rings = collapsed_rings(&accounts);
        assert_eq!(rings.len(), 4);
        assert_eq!(
            rings
                .iter()
                .map(|ring| ring.remaining_percent)
                .collect::<Vec<_>>(),
            vec![89, 87, 15, 0]
        );
        // 用完的账户保留在末尾，以红色环标记。
        assert_eq!(rings[3].name, "账户2");
        assert_eq!(rings[3].remaining_percent, 0);
    }

    #[test]
    fn collapsed_rings_skip_missing_usage() {
        let missing = account(None, None);
        assert!(collapsed_rings(&[missing]).is_empty());

        let limited = {
            let usage = usage_with(
                &meter_json("ok", 0),
                &meter_json("ok", 0),
                &meter_json("rate-limited", 100),
            );
            account(Some(usage), None)
        };
        let rings = collapsed_rings(&[limited]);
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].remaining_percent, 0);
        assert_eq!(rings[0].health, ServiceHealth::Limited);
    }

    #[test]
    fn collapsed_rings_keep_account_order_on_tie() {
        let accounts = vec![monthly_account(11, "A", 60), monthly_account(22, "B", 60)];
        let rings = collapsed_rings(&accounts);
        assert_eq!(
            rings
                .iter()
                .map(|ring| ring.name.as_str())
                .collect::<Vec<_>>(),
            vec!["A", "B"]
        );
    }

    #[test]
    fn quota_state_available_when_any_remaining() {
        let accounts: Vec<Account> = [89u8, 87, 0, 15]
            .iter()
            .enumerate()
            .map(|(index, remaining)| {
                monthly_account(index as u64, &format!("账户{index}"), *remaining)
            })
            .collect();
        assert_eq!(quota_state(&accounts), QuotaState::Available);
    }

    #[test]
    fn quota_state_exhausted_when_all_zero() {
        let limited = usage_with(
            &meter_json("ok", 0),
            &meter_json("ok", 0),
            &meter_json("rate-limited", 100),
        );
        let accounts = vec![
            monthly_account(1, "A", 0),
            monthly_account(2, "B", 0),
            account(Some(limited), None),
        ];
        assert_eq!(quota_state(&accounts), QuotaState::Exhausted);
    }

    #[test]
    fn quota_state_unknown_without_monthly_data() {
        assert_eq!(quota_state(&[]), QuotaState::Unknown);
        let accounts = vec![account(None, None), account(None, Some("连接失败"))];
        assert_eq!(quota_state(&accounts), QuotaState::Unknown);
    }

    #[test]
    fn quota_state_exhausted_with_mixed_missing_and_zero() {
        let accounts = vec![account(None, None), monthly_account(9, "耗尽", 0)];
        assert_eq!(quota_state(&accounts), QuotaState::Exhausted);
    }
}
