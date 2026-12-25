#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    ZhCn,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageSetting {
    Auto,
    ZhCn,
    En,
}

impl LanguageSetting {
    pub fn parse(raw: &str) -> Self {
        match raw {
            "zh-CN" => LanguageSetting::ZhCn,
            "en" => LanguageSetting::En,
            _ => LanguageSetting::Auto,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            LanguageSetting::Auto => "auto",
            LanguageSetting::ZhCn => "zh-CN",
            LanguageSetting::En => "en",
        }
    }
}

pub fn is_chinese_system_locale() -> bool {
    if let Ok(lang) = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
    {
        if !lang.is_empty() {
            return lang.to_lowercase().starts_with("zh");
        }
    }

    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        // Primary language ID 0x04 = LANG_CHINESE
        (lang_id & 0x3ff) == 0x04
    }

    #[cfg(not(windows))]
    false
}

pub fn resolve_locale(setting: &str) -> Locale {
    match LanguageSetting::parse(setting) {
        LanguageSetting::ZhCn => Locale::ZhCn,
        LanguageSetting::En => Locale::En,
        LanguageSetting::Auto => {
            if is_chinese_system_locale() {
                Locale::ZhCn
            } else {
                Locale::En
            }
        }
    }
}

pub fn text(locale: Locale, key: &str) -> &'static str {
    match locale {
        Locale::ZhCn => match key {
            "app.title" => "miniserve-gui",
            "app.description" => "一个轻量级的跨平台文件分享工具",
            "app.basedOnPrefix" => "基于 gpui-kit 和",

            "header.start" => "启动",
            "header.restart" => "重启",
            "header.stop" => "停止",
            "header.engineReady" => "引擎已就绪",
            "header.engineNotInstalled" => "引擎未安装",
            "header.downloadEngine" => "下载引擎",
            "header.updateEngine" => "更新引擎",
            "header.about" => "关于软件",
            "header.settings" => "设置",

            "settings.title" => "设置",
            "settings.modalTitle" => "设置与关于",
            "settings.modalSubtitle" => "偏好配置与软件版本信息",
            "settings.groupGeneral" => "常规与网络",
            "settings.groupStartup" => "启动行为",
            "settings.language" => "界面语言",
            "settings.languageAuto" => "跟随系统",
            "settings.autostart" => "开机启动",
            "settings.autostartHint" => "登录系统时自动运行并开启文件分享服务",
            "settings.autostartFailed" => "设置开机启动失败",
            "settings.silentStart" => "静默启动",
            "settings.silentStartHint" => "开机启动时不弹出主窗口，直接驻留系统托盘",
            "settings.autoSaveHint" => "修改将自动生效",
            "settings.close" => "关闭",

            "tray.show" => "显示窗口",
            "tray.quit" => "退出",

            "about.title" => "关于",
            "about.unknownVersion" => "未知版本",
            "about.checkUpdate" => "检查软件更新",
            "about.updateNow" => "立即更新",
            "about.close" => "关闭",
            "about.githubRepo" => "项目主页",
            "about.upstream" => "底层引擎",
            "about.licenses" => "开源协议",

            "licenses.modalTitle" => "开源协议",
            "licenses.modalSubtitle" => "第三方开源组件致谢与完整许可证声明",
            "licenses.back" => "返回设置",
            "licenses.homepage" => "项目主页",
            "licenses.footerHint" => "本软件基于 MIT 协议开源，上方为所使用第三方组件的许可证正文",

            "config.basic" => "基础配置",
            "config.sharePath" => "分享路径",
            "config.sharePathPlaceholder" => "请选择要分享的文件夹",
            "config.removePathHistory" => "移除此记录",
            "config.port" => "端口",
            "config.interface" => "绑定网卡",
            "config.interfaceAll" => "所有网卡",
            "config.interfaceLocal" => "仅本机 (127.0.0.1)",
            "config.security" => "安全控制",
            "config.username" => "用户名",
            "config.usernamePlaceholder" => "留空则不验证",
            "config.password" => "密码",
            "config.passwordPlaceholder" => "留空则不验证",
            "config.upload" => "上传文件",
            "config.mkdir" => "创建目录",
            "config.display" => "界面展示",
            "config.colorScheme" => "配色方案",
            "config.colorSchemePlaceholder" => "选择配色方案",
            "config.title" => "网页标题",
            "config.advanced" => "高级进阶",
            "config.randomRoute" => "随机路径",
            "config.webdav" => "WebDAV",
            "config.download" => "打包下载",
            "config.readme" => "README",
            "config.hidden" => "显示点文件",
            "config.proxy" => "网络代理",
            "config.proxyTooltip" => "用于下载引擎及检查更新。留空自动使用系统代理。",
            "config.proxyPlaceholder" => "留空使用系统代理，例如 127.0.0.1:7897",

            "features.randomRoute" => "为服务器路径添加随机后缀，防止被他人扫描访问",
            "features.webdav" => "启用 WebDAV 协议，支持通过 WebDAV 客户端远程管理文件",
            "features.download" => "允许访客将目录打包为 ZIP 文件下载",
            "features.readme" => "自动识别并渲染目录中的 README 文件作为首页",
            "features.hidden" => "显示以 . 开头的隐藏文件和文件夹",

            "colorSchemes.squirrel" => "松鼠 (squirrel)",
            "colorSchemes.archlinux" => "Arch Linux (archlinux)",
            "colorSchemes.ayuDark" => "阿尤深色 (ayu-dark)",
            "colorSchemes.zenburn" => "禅意 (zenburn)",
            "colorSchemes.monokai" => "物语 (monokai)",

            "status.running" => "服务运行中",
            "status.notRunning" => "服务未运行",
            "status.hint" => "配置好参数后点击「启动」",
            "status.copy" => "复制",
            "status.copied" => "已复制",
            "status.qrHint" => "鼠标悬停地址查看二维码",

            "log.title" => "运行日志",
            "log.copy" => "复制",
            "log.clear" => "清空",
            "log.empty" => "暂无日志",

            "messages.engineNotInstalledInfo" => "引擎未安装，点击下载",
            "messages.startDownloadEngine" => "开始下载引擎...",
            "messages.selectFolderFirst" => "请先选择要分享的文件夹路径",
            "messages.downloadEngineFirst" => "请先下载引擎",
            "messages.startingService" => "正在启动服务...",
            "messages.stoppingService" => "正在停止服务...",
            "messages.serviceStopped" => "服务已停止",
            "messages.serviceExitedUnexpectedly" => "服务进程已意外退出",
            "messages.logsCopied" => "日志已复制",
            "messages.linkCopied" => "链接已复制",
            "messages.copyFailed" => "复制失败",

            "update.checking" => "正在检查软件更新...",
            "update.downloadFinished" => "下载完成",
            "update.updateComplete" => "更新完成，即将重启...",
            "update.alreadyLatest" => "已是最新版本",
            "update.goToDownload" => "前往下载",
            "update.later" => "稍后再说",
            "update.releasePage" => "https://github.com/ISuuuu/miniserve-gui/releases/latest",
            "update.packageType.deb" => "DEB安装版",
            "update.packageType.portable" => "Windows便携版",
            _ => "",
        },
        Locale::En => match key {
            "app.title" => "miniserve-gui",
            "app.description" => "A lightweight cross-platform file sharing tool",
            "app.basedOnPrefix" => "Built with gpui-kit and",

            "header.start" => "Start",
            "header.restart" => "Restart",
            "header.stop" => "Stop",
            "header.engineReady" => "Engine Ready",
            "header.engineNotInstalled" => "Engine Not Installed",
            "header.downloadEngine" => "Download Engine",
            "header.updateEngine" => "Update Engine",
            "header.about" => "About",
            "header.settings" => "Settings",

            "settings.title" => "Settings",
            "settings.modalTitle" => "Settings & About",
            "settings.modalSubtitle" => "Preferences & Application Info",
            "settings.groupGeneral" => "General & Network",
            "settings.groupStartup" => "Startup",
            "settings.language" => "Language",
            "settings.languageAuto" => "System Default",
            "settings.autostart" => "Launch at Login",
            "settings.autostartHint" => {
                "Start the app and file sharing server automatically on login"
            }
            "settings.autostartFailed" => "Failed to update launch at login",
            "settings.silentStart" => "Silent Start",
            "settings.silentStartHint" => {
                "Start hidden in the system tray without showing the main window"
            }
            "settings.autoSaveHint" => "Changes are saved automatically",
            "settings.close" => "Close",

            "tray.show" => "Show Window",
            "tray.quit" => "Quit",

            "about.title" => "About",
            "about.unknownVersion" => "Unknown Version",
            "about.checkUpdate" => "Check for Updates",
            "about.updateNow" => "Update Now",
            "about.close" => "Close",
            "about.githubRepo" => "GitHub Repository",
            "about.upstream" => "Core Engine",
            "about.licenses" => "Open Source Licenses",

            "licenses.modalTitle" => "Open Source Licenses",
            "licenses.modalSubtitle" => "Third-party open source notices and full license texts",
            "licenses.back" => "Back to Settings",
            "licenses.homepage" => "Homepage",
            "licenses.footerHint" => {
                "Licensed under MIT. Full third-party license texts are listed above."
            }

            "config.basic" => "Basic Settings",
            "config.sharePath" => "Share Path",
            "config.sharePathPlaceholder" => "Select a folder to share",
            "config.removePathHistory" => "Remove from history",
            "config.port" => "Port",
            "config.interface" => "Interface",
            "config.interfaceAll" => "All Interfaces",
            "config.interfaceLocal" => "Local Only (127.0.0.1)",
            "config.security" => "Security",
            "config.username" => "Username",
            "config.usernamePlaceholder" => "Leave empty for no auth",
            "config.password" => "Password",
            "config.passwordPlaceholder" => "Leave empty for no auth",
            "config.upload" => "Upload",
            "config.mkdir" => "New Folder",
            "config.display" => "Display",
            "config.colorScheme" => "Color Scheme",
            "config.colorSchemePlaceholder" => "Select color scheme",
            "config.title" => "Page Title",
            "config.advanced" => "Advanced",
            "config.randomRoute" => "Random URL",
            "config.webdav" => "WebDAV",
            "config.download" => "Download",
            "config.readme" => "README",
            "config.hidden" => "Show Hidden",
            "config.proxy" => "Network Proxy",
            "config.proxyTooltip" => {
                "Used for downloading engine and checking updates. Leave empty to use system proxy."
            }
            "config.proxyPlaceholder" => "Leave empty for system proxy, e.g. 127.0.0.1:7897",

            "features.randomRoute" => "Add random suffix to server path to prevent scanning",
            "features.webdav" => "Enable WebDAV protocol for remote file management",
            "features.download" => "Allow visitors to download directory as ZIP",
            "features.readme" => "Auto-detect and render README files as homepage",
            "features.hidden" => "Show files and folders starting with .",

            "colorSchemes.squirrel" => "Squirrel",
            "colorSchemes.archlinux" => "Arch Linux",
            "colorSchemes.ayuDark" => "Ayu Dark",
            "colorSchemes.zenburn" => "Zenburn",
            "colorSchemes.monokai" => "Monokai",

            "status.running" => "Service Running",
            "status.notRunning" => "Service Not Running",
            "status.hint" => "Configure settings and click \"Start\"",
            "status.copy" => "Copy",
            "status.copied" => "Copied",
            "status.qrHint" => "Hover over address to show QR code",

            "log.title" => "Logs",
            "log.copy" => "Copy",
            "log.clear" => "Clear",
            "log.empty" => "No logs",

            "messages.engineNotInstalledInfo" => "Engine not installed, click to download",
            "messages.startDownloadEngine" => "Starting engine download...",
            "messages.selectFolderFirst" => "Please select a folder path first",
            "messages.downloadEngineFirst" => "Please download the engine first",
            "messages.startingService" => "Starting service...",
            "messages.stoppingService" => "Stopping service...",
            "messages.serviceStopped" => "Service stopped",
            "messages.serviceExitedUnexpectedly" => "Service process exited unexpectedly",
            "messages.logsCopied" => "Logs copied",
            "messages.linkCopied" => "Link copied",
            "messages.copyFailed" => "Copy failed",

            "update.checking" => "Checking for updates...",
            "update.downloadFinished" => "Download complete",
            "update.updateComplete" => "Update complete, restarting...",
            "update.alreadyLatest" => "Already up to date",
            "update.goToDownload" => "Go to Download",
            "update.later" => "Later",
            "update.releasePage" => "https://github.com/ISuuuu/miniserve-gui/releases/latest",
            "update.packageType.deb" => "DEB Package",
            "update.packageType.portable" => "Windows Portable",
            _ => "",
        },
    }
}

/// 将 `updater.rs` 返回的错误码转换为面向用户的本地化文案。
pub fn translate_update_error(locale: Locale, raw: &str) -> String {
    let (code, detail) = match raw.split_once(':') {
        Some((c, d)) => (c, d),
        None => (raw, ""),
    };

    match locale {
        Locale::ZhCn => match code {
            "NON_PORTABLE_INSTALL" => {
                "当前为非便携版本，不支持自动更新，请前往 GitHub Release 页面下载最新安装包。"
                    .into()
            }
            "DOWNLOAD_FAILED" => format!("下载更新失败: {detail}"),
            "MANIFEST_FETCH_FAILED" => format!("获取更新清单失败 (HTTP {detail})"),
            "MANIFEST_PARSE_FAILED" => format!("解析更新清单失败: {detail}"),
            "PLATFORM_NOT_AVAILABLE" => format!("当前平台 {detail} 无可用更新"),
            "SIGNATURE_MISSING" => "更新清单未提供签名，拒绝安装".into(),
            "SIGNATURE_INVALID" => "签名验证失败，文件可能已被篡改".into(),
            "PUBKEY_NOT_FOUND" => format!("无法获取签名公钥: {detail}"),
            "PUBKEY_PARSE_FAILED" => format!("解析签名公钥失败: {detail}"),
            "SIGNATURE_PARSE_FAILED" => format!("解析签名数据失败: {detail}"),
            "DOWNLOAD_CHUNK_FAILED" => format!("下载数据读取失败: {detail}"),
            "TEMP_FILE_FAILED" | "TEMP_FILE_OPEN_FAILED" | "TEMP_FILE_WRITE_FAILED"
            | "READ_TEMP_FAILED" => format!("创建临时文件失败: {detail}"),
            "NETWORK_ERROR" => format!("下载更新失败: {detail}"),
            "HTTP_ERROR" => format!("下载更新失败: HTTP {detail}"),
            "INSTALLER_LAUNCH_FAILED" => format!("启动安装程序失败: {detail}"),
            "PKEXEC_FAILED" => format!("权限提升失败 (pkexec): {detail}"),
            "APPIMAGE_RELAUNCH_FAILED" => format!("启动新版应用失败: {detail}"),
            "APPIMAGE_URL_PARSE_FAILED" => "无法从更新 URL 解析 AppImage 文件名".into(),
            "APPIMAGE_NAME_INVALID" => "AppImage 文件名无效".into(),
            "INSTALL_FAILED" => format!("更新安装失败: {detail}"),
            "REPLACE_FAILED" => format!("替换应用文件失败: {detail}"),
            "PROXY_FAILED" => format!("代理也无法访问: {detail}"),
            "PROXY_NOT_CONFIGURED" => "直连失败且未配置代理".into(),
            "INVALID_PROXY" => format!("代理地址无效: {detail}"),
            "DOWNLOAD_TIMEOUT" => "下载超时：30 秒内无数据返回".into(),
            "HEADER_TIMEOUT" => "等待服务器响应头超时 (30s)".into(),
            "FILE_WRITE_FAILED" => format!("写入文件失败: {detail}"),
            "FILE_FLUSH_FAILED" => format!("刷新文件缓冲失败: {detail}"),
            "INSECURE_DOWNLOAD_URL" => "下载地址未使用 HTTPS，已拒绝下载".into(),
            "DIGEST_FORMAT_UNSUPPORTED" => "不支持的校验和格式".into(),
            "DIGEST_MISMATCH" => "文件校验失败，下载内容可能已损坏或被篡改".into(),
            "DIGEST_READ_FAILED" => format!("读取文件校验和失败: {detail}"),
            _ => raw.to_string(),
        },
        Locale::En => match code {
            "NON_PORTABLE_INSTALL" => "Auto-update is not supported for non-portable installations. Please download the latest installer from GitHub Releases.".into(),
            "DOWNLOAD_FAILED" => format!("Download failed: {detail}"),
            "MANIFEST_FETCH_FAILED" => format!("Failed to fetch update manifest (HTTP {detail})"),
            "MANIFEST_PARSE_FAILED" => format!("Failed to parse update manifest: {detail}"),
            "PLATFORM_NOT_AVAILABLE" => format!("No update available for platform {detail}"),
            "SIGNATURE_MISSING" => "Update manifest has no signature, refusing to install".into(),
            "SIGNATURE_INVALID" => "Signature verification failed: file may have been tampered with".into(),
            "PUBKEY_NOT_FOUND" => format!("Signing public key not found: {detail}"),
            "PUBKEY_PARSE_FAILED" => format!("Failed to parse signing public key: {detail}"),
            "SIGNATURE_PARSE_FAILED" => format!("Failed to parse signature data: {detail}"),
            "DOWNLOAD_CHUNK_FAILED" => format!("Failed to read download data: {detail}"),
            "TEMP_FILE_FAILED" | "TEMP_FILE_OPEN_FAILED" | "TEMP_FILE_WRITE_FAILED"
            | "READ_TEMP_FAILED" => format!("Failed to create temporary file: {detail}"),
            "NETWORK_ERROR" => format!("Download failed: {detail}"),
            "HTTP_ERROR" => format!("Download failed: HTTP {detail}"),
            "INSTALLER_LAUNCH_FAILED" => format!("Failed to launch installer: {detail}"),
            "PKEXEC_FAILED" => format!("Privilege escalation failed (pkexec): {detail}"),
            "APPIMAGE_RELAUNCH_FAILED" => format!("Failed to launch updated app: {detail}"),
            "APPIMAGE_URL_PARSE_FAILED" => "Could not parse AppImage filename from update URL".into(),
            "APPIMAGE_NAME_INVALID" => "Invalid AppImage filename".into(),
            "INSTALL_FAILED" => format!("Update installation failed: {detail}"),
            "REPLACE_FAILED" => format!("Failed to replace application file: {detail}"),
            "PROXY_FAILED" => format!("Proxy also failed: {detail}"),
            "PROXY_NOT_CONFIGURED" => "Direct connection failed and no proxy configured".into(),
            "INVALID_PROXY" => format!("Invalid proxy address: {detail}"),
            "DOWNLOAD_TIMEOUT" => "Download timed out: no data for 30 seconds".into(),
            "HEADER_TIMEOUT" => "Timed out waiting for response headers (30s)".into(),
            "FILE_WRITE_FAILED" => format!("Failed to write file: {detail}"),
            "FILE_FLUSH_FAILED" => format!("Failed to flush file: {detail}"),
            "INSECURE_DOWNLOAD_URL" => "Download URL is not HTTPS, refusing download".into(),
            "DIGEST_FORMAT_UNSUPPORTED" => "Unsupported checksum format".into(),
            "DIGEST_MISMATCH" => {
                "Checksum mismatch: downloaded file may be corrupted or tampered with".into()
            }
            "DIGEST_READ_FAILED" => format!("Failed to compute file checksum: {detail}"),
            _ => raw.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_locale_explicit() {
        assert_eq!(resolve_locale("zh-CN"), Locale::ZhCn);
        assert_eq!(resolve_locale("en"), Locale::En);
        assert_eq!(LanguageSetting::parse("unknown"), LanguageSetting::Auto);
    }

    #[test]
    fn test_translate_update_error() {
        assert_eq!(
            translate_update_error(Locale::En, "SIGNATURE_INVALID"),
            "Signature verification failed: file may have been tampered with"
        );
        assert_eq!(
            translate_update_error(Locale::ZhCn, "MANIFEST_FETCH_FAILED:404"),
            "获取更新清单失败 (HTTP 404)"
        );
        assert_eq!(
            translate_update_error(Locale::En, "CUSTOM_ERR"),
            "CUSTOM_ERR"
        );

        let new_codes = [
            "INVALID_PROXY:bad",
            "DOWNLOAD_TIMEOUT:timeout",
            "HEADER_TIMEOUT:timeout",
            "FILE_WRITE_FAILED:disk full",
            "FILE_FLUSH_FAILED:io",
            "INSECURE_DOWNLOAD_URL",
            "DIGEST_FORMAT_UNSUPPORTED",
            "DIGEST_MISMATCH",
            "DIGEST_READ_FAILED:io",
        ];
        for raw in new_codes {
            assert_ne!(
                translate_update_error(Locale::ZhCn, raw),
                raw,
                "missing zh-CN translation: {raw}"
            );
            assert_ne!(
                translate_update_error(Locale::En, raw),
                raw,
                "missing en translation: {raw}"
            );
        }
    }

    #[test]
    fn test_settings_about_i18n_keys() {
        let keys = [
            "settings.modalTitle",
            "settings.modalSubtitle",
            "about.githubRepo",
            "about.upstream",
            "about.licenses",
            "licenses.modalTitle",
            "licenses.modalSubtitle",
            "licenses.back",
            "licenses.homepage",
            "licenses.footerHint",
            "log.copy",
            "messages.logsCopied",
            "messages.serviceExitedUnexpectedly",
        ];
        for key in keys {
            assert!(!text(Locale::ZhCn, key).is_empty(), "missing zh-CN: {key}");
            assert!(!text(Locale::En, key).is_empty(), "missing en: {key}");
        }
    }
}
