use std::sync::Arc;

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::assets::TRAY_ICON_PNG;

const MENU_SHOW_ID: &str = "show";
const MENU_QUIT_ID: &str = "quit";

pub struct TrayController {
    _tray: TrayIcon,
    show_item: MenuItem,
    quit_item: MenuItem,
}

impl TrayController {
    pub fn new(
        show_text: &str,
        quit_text: &str,
        on_show: impl Fn() + Send + Sync + 'static,
        on_quit: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let img = image::load_from_memory(TRAY_ICON_PNG)
            .map_err(|e| format!("解码托盘图标失败: {e}"))?
            .into_rgba8();
        let (width, height) = img.dimensions();
        let icon = Icon::from_rgba(img.into_raw(), width, height).map_err(|e| format!("{e:?}"))?;

        let show_item = MenuItem::with_id(MENU_SHOW_ID, show_text, true, None);
        let quit_item = MenuItem::with_id(MENU_QUIT_ID, quit_text, true, None);
        let menu = Menu::new();
        menu.append(&show_item).map_err(|e| e.to_string())?;
        menu.append(&quit_item).map_err(|e| e.to_string())?;

        let tray = TrayIconBuilder::new()
            .with_tooltip("miniserve-gui")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| format!("创建系统托盘失败: {e}"))?;

        let on_show = Arc::new(on_show);
        let on_quit = Arc::new(on_quit);

        let on_show_click = on_show.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                on_show_click();
            }
        }));

        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            match event.id.as_ref() {
                MENU_SHOW_ID => on_show(),
                MENU_QUIT_ID => on_quit(),
                _ => {}
            }
        })));

        Ok(Self {
            _tray: tray,
            show_item,
            quit_item,
        })
    }

    pub fn update_texts(&self, show_text: &str, quit_text: &str) {
        self.show_item.set_text(show_text);
        self.quit_item.set_text(quit_text);
    }
}
