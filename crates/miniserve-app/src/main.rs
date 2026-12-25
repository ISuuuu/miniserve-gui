#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::component::label::Label;
use gpui_kit::*;

struct PlaceholderApp;

impl Render for PlaceholderApp {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(Label::new("miniserve-gui"))
            .child(Label::new("gpui-kit Phase 0 skeleton"))
    }
}

fn main() {
    if miniserve_core::run_portable_update_helper_if_requested() {
        return;
    }

    #[cfg(debug_assertions)]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    miniserve_core::portable_updater::schedule_cleanup_from_environment();

    #[cfg(not(debug_assertions))]
    if let Err(e) = miniserve_core::autostart::sync_if_enabled() {
        log::warn!("同步开机自启路径失败: {}", e);
    }

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(1100.0), px(700.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("miniserve-gui".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| PlaceholderApp))
                .detach_and_log_err(cx);
        });
}
