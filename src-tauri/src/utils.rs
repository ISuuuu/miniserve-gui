use std::env;
use std::path::PathBuf;

use crate::state::ServerConfig;

pub const MAX_PATH_HISTORY: usize = 10;

pub const VALID_COLOR_SCHEMES: &[&str] = &[
    "squirrel",
    "archlinux",
    "ayu-dark",
    "zenburn",
    "monokai",
];

/// 便携版标记文件（放在 exe 同级目录）
pub const PORTABLE_MARKER_FILE: &str = "portable.flag";

/// 检测是否为便携版（仅 Windows，exe 同级目录存在 portable.flag 即为便携版）
pub fn is_portable() -> bool {
    // 非 Windows 不支持便携版
    if env::consts::OS != "windows" {
        return false;
    }

    current_exe_dir()
        .map(|dir| dir.join(PORTABLE_MARKER_FILE).exists())
        .unwrap_or(false)
}

/// 当前 exe 所在目录
pub fn current_exe_dir() -> Option<PathBuf> {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
}

/// 便携版数据目录（exe 同级 data/）
fn portable_data_dir() -> PathBuf {
    current_exe_dir()
        .map(|dir| dir.join("data"))
        .unwrap_or_else(|| PathBuf::from("data"))
}

pub fn get_engine_path() -> PathBuf {
    let bin_dir = if is_portable() {
        portable_data_dir().join("bin")
    } else {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("miniserve-gui")
            .join("bin")
    };
    if env::consts::OS == "windows" {
        bin_dir.join("miniserve.exe")
    } else {
        bin_dir.join("miniserve")
    }
}

pub fn get_config_path() -> PathBuf {
    if is_portable() {
        portable_data_dir().join("config.json")
    } else {
        // 安装版使用系统配置目录（Windows: %APPDATA%, Linux: ~/.config）
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("miniserve-gui")
            .join("config.json")
    }
}

pub fn validate_config(cfg: &ServerConfig) -> Result<(), String> {
    // 验证端口范围 (1 ~ 65535)
    if cfg.port < 1 {
        return Err("端口号必须在 1 ~ 65535 之间".into());
    }
    
    // 验证路径
    if cfg.path.is_empty() {
        return Err("请选择要分享的文件夹路径".into());
    }
    
    let path = PathBuf::from(&cfg.path);
    if !path.exists() {
        return Err(format!("路径不存在: {}", cfg.path));
    }
    if !path.is_dir() {
        return Err(format!("路径不是文件夹: {}", cfg.path));
    }
    
    // 验证认证配置
    if let (Some(u), Some(p)) = (&cfg.auth_username, &cfg.auth_password) {
        if (u.is_empty() && !p.is_empty()) || (!u.is_empty() && p.is_empty()) {
            return Err("用户名和密码必须同时填写或同时留空".into());
        }
    }
    
    // 验证配色方案
    if !cfg.color_scheme.is_empty() && !VALID_COLOR_SCHEMES.contains(&cfg.color_scheme.as_str()) {
        return Err(format!("无效的配色方案: {}", cfg.color_scheme));
    }

    // 验证网络接口
    let valid_interfaces = ["::", "0.0.0.0", "127.0.0.1", "::1", "localhost"];
    if !valid_interfaces.contains(&cfg.interfaces.as_str()) {
        // 尝试解析为合法 IP 地址
        if cfg.interfaces.parse::<std::net::IpAddr>().is_err() {
            return Err(format!("无效的网络接口: {}（允许: 0.0.0.0, ::, 127.0.0.1 或合法 IP 地址）", cfg.interfaces));
        }
    }

    // 验证标题不含 HTML 特殊字符
    if cfg.title.contains('<') || cfg.title.contains('>') || cfg.title.contains('&') {
        return Err("网页标题不能包含 HTML 特殊字符 (< > &)" .into());
    }

    // 验证 mkdir 依赖 upload
    if cfg.mkdir && !cfg.upload {
        return Err("创建目录功能需要先开启上传功能".into());
    }

    Ok(())
}

pub fn get_local_ips() -> Vec<String> {
    use std::net::IpAddr;
    let mut ips_v4 = Vec::new();
    let mut ips_v6 = Vec::new();

    if let Ok(interfaces) = if_addrs::get_if_addrs() {
        for iface in interfaces {
            match iface.addr.ip() {
                IpAddr::V4(ipv4) => {
                    if !ipv4.is_loopback() {
                        ips_v4.push(ipv4.to_string());
                    }
                }
                IpAddr::V6(ipv6) => {
                    if !ipv6.is_loopback() {
                        let segs = ipv6.segments();
                        let first = segs[0];
                        // Filter out internal IPv6:
                        // fe80::/10 link-local
                        let is_link_local = (first & 0xffc0) == 0xfe80;
                        // fc00::/7 unique local (ULA - internal network)
                        let is_ula = (first & 0xfe00) == 0xfc00;
                        // fec0::/10 site local (deprecated)
                        let is_site_local = (first & 0xffc0) == 0xfec0;

                        if !is_link_local && !is_ula && !is_site_local {
                            ips_v6.push(format!("[{}]", ipv6.to_string()));
                        }
                    }
                }
            }
        }
    }

    // 如果获取失败，回退到 UDP 方式
    if ips_v4.is_empty() {
        if let Some(ip) = get_local_ip_fallback() {
            ips_v4.push(ip);
        }
    }

    ips_v4.extend(ips_v6);
    ips_v4
}

fn get_local_ip_fallback() -> Option<String> {
    use std::net::UdpSocket;
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let local_addr = socket.local_addr().ok()?;
    Some(local_addr.ip().to_string())
}

pub fn build_miniserve_args(cfg: &ServerConfig) -> Result<Vec<String>, String> {
    let mut args = vec![];

    // Path must come first (the root directory to serve)
    // validate_config already guarantees path is non-empty
    args.push(cfg.path.clone());

    // Port
    args.push("-p".into());
    args.push(cfg.port.to_string());

    // Interface
    if cfg.interfaces == "::" {
        args.push("-i".into());
        args.push("0.0.0.0".into());
        args.push("-i".into());
        args.push("::".into());
    } else {
        args.push("-i".into());
        args.push(cfg.interfaces.clone());
    }

    // Auth
    if let (Some(u), Some(p)) = (&cfg.auth_username, &cfg.auth_password) {
        if !u.is_empty() && !p.is_empty() {
            args.push("-a".into());
            args.push(format!("{}:{}", u, p));
        }
    }

    if cfg.upload || cfg.mkdir {
        args.push("-u".into());
    }
    if cfg.mkdir {
        args.push("-U".into());
    }
    if VALID_COLOR_SCHEMES.contains(&cfg.color_scheme.as_str()) {
        args.push("--color-scheme".into());
        args.push(cfg.color_scheme.clone());
    }
    if !cfg.title.is_empty() {
        args.push("--title".into());
        args.push(cfg.title.clone());
    }
    if cfg.hidden {
        args.push("-H".into());
    }
    if cfg.random_route {
        args.push("--random-route".into());
    }
    if cfg.readme {
        args.push("--readme".into());
    }
    if cfg.download {
        args.push("-z".into());
    }
    if cfg.webdav {
        args.push("--enable-webdav".into());
    }

    // Verbose mode to show all details in logs
    args.push("-v".into());

    Ok(args)
}

fn is_share_root_path(s: &str) -> bool {
    if s == "/" || s == "\\\\" {
        return true;
    }
    let bytes = s.as_bytes();
    bytes.len() == 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

/// 规范化分享路径（仅做纯字符串清洗，不访问文件系统）。
pub fn normalize_share_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(['\0', '\r', '\n']) {
        return None;
    }

    let mut s = trimmed;
    while !is_share_root_path(s) && (s.ends_with('/') || s.ends_with('\\')) {
        s = &s[..s.len() - 1];
    }

    if s.is_empty() {
        return None;
    }

    Some(s.to_string())
}

fn path_dedup_key(normalized: &str) -> String {
    #[cfg(windows)]
    {
        normalized.replace('/', "\\").to_lowercase()
    }
    #[cfg(not(windows))]
    {
        normalized.to_string()
    }
}

/// 清洗并去重分享路径历史记录，按原顺序保留最多 `MAX_PATH_HISTORY` 条。
pub fn sanitize_path_history(history: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for raw in history {
        let Some(normalized) = normalize_share_path(raw) else {
            continue;
        };
        let key = path_dedup_key(&normalized);
        if seen.insert(key) {
            result.push(normalized);
            if result.len() >= MAX_PATH_HISTORY {
                break;
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_share_path_filters_blank_and_control_chars() {
        assert_eq!(normalize_share_path(""), None);
        assert_eq!(normalize_share_path("   \t  "), None);
        assert_eq!(normalize_share_path("C:\\share\0bad"), None);
        assert_eq!(normalize_share_path("C:\\share\rbad"), None);
        assert_eq!(normalize_share_path("C:\\share\nbad"), None);
        assert_eq!(normalize_share_path("\\"), None);
    }

    #[test]
    fn test_normalize_share_path_trims_trailing_slashes_and_preserves_roots() {
        assert_eq!(normalize_share_path("/"), Some("/".to_string()));
        assert_eq!(normalize_share_path("///"), Some("/".to_string()));
        assert_eq!(normalize_share_path("C:\\"), Some("C:\\".to_string()));
        assert_eq!(normalize_share_path("C:/"), Some("C:/".to_string()));
        assert_eq!(normalize_share_path("C:\\\\"), Some("C:\\".to_string()));
        assert_eq!(normalize_share_path("\\\\"), Some("\\\\".to_string()));
        assert_eq!(
            normalize_share_path("  /var/www/html/  "),
            Some("/var/www/html".to_string())
        );
        assert_eq!(
            normalize_share_path("  D:\\Share\\Docs\\\\  "),
            Some("D:\\Share\\Docs".to_string())
        );
        assert_eq!(
            normalize_share_path("\\\\server\\share\\"),
            Some("\\\\server\\share".to_string())
        );
    }

    #[test]
    fn test_sanitize_path_history_dedup_order_and_limit() {
        let input = vec![
            "".to_string(),
            "   ".to_string(),
            "C:\\bad\npath".to_string(),
            "  D:\\Share\\One\\  ".to_string(),
            "D:\\Share\\Two\\".to_string(),
            "D:\\Share\\One".to_string(),
        ];
        assert_eq!(
            sanitize_path_history(&input),
            vec!["D:\\Share\\One".to_string(), "D:\\Share\\Two".to_string()]
        );

        #[cfg(windows)]
        {
            let win_input = vec![
                "D:/Share/Alpha/".to_string(),
                "d:\\share\\alpha".to_string(),
                "C:\\".to_string(),
                "c:/".to_string(),
            ];
            assert_eq!(
                sanitize_path_history(&win_input),
                vec!["D:/Share/Alpha".to_string(), "C:\\".to_string()]
            );
        }

        let many: Vec<String> = (1..=15)
            .map(|i| format!("D:\\Folder\\item_{}/", i))
            .collect();
        let sanitized = sanitize_path_history(&many);
        assert_eq!(sanitized.len(), MAX_PATH_HISTORY);
        assert_eq!(
            sanitized.first().map(String::as_str),
            Some("D:\\Folder\\item_1")
        );
        assert_eq!(
            sanitized.last().map(String::as_str),
            Some("D:\\Folder\\item_10")
        );
    }

    #[test]
    fn test_validate_config_ignores_invalid_path_history() {
        let existing_dir = tempfile::tempdir().unwrap();
        let cfg = ServerConfig {
            path: existing_dir.path().to_string_lossy().to_string(),
            path_history: vec![
                "/nonexistent/invalid/history/path_1".to_string(),
                "Z:\\definitely_missing_history_dir_xyz".to_string(),
            ],
            ..ServerConfig::default()
        };
        assert!(validate_config(&cfg).is_ok());
    }

    #[test]
    fn test_validate_config_allows_ports_below_1024() {
        let existing_dir = tempfile::tempdir().unwrap();
        let base = ServerConfig {
            path: existing_dir.path().to_string_lossy().to_string(),
            ..ServerConfig::default()
        };
        let cfg = ServerConfig { port: 80, ..base };
        assert!(validate_config(&cfg).is_ok());

        let invalid = ServerConfig {
            port: 0,
            ..ServerConfig::default()
        };
        assert!(validate_config(&invalid).is_err());
    }
}
