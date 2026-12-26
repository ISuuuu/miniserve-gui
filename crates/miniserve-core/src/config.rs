use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::utils::{
    get_config_path, normalize_share_path, path_dedup_key, sanitize_path_history, MAX_PATH_HISTORY,
};

fn default_language() -> String {
    "auto".into()
}

fn default_theme() -> String {
    "light".into()
}

fn normalize_language(lang: &str) -> String {
    match lang {
        "auto" | "zh-CN" | "en" => lang.to_string(),
        _ => default_language(),
    }
}

fn normalize_theme(theme: &str) -> String {
    match theme {
        "system" | "light" | "dark" => theme.to_string(),
        _ => default_theme(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub path: String,
    pub port: u16,
    pub interfaces: String,
    pub auth_username: Option<String>,
    pub auth_password: Option<String>,
    pub upload: bool,
    pub mkdir: bool,
    pub color_scheme: String,
    pub title: String,
    pub compress: String,
    pub hidden: bool,
    #[serde(default)]
    pub random_route: bool,
    #[serde(default)]
    pub readme: bool,
    #[serde(default)]
    pub download: bool,
    #[serde(default)]
    pub webdav: bool,
    #[serde(default)]
    pub proxy: String,
    #[serde(default)]
    pub path_history: Vec<String>,
    /// 界面语言："auto" | "zh-CN" | "en"（接管原 WebView localStorage）
    #[serde(default = "default_language")]
    pub language: String,
    /// 主题模式："system" | "light" | "dark"（接管原 WebView localStorage）
    #[serde(default = "default_theme")]
    pub theme: String,
    /// 开机自启时是否静默驻留托盘（接管原 WebView localStorage）
    #[serde(default)]
    pub silent_start: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            path: String::new(),
            port: 8080,
            interfaces: "::".into(),
            auth_username: None,
            auth_password: None,
            upload: false,
            mkdir: false,
            color_scheme: "squirrel".into(),
            title: "miniserve".into(),
            compress: String::new(),
            hidden: false,
            random_route: false,
            readme: false,
            download: false,
            webdav: false,
            proxy: String::new(),
            path_history: Vec::new(),
            language: default_language(),
            theme: default_theme(),
            silent_start: false,
        }
    }
}

pub fn load_config_from_path(path: &Path) -> Result<ServerConfig, String> {
    if !path.exists() {
        return Ok(ServerConfig::default());
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut cfg: ServerConfig = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    // 兼容老版本配置：统一升级为双栈监听
    if cfg.interfaces == "0.0.0.0" {
        cfg.interfaces = "::".into();
    }
    if cfg.port < 1 {
        cfg.port = 8080;
    }
    if !cfg.upload {
        cfg.mkdir = false;
    }
    cfg.path_history = sanitize_path_history(&cfg.path_history);
    cfg.language = normalize_language(&cfg.language);
    cfg.theme = normalize_theme(&cfg.theme);
    Ok(cfg)
}

pub fn save_config_to_path(path: &Path, config: &ServerConfig) -> Result<(), String> {
    let mut cleaned = config.clone();
    cleaned.path_history = sanitize_path_history(&cleaned.path_history);
    cleaned.language = normalize_language(&cleaned.language);
    cleaned.theme = normalize_theme(&cleaned.theme);
    if !cleaned.upload {
        cleaned.mkdir = false;
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let content = serde_json::to_string_pretty(&cleaned).map_err(|e| e.to_string())?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_else(|| "config.json".into());
    let tmp_name = format!(".{file_name}.{}.tmp", uuid::Uuid::new_v4());
    let tmp_path = match path.parent() {
        Some(parent) => parent.join(tmp_name),
        None => Path::new(&tmp_name).to_path_buf(),
    };
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let write_result = (|| -> Result<(), String> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp_path)
                .map_err(|e| e.to_string())?;
            file.write_all(content.as_bytes())
                .map_err(|e| e.to_string())?;
            file.flush().map_err(|e| e.to_string())?;
            fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
            Ok(())
        })();
        if let Err(e) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
    }
    #[cfg(not(unix))]
    {
        fs::write(&tmp_path, content).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            e.to_string()
        })?;
    }
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e.to_string());
    }
    Ok(())
}

pub fn load_config() -> Result<ServerConfig, String> {
    let path = get_config_path();
    load_config_from_path(&path)
}

pub fn save_config(config: &ServerConfig) -> Result<(), String> {
    let path = get_config_path();
    save_config_to_path(&path, config)?;
    log::info!("Config saved to {}", path.display());
    Ok(())
}

/// 将分享路径置顶写入 `path_history`（清洗、去重、最多保留 `MAX_PATH_HISTORY` 条）。
/// 若历史列表发生变更返回 `true`。
pub fn add_path_history(config: &mut ServerConfig, raw_path: &str) -> bool {
    let Some(normalized) = normalize_share_path(raw_path) else {
        return false;
    };
    let key = path_dedup_key(&normalized);
    let mut next = Vec::with_capacity(MAX_PATH_HISTORY);
    next.push(normalized);
    for item in &config.path_history {
        if let Some(item_norm) = normalize_share_path(item) {
            if path_dedup_key(&item_norm) != key {
                next.push(item_norm);
                if next.len() >= MAX_PATH_HISTORY {
                    break;
                }
            }
        }
    }
    if next == config.path_history {
        return false;
    }
    config.path_history = next;
    true
}

/// 从 `path_history` 移除指定路径，发生变更返回 `true`。
pub fn remove_path_history(config: &mut ServerConfig, raw_path: &str) -> bool {
    let target_key = normalize_share_path(raw_path).map(|n| path_dedup_key(&n));
    let before = config.path_history.len();
    config.path_history.retain(|item| {
        if item == raw_path {
            return false;
        }
        let Some(ref tk) = target_key else {
            return true;
        };
        match normalize_share_path(item) {
            Some(n) => &path_dedup_key(&n) != tk,
            None => true,
        }
    });
    config.path_history.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_deserialization_and_defaults() {
        let old_json = r#"{
            "path": "",
            "port": 8080,
            "interfaces": "0.0.0.0",
            "auth_username": null,
            "auth_password": null,
            "upload": false,
            "mkdir": false,
            "color_scheme": "squirrel",
            "title": "miniserve",
            "compress": "",
            "hidden": false,
            "github_proxy": "https://example.com/"
        }"#;
        let cfg: ServerConfig = serde_json::from_str(old_json).unwrap();
        assert_eq!(cfg.proxy, "");
        assert!(cfg.path_history.is_empty());
        assert_eq!(cfg.language, "auto");
        assert_eq!(cfg.theme, "light");
        assert!(!cfg.silent_start);

        let new_json = r#"{
            "path": "",
            "port": 8080,
            "interfaces": "127.0.0.1",
            "auth_username": null,
            "auth_password": null,
            "upload": false,
            "mkdir": false,
            "color_scheme": "squirrel",
            "title": "miniserve",
            "compress": "",
            "hidden": false,
            "proxy": "127.0.0.1:7897",
            "language": "en",
            "theme": "dark",
            "silent_start": true
        }"#;
        let cfg2: ServerConfig = serde_json::from_str(new_json).unwrap();
        assert_eq!(cfg2.proxy, "127.0.0.1:7897");
        assert_eq!(cfg2.language, "en");
        assert_eq!(cfg2.theme, "dark");
        assert!(cfg2.silent_start);
    }

    #[test]
    fn test_load_and_save_config_compatibility_and_sanitization() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.json");

        // 旧配置 0.0.0.0 自动升级为 ::，缺失偏好字段自动填充默认值
        let old_json = r#"{
            "path": "D:\\ExistingShare\\",
            "port": 0,
            "interfaces": "0.0.0.0",
            "auth_username": null,
            "auth_password": null,
            "upload": false,
            "mkdir": true,
            "color_scheme": "squirrel",
            "title": "miniserve",
            "compress": "",
            "hidden": false
        }"#;
        fs::write(&config_path, old_json).unwrap();
        let loaded_old = load_config_from_path(&config_path).unwrap();
        assert_eq!(loaded_old.path, "D:\\ExistingShare\\");
        assert_eq!(loaded_old.interfaces, "::");
        assert_eq!(loaded_old.port, 8080);
        assert!(!loaded_old.mkdir);
        assert!(loaded_old.path_history.is_empty());
        assert_eq!(loaded_old.language, "auto");
        assert_eq!(loaded_old.theme, "light");
        assert!(!loaded_old.silent_start);

        // save_config 写入前清洗去重并规范化非法偏好值
        let cfg = ServerConfig {
            path_history: vec![
                String::new(),
                "  D:\\Share\\A\\  ".to_string(),
                "D:\\Share\\A".to_string(),
                "D:\\Share\\B\\".to_string(),
                "C:\\bad\npath".to_string(),
            ],
            language: "fr".into(),
            theme: "purple".into(),
            ..ServerConfig::default()
        };
        save_config_to_path(&config_path, &cfg).unwrap();

        let saved_raw = fs::read_to_string(&config_path).unwrap();
        let saved_parsed: ServerConfig = serde_json::from_str(&saved_raw).unwrap();
        assert_eq!(
            saved_parsed.path_history,
            vec!["D:\\Share\\A".to_string(), "D:\\Share\\B".to_string()]
        );
        assert_eq!(saved_parsed.language, "auto");
        assert_eq!(saved_parsed.theme, "light");

        // load_config 加载脏历史列表时同样兜底截断
        let dirty_json = serde_json::json!({
            "path": "",
            "port": 8080,
            "interfaces": "::",
            "auth_username": null,
            "auth_password": null,
            "upload": false,
            "mkdir": false,
            "color_scheme": "squirrel",
            "title": "miniserve",
            "compress": "",
            "hidden": false,
            "path_history": (1..=12).map(|i| format!("D:\\Hist\\p{}\\", i)).collect::<Vec<_>>()
        });
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&dirty_json).unwrap(),
        )
        .unwrap();
        let loaded_dirty = load_config_from_path(&config_path).unwrap();
        assert_eq!(loaded_dirty.path_history.len(), MAX_PATH_HISTORY);
        assert_eq!(loaded_dirty.path_history[0], "D:\\Hist\\p1");
        assert_eq!(loaded_dirty.path_history[9], "D:\\Hist\\p10");
    }

    #[test]
    fn test_add_and_remove_path_history() {
        let mut cfg = ServerConfig::default();
        assert!(!add_path_history(&mut cfg, "   "));
        assert!(add_path_history(&mut cfg, "D:\\Share\\One\\"));
        assert!(add_path_history(&mut cfg, "D:\\Share\\Two"));
        assert_eq!(cfg.path_history, vec!["D:\\Share\\Two", "D:\\Share\\One"]);

        assert!(add_path_history(&mut cfg, "D:\\Share\\One"));
        assert_eq!(cfg.path_history, vec!["D:\\Share\\One", "D:\\Share\\Two"]);
        assert!(!add_path_history(&mut cfg, "D:\\Share\\One"));

        assert!(remove_path_history(&mut cfg, "D:\\Share\\One\\"));
        assert_eq!(cfg.path_history, vec!["D:\\Share\\Two"]);
        assert!(!remove_path_history(&mut cfg, "D:\\Share\\Missing"));
    }

    #[test]
    fn test_save_config_atomic_leaves_no_tmp_files() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.json");

        let cfg1 = ServerConfig {
            port: 8081,
            ..ServerConfig::default()
        };
        save_config_to_path(&config_path, &cfg1).unwrap();
        assert_eq!(load_config_from_path(&config_path).unwrap().port, 8081);

        let cfg2 = ServerConfig {
            port: 9090,
            ..ServerConfig::default()
        };
        save_config_to_path(&config_path, &cfg2).unwrap();
        assert_eq!(load_config_from_path(&config_path).unwrap().port, 9090);

        let entries: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec!["config.json".to_string()]);
    }

    #[test]
    fn test_config_missing_fields_fallback_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.json");
        let defaults = ServerConfig::default();

        fs::write(
            &config_path,
            r#"{"path": "D:\\MyShare", "proxy": "127.0.0.1:7897"}"#,
        )
        .unwrap();
        let partial = load_config_from_path(&config_path).unwrap();
        assert_eq!(partial.path, "D:\\MyShare");
        assert_eq!(partial.proxy, "127.0.0.1:7897");
        assert_eq!(partial.port, defaults.port);
        assert_eq!(partial.interfaces, defaults.interfaces);
        assert_eq!(partial.color_scheme, defaults.color_scheme);
        assert_eq!(partial.title, defaults.title);
        assert_eq!(partial.compress, defaults.compress);
        assert_eq!(partial.upload, defaults.upload);
        assert_eq!(partial.mkdir, defaults.mkdir);
        assert_eq!(partial.hidden, defaults.hidden);

        fs::write(&config_path, "{}").unwrap();
        let empty = load_config_from_path(&config_path).unwrap();
        assert_eq!(empty.path, defaults.path);
        assert_eq!(empty.port, defaults.port);
        assert_eq!(empty.interfaces, defaults.interfaces);
        assert_eq!(empty.language, defaults.language);
        assert_eq!(empty.theme, defaults.theme);
    }

    #[cfg(unix)]
    #[test]
    fn test_save_config_sets_0600_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.json");
        save_config_to_path(&config_path, &ServerConfig::default()).unwrap();
        let mode = fs::metadata(&config_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
