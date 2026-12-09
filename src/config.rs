use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

use crate::usage::Usage;

const APP_DIR: &str = "OpenCodeGoMonitor";
const FALLBACK_DIR: &str = ".opencode-go-monitor";
const CONFIG_FILE: &str = "config.json";
const CONFIG_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Config {
    pub version: u32,
    pub install_id: String,
    pub selected_account: Option<u64>,
    pub accounts: Vec<AccountConfig>,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    #[serde(default)]
    pub window_w: Option<i32>,
    #[serde(default)]
    pub window_h: Option<i32>,
    #[serde(default)]
    pub popup_open: bool,
    #[serde(default)]
    pub popup_x: Option<i32>,
    #[serde(default)]
    pub popup_y: Option<i32>,
    #[serde(default)]
    pub popup_w: Option<i32>,
    #[serde(default)]
    pub popup_h: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct AccountConfig {
    pub id: u64,
    pub name: String,
    pub api_key_enc: String,
    #[serde(default, deserialize_with = "deserialize_usage_lenient")]
    pub last_usage: Option<Usage>,
    #[serde(default, deserialize_with = "deserialize_datetime_lenient")]
    pub last_updated: Option<DateTime<Utc>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            install_id: String::new(),
            selected_account: None,
            accounts: Vec::new(),
            window_x: None,
            window_y: None,
            window_w: None,
            window_h: None,
            popup_open: false,
            popup_x: None,
            popup_y: None,
            popup_w: None,
            popup_h: None,
        }
    }
}

/// 缓存字段损坏时退化为 None，避免整个配置（含所有 Key）被判为损坏。
fn deserialize_usage_lenient<'de, D>(deserializer: D) -> Result<Option<Usage>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

fn deserialize_datetime_lenient<'de, D>(deserializer: D) -> Result<Option<DateTime<Utc>>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

/// `%APPDATA%\OpenCodeGoMonitor\config.json`，缺失 APPDATA 时回退到
/// `%USERPROFILE%\.opencode-go-monitor\config.json`。
pub fn config_path() -> Option<PathBuf> {
    if let Some(appdata) = env::var_os("APPDATA") {
        return Some(PathBuf::from(appdata).join(APP_DIR).join(CONFIG_FILE));
    }
    if let Some(profile) = env::var_os("USERPROFILE") {
        return Some(PathBuf::from(profile).join(FALLBACK_DIR).join(CONFIG_FILE));
    }
    None
}

pub fn load() -> (Config, Option<String>) {
    match config_path() {
        Some(path) => load_from(&path),
        None => (Config::default(), Some("无法确定配置目录。".to_string())),
    }
}

pub fn save(config: &Config) -> Result<(), String> {
    match config_path() {
        Some(path) => save_to(&path, config),
        None => Err("保存配置失败：无法确定配置目录。".to_string()),
    }
}

pub fn load_from(path: &Path) -> (Config, Option<String>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return (Config::default(), None),
        Err(err) => return (Config::default(), Some(format!("读取配置失败：{err}"))),
    };

    match serde_json::from_str::<Config>(&text) {
        Ok(config) if config.version == CONFIG_VERSION => (config, None),
        _ => {
            backup_corrupt(path);
            (
                Config::default(),
                Some("配置文件损坏，已备份并重置。".to_string()),
            )
        }
    }
}

pub fn save_to(path: &Path, config: &Config) -> Result<(), String> {
    let encoded =
        serde_json::to_string_pretty(config).map_err(|err| format!("保存配置失败：{err}"))?;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|err| format!("保存配置失败：{err}"))?;
        }
    }

    let tmp = tmp_path(path);
    fs::write(&tmp, encoded).map_err(|err| format!("保存配置失败：{err}"))?;
    fs::rename(&tmp, path).map_err(|err| {
        let _ = fs::remove_file(&tmp);
        format!("保存配置失败：{err}")
    })
}

fn tmp_path(path: &Path) -> PathBuf {
    match path.file_name() {
        Some(name) => {
            let mut name = name.to_os_string();
            name.push(".tmp");
            path.with_file_name(name)
        }
        None => path.with_extension("tmp"),
    }
}

fn backup_corrupt(path: &Path) {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = format!(
        "config.corrupt-{}.json",
        Local::now().format("%Y%m%d-%H%M%S")
    );
    let _ = fs::rename(path, parent.join(name));
}

/// 缺失时生成 32 位小写 hex install ID 并写回内存配置。
pub fn ensure_install_id(config: &mut Config) {
    if config.install_id.is_empty() {
        config.install_id = generate_install_id();
    }
}

pub fn generate_install_id() -> String {
    let mut bytes = [0u8; 16];
    if random_fill(&mut bytes) {
        return bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let mix = nanos ^ ((std::process::id() as u128) << 96);
    format!("{mix:032x}")
}

/// 生成不重复的账户 id；BCrypt 失败时用时间纳秒兜底。
pub fn generate_account_id(existing: &[u64]) -> u64 {
    for _ in 0..16 {
        let mut bytes = [0u8; 8];
        if random_fill(&mut bytes) {
            let id = u64::from_ne_bytes(bytes);
            if id != 0 && !existing.contains(&id) {
                return id;
            }
        } else {
            break;
        }
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let mut candidate = nanos ^ ((std::process::id() as u64) << 32);
    while candidate == 0 || existing.contains(&candidate) {
        candidate = candidate.wrapping_add(1);
    }
    candidate
}

fn random_fill(buffer: &mut [u8]) -> bool {
    let status = unsafe { BCryptGenRandom(None, buffer, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    status.0 >= 0
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let path = env::temp_dir().join(format!(
                "opencode-go-monitor-test-{tag}-{}-{nanos}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_usage() -> Usage {
        serde_json::from_str(
            r#"{
              "rolling": { "status": "ok", "percent": 30, "resetsAt": "2026-11-21T15:00:00.000Z" },
              "weekly": { "status": "ok", "percent": 50, "resetsAt": "2026-11-23T00:00:00.000Z" },
              "monthly": { "status": "ok", "percent": 50, "resetsAt": "2026-12-01T00:00:00.000Z" }
            }"#,
        )
        .unwrap()
    }

    fn account(id: u64, name: &str) -> AccountConfig {
        AccountConfig {
            id,
            name: name.to_string(),
            api_key_enc: format!("cipher-{id}"),
            last_usage: None,
            last_updated: None,
        }
    }

    #[test]
    fn default_is_version_one() {
        assert_eq!(Config::default().version, 1);
    }

    #[test]
    fn json_round_trip_preserves_fields() {
        let dir = TempDir::new("roundtrip");
        let path = dir.file("config.json");

        let mut first = account(42, "主账户");
        first.last_usage = Some(sample_usage());
        first.last_updated = Some("2026-11-21T15:00:00Z".parse().unwrap());
        let config = Config {
            version: 1,
            install_id: "0123456789abcdef0123456789abcdef".to_string(),
            selected_account: Some(42),
            accounts: vec![first, account(7, "Backup")],
            window_x: Some(120),
            window_y: Some(-40),
            window_w: Some(1200),
            window_h: Some(800),
            popup_open: true,
            popup_x: Some(900),
            popup_y: Some(120),
            popup_w: Some(420),
            popup_h: Some(560),
        };

        save_to(&path, &config).unwrap();
        let (loaded, warning) = load_from(&path);
        assert!(warning.is_none());
        assert_eq!(loaded, config);
    }

    #[test]
    fn legacy_json_without_new_fields_still_loads() {
        let dir = TempDir::new("legacy");
        let path = dir.file("config.json");
        fs::write(
            &path,
            r#"{
              "version": 1,
              "install_id": "0123456789abcdef0123456789abcdef",
              "selected_account": 7,
              "accounts": [],
              "window_x": 10,
              "window_y": 20
            }"#,
        )
        .unwrap();

        let (loaded, warning) = load_from(&path);
        assert!(warning.is_none(), "unexpected warning: {warning:?}");
        assert_eq!(loaded.window_x, Some(10));
        assert_eq!(loaded.window_y, Some(20));
        assert_eq!(loaded.window_w, None);
        assert_eq!(loaded.window_h, None);
        assert!(!loaded.popup_open);
        assert_eq!(loaded.popup_x, None);
        assert_eq!(loaded.popup_y, None);
        assert_eq!(loaded.popup_w, None);
        assert_eq!(loaded.popup_h, None);
    }

    #[test]
    fn popup_state_round_trips() {
        let dir = TempDir::new("popup");
        let path = dir.file("config.json");

        let config = Config {
            popup_open: true,
            popup_x: Some(1280),
            popup_y: Some(64),
            popup_w: Some(480),
            popup_h: Some(640),
            ..Config::default()
        };
        save_to(&path, &config).unwrap();

        let (loaded, warning) = load_from(&path);
        assert!(warning.is_none());
        assert!(loaded.popup_open);
        assert_eq!(loaded.popup_x, Some(1280));
        assert_eq!(loaded.popup_y, Some(64));
        assert_eq!(loaded.popup_w, Some(480));
        assert_eq!(loaded.popup_h, Some(640));
        assert_eq!(loaded, config);
    }

    #[test]
    fn lenient_cache_fields_do_not_break_config() {
        let dir = TempDir::new("lenient");
        let path = dir.file("config.json");

        let config = Config {
            version: 1,
            install_id: "0123456789abcdef0123456789abcdef".to_string(),
            selected_account: Some(42),
            accounts: vec![account(42, "主账户"), account(7, "Backup")],
            window_x: None,
            window_y: None,
            window_w: None,
            window_h: None,
            popup_open: false,
            popup_x: None,
            popup_y: None,
            popup_w: None,
            popup_h: None,
        };
        save_to(&path, &config).unwrap();

        let mut value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        value["accounts"][0]["last_usage"] = serde_json::json!({ "bad": true });
        value["accounts"][0]["last_updated"] = serde_json::json!("not-a-date");
        fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();

        let (loaded, warning) = load_from(&path);
        assert!(warning.is_none(), "unexpected warning: {warning:?}");
        assert_eq!(loaded.accounts.len(), 2);
        assert!(loaded.accounts[0].last_usage.is_none());
        assert!(loaded.accounts[0].last_updated.is_none());
        assert_eq!(loaded.accounts[1], account(7, "Backup"));
    }

    #[test]
    fn corrupt_file_is_backed_up_and_reset() {
        let dir = TempDir::new("corrupt");
        let path = dir.file("config.json");
        fs::write(&path, "{ this is not json").unwrap();

        let (loaded, warning) = load_from(&path);
        assert_eq!(loaded, Config::default());
        assert_eq!(warning.as_deref(), Some("配置文件损坏，已备份并重置。"));
        assert!(!path.exists());

        let backup = fs::read_dir(&dir.0)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("config.corrupt-")
            });
        assert!(backup, "expected a config.corrupt-*.json backup");
    }

    #[test]
    fn wrong_version_is_treated_as_corrupt() {
        let dir = TempDir::new("version");
        let path = dir.file("config.json");
        fs::write(&path, r#"{"version":2,"install_id":""}"#).unwrap();

        let (loaded, warning) = load_from(&path);
        assert_eq!(loaded.version, 1);
        assert_eq!(warning.as_deref(), Some("配置文件损坏，已备份并重置。"));
    }

    #[test]
    fn missing_file_returns_default_without_warning() {
        let dir = TempDir::new("missing");
        let (loaded, warning) = load_from(&dir.file("config.json"));
        assert_eq!(loaded, Config::default());
        assert!(warning.is_none());
    }

    #[test]
    fn install_id_is_32_lowercase_hex_and_stable() {
        let mut config = Config::default();
        ensure_install_id(&mut config);
        assert_eq!(config.install_id.len(), 32);
        assert!(config
            .install_id
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));

        let first = config.install_id.clone();
        ensure_install_id(&mut config);
        assert_eq!(config.install_id, first);
    }

    #[test]
    fn account_id_avoids_collisions() {
        let existing = [1u64, 2, 3];
        let id = generate_account_id(&existing);
        assert_ne!(id, 0);
        assert!(!existing.contains(&id));
    }
}
