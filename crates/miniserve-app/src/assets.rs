use std::borrow::Cow;

use gpui_kit::assets::{icon_assets, Assets as DefaultAssets};
use gpui_kit::{AssetSource, Result, SharedString};

/// 内嵌托盘与关于页图标（确保 Windows 便携版为严格单文件 exe）。
pub const TRAY_ICON_PNG: &[u8] = include_bytes!("../../../packaging/icons/32x32.png");
pub const APP_ICON_PNG: &[u8] = include_bytes!("../../../packaging/icons/128x128.png");

icon_assets!(
    ExtraIcons,
    [
        Play,
        Pause,
        Download,
        RefreshCw,
        Sun,
        Moon,
        Settings,
        FolderOpen,
        Copy,
        Check,
        X,
        Globe,
        Power,
        Lock,
        Image,
        Zap,
        Cpu,
        FileText,
        QrCode,
        ChevronsUpDown,
    ]
);

/// 组合组件默认图标与本项目用到的额外 Lucide 图标，全部编译期内嵌。
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Ok(Some(data)) = ExtraIcons.load(path) {
            return Ok(Some(data));
        }
        DefaultAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = ExtraIcons.list(path)?;
        for entry in DefaultAssets.list(path)? {
            if !items.contains(&entry) {
                items.push(entry);
            }
        }
        Ok(items)
    }
}
