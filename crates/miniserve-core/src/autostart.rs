//! 开机自启：Windows 写入 HKCU Run，Linux 写入 XDG autostart 的 .desktop 文件。

use std::path::Path;

/// 自启命令固定携带的参数，应用据此判断本次启动是否来自开机自启。
pub const AUTOSTART_ARG: &str = "--autostart";

/// 判断当前进程是否由开机自启参数触发启动。
pub fn is_autostart_launch() -> bool {
    std::env::args().any(|arg| arg == AUTOSTART_ARG)
}

/// 生成 .desktop 的 Exec 值（按 FreeDesktop Desktop Entry 规范转义特殊字符并包裹双引号）。
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn quote_desktop_exec(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut escaped = String::with_capacity(raw.len() + 4);
    escaped.push('"');
    for ch in raw.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '$' => escaped.push_str("\\$"),
            '`' => escaped.push_str("\\`"),
            '%' => escaped.push_str("%%"),
            _ => escaped.push(ch),
        }
    }
    escaped.push('"');
    escaped
}

/// 生成 Windows Run 键的命令行：带引号的 exe 路径 + 自启参数。
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn windows_run_command(path: &Path) -> String {
    format!("\"{}\" {}", path.display(), AUTOSTART_ARG)
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn build_desktop_entry(exec: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=miniserve-gui\nIcon=miniserve-gui\nExec={} {}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        quote_desktop_exec(exec),
        AUTOSTART_ARG
    )
}

/// 判断 `.desktop` 文件内容是否处于启用状态（排除 `Hidden=true` 与 `X-GNOME-Autostart-enabled=false`）。
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn is_desktop_entry_enabled(content: &str) -> bool {
    let mut in_desktop_entry = false;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if line == "[Desktop Entry]" {
                in_desktop_entry = true;
                continue;
            }
            if in_desktop_entry {
                break;
            }
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if key.eq_ignore_ascii_case("Hidden") && value.eq_ignore_ascii_case("true") {
            return false;
        }
        if key.eq_ignore_ascii_case("X-GNOME-Autostart-enabled")
            && value.eq_ignore_ascii_case("false")
        {
            return false;
        }
    }
    true
}

#[cfg(windows)]
mod imp {
    use std::io::ErrorKind;
    use std::path::Path;

    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WOW64_64KEY, KEY_WRITE};
    use winreg::RegKey;

    use super::windows_run_command;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "miniserve-gui";

    pub fn is_enabled() -> Result<bool, String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_WOW64_64KEY) {
            Ok(key) => key,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(format!("读取注册表失败: {e}")),
        };
        match key.get_value::<String, _>(VALUE_NAME) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("读取注册表失败: {e}")),
        }
    }

    fn enable_for_path(exe: &Path) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey_with_flags(RUN_KEY, KEY_WRITE | KEY_WOW64_64KEY)
            .map_err(|e| format!("写入注册表失败: {e}"))?;
        key.set_value(VALUE_NAME, &windows_run_command(exe))
            .map_err(|e| format!("写入注册表失败: {e}"))?;
        Ok(())
    }

    pub fn enable() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("无法获取程序路径: {e}"))?;
        enable_for_path(&exe)
    }

    pub fn disable() -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_WRITE | KEY_WOW64_64KEY) {
            Ok(key) => key,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("打开注册表失败: {e}")),
        };
        match key.delete_value(VALUE_NAME) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("清除注册表失败: {e}")),
        }
    }

    pub fn sync_for_path(exe: &Path) -> Result<(), String> {
        if !is_enabled()? {
            return Ok(());
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_WOW64_64KEY) {
            Ok(key) => key,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("读取注册表失败: {e}")),
        };
        let expected = windows_run_command(exe);
        let current = match key.get_value::<String, _>(VALUE_NAME) {
            Ok(val) => val,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("读取注册表失败: {e}")),
        };
        if current != expected {
            enable_for_path(exe)?;
        }
        Ok(())
    }

    pub fn sync_if_enabled() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("无法获取程序路径: {e}"))?;
        sync_for_path(&exe)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::fs;
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};

    use super::{build_desktop_entry, is_desktop_entry_enabled};

    fn desktop_file() -> Result<PathBuf, String> {
        let config_dir = dirs::config_dir().ok_or("无法获取配置目录")?;
        Ok(config_dir.join("autostart").join("miniserve-gui.desktop"))
    }

    fn exec_path() -> Result<PathBuf, String> {
        if let Some(appimage) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
            return Ok(PathBuf::from(appimage));
        }
        std::env::current_exe().map_err(|e| format!("无法获取程序路径: {e}"))
    }

    pub fn is_enabled() -> Result<bool, String> {
        let path = desktop_file()?;
        match fs::read_to_string(&path) {
            Ok(content) => Ok(is_desktop_entry_enabled(&content)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("读取自启文件失败: {e}")),
        }
    }

    fn enable_for_path(exec: &Path) -> Result<(), String> {
        let path = desktop_file()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("创建自启目录失败: {e}"))?;
        }
        fs::write(&path, build_desktop_entry(exec)).map_err(|e| format!("写入自启文件失败: {e}"))
    }

    pub fn enable() -> Result<(), String> {
        enable_for_path(&exec_path()?)
    }

    pub fn disable() -> Result<(), String> {
        match fs::remove_file(desktop_file()?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("删除自启文件失败: {e}")),
        }
    }

    pub fn sync_for_path(exec: &Path) -> Result<(), String> {
        if !is_enabled()? {
            return Ok(());
        }
        let path = desktop_file()?;
        let expected = build_desktop_entry(exec);
        match fs::read_to_string(&path) {
            Ok(current) if current == expected => Ok(()),
            Ok(_) => enable_for_path(exec),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("读取自启文件失败: {e}")),
        }
    }

    pub fn sync_if_enabled() -> Result<(), String> {
        sync_for_path(&exec_path()?)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use std::path::Path;

    pub fn is_enabled() -> Result<bool, String> {
        Ok(false)
    }

    pub fn enable() -> Result<(), String> {
        Err("当前平台暂不支持开机启动".into())
    }

    pub fn disable() -> Result<(), String> {
        Ok(())
    }

    pub fn sync_for_path(_exec: &Path) -> Result<(), String> {
        Ok(())
    }

    pub fn sync_if_enabled() -> Result<(), String> {
        Ok(())
    }
}

pub fn is_enabled() -> Result<bool, String> {
    imp::is_enabled()
}

pub fn enable() -> Result<(), String> {
    imp::enable()
}

pub fn disable() -> Result<(), String> {
    imp::disable()
}

pub fn sync_for_path(exec: &Path) -> Result<(), String> {
    imp::sync_for_path(exec)
}

pub fn sync_if_enabled() -> Result<(), String> {
    imp::sync_if_enabled()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_quotes_path_with_spaces() {
        let entry = build_desktop_entry(Path::new("/opt/my apps/miniserve-gui"));
        assert!(entry.contains("Exec=\"/opt/my apps/miniserve-gui\" --autostart"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
    }

    #[test]
    fn windows_run_command_quotes_path_with_spaces() {
        assert_eq!(
            windows_run_command(Path::new(
                r"C:\Program Files\miniserve-gui\miniserve-gui.exe"
            )),
            r#""C:\Program Files\miniserve-gui\miniserve-gui.exe" --autostart"#
        );
    }

    #[test]
    fn desktop_entry_escapes_special_chars() {
        let entry = build_desktop_entry(Path::new(
            r#"/opt/app%20dir/my$app`v1"test\bin/miniserve-gui"#,
        ));
        assert!(entry.contains("Icon=miniserve-gui\n"));
        assert!(entry.contains(
            r#"Exec="/opt/app%%20dir/my\$app\`v1\"test\\bin/miniserve-gui" --autostart"#
        ));
    }

    #[test]
    fn desktop_entry_enabled_detection() {
        assert!(is_desktop_entry_enabled(
            "[Desktop Entry]\nType=Application\nExec=/usr/bin/miniserve-gui --autostart\nX-GNOME-Autostart-enabled=true\n"
        ));
        assert!(!is_desktop_entry_enabled(
            "[Desktop Entry]\nType=Application\nHidden=true\n"
        ));
        assert!(!is_desktop_entry_enabled(
            "[Desktop Entry]\nType=Application\n hidden = TRUE \n"
        ));
        assert!(!is_desktop_entry_enabled(
            "[Desktop Entry]\nType=Application\nX-GNOME-Autostart-enabled=false\n"
        ));
        assert!(!is_desktop_entry_enabled(
            "[Desktop Entry]\n# Hidden=true\nX-GNOME-Autostart-enabled = FALSE\n"
        ));
        assert!(is_desktop_entry_enabled(
            "[Desktop Entry]\n# Hidden=true\nType=Application\n[Desktop Action Foo]\nHidden=true\n"
        ));
    }
}
