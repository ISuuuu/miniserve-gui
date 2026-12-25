use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Disableable, Icon, Sizable, TitleBar};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::{handle_linux_window_close, MiniserveApp};
use crate::ui::theme::{status_badge, Palette};

pub fn render_csd_titlebar(app: &MiniserveApp) -> impl IntoElement {
    let p = Palette::for_mode(app.is_dark);
    let app_icon = app.app_icon.clone();
    let is_quitting = app.is_quitting.clone();
    let core_state = app.core_state.clone();
    let tray = app.tray.clone();
    let active_window = app.active_window.clone();

    TitleBar::new()
        .bg(p.sidebar_bg)
        .border_color(p.border)
        .text_color(p.text_main)
        .on_close_window(move |_, window, cx| {
            handle_linux_window_close(&is_quitting, &core_state, &tray, &active_window, cx);
            window.remove_window();
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .when_some(app_icon, |el, icon| {
                    el.child(img(icon).size(px(16.0)).rounded(px(3.0)))
                })
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_main)
                        .whitespace_nowrap()
                        .child("miniserve-gui"),
                ),
        )
}

pub fn render_header(app: &MiniserveApp, cx: &mut Context<MiniserveApp>) -> impl IntoElement {
    let locale: Locale = app.locale;
    let is_dark = app.is_dark;
    let p = Palette::for_mode(is_dark);
    let running = app.server_status.running;
    let server_loading = app.server_loading;
    let engine_exists = app.engine_status.exists;
    let engine_version = app.engine_status.version.clone();
    let engine_downloading = app.engine_downloading;
    let engine_progress = app.engine_progress;
    let update_downloading = app.update_downloading;
    let update_progress = app.update_progress;
    let has_update = app.has_update;

    let start_label = if running {
        text(locale, "header.restart")
    } else {
        text(locale, "header.start")
    };

    let engine_btn_label = if engine_downloading {
        match locale {
            Locale::ZhCn => format!("下载中 {:.0}%", engine_progress),
            Locale::En => format!("Downloading {:.0}%", engine_progress),
        }
    } else if engine_exists {
        text(locale, "header.updateEngine").to_string()
    } else {
        text(locale, "header.downloadEngine").to_string()
    };

    let engine_tag_text = if engine_exists {
        match engine_version {
            Some(v) => format!("{} ({})", text(locale, "header.engineReady"), v),
            None => text(locale, "header.engineReady").to_string(),
        }
    } else {
        text(locale, "header.engineNotInstalled").to_string()
    };

    div()
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .justify_between()
                .px(px(20.0))
                .py(px(10.0))
                .bg(p.surface)
                .border_b_1()
                .border_color(p.border)
                .shadow_sm()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            Button::new("btn-start")
                                .success()
                                .outline()
                                .small()
                                .h(px(28.0))
                                .px(px(11.0))
                                .rounded(px(8.0))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .loading(server_loading)
                                .icon(Icon::new(IconName::Play))
                                .label(start_label)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.start_server_action(false, window, cx);
                                })),
                        )
                        .when(running, |el| {
                            el.child(
                                Button::new("btn-stop")
                                    .danger()
                                    .outline()
                                    .small()
                                    .h(px(28.0))
                                    .px(px(11.0))
                                    .rounded(px(8.0))
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .loading(server_loading)
                                    .icon(Icon::new(IconName::Pause))
                                    .label(text(locale, "header.stop"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.stop_server_action(cx);
                                    })),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(if engine_exists {
                            status_badge(
                                engine_tag_text,
                                p.success_dot,
                                p.success_soft,
                                p.success_border,
                                p.success,
                            )
                        } else {
                            status_badge(
                                engine_tag_text,
                                p.warning_dot,
                                p.warning_soft,
                                p.warning_border,
                                p.warning,
                            )
                        })
                        .child(
                            Button::new("btn-engine")
                                .small()
                                .h(px(28.0))
                                .px(px(11.0))
                                .rounded(px(8.0))
                                .text_size(px(13.0))
                                .when(!engine_exists, |b| b.primary())
                                .when(engine_exists, |b| b.outline())
                                .loading(engine_downloading)
                                .disabled(running || engine_downloading)
                                .icon(Icon::new(if engine_exists {
                                    IconName::RefreshCw
                                } else {
                                    IconName::Download
                                }))
                                .label(engine_btn_label)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.download_engine_action(window, cx);
                                })),
                        )
                        .child(div().w(px(1.0)).h(px(16.0)).bg(p.border))
                        .child(
                            Button::new("btn-theme")
                                .secondary()
                                .small()
                                .size(px(28.0))
                                .rounded(px(9999.0))
                                .icon(Icon::new(if is_dark {
                                    IconName::Sun
                                } else {
                                    IconName::Moon
                                }))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_theme(window, cx);
                                })),
                        )
                        .child(
                            div()
                                .relative()
                                .child(
                                    Button::new("btn-settings")
                                        .secondary()
                                        .small()
                                        .size(px(28.0))
                                        .rounded(px(9999.0))
                                        .icon(Icon::new(IconName::Settings))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_settings(cx);
                                        })),
                                )
                                .when(has_update, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .top(px(-1.0))
                                            .right(px(-1.0))
                                            .size(px(9.0))
                                            .rounded_full()
                                            .bg(p.danger_dot)
                                            .border_1()
                                            .border_color(p.surface),
                                    )
                                }),
                        ),
                ),
        )
        .when(engine_downloading, |el| {
            el.child(
                div()
                    .px(px(20.0))
                    .py(px(6.0))
                    .bg(p.surface)
                    .border_b_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div().flex_1().child(
                            Progress::new("engine-download-progress")
                                .small()
                                .value(engine_progress as f32),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(format!("{:.1}%", engine_progress)),
                    ),
            )
        })
        .when(update_downloading, |el| {
            let label = match locale {
                Locale::ZhCn => format!("正在下载更新 {:.1}%", update_progress),
                Locale::En => format!("Downloading update {:.1}%", update_progress),
            };
            el.child(
                div()
                    .px(px(20.0))
                    .py(px(6.0))
                    .bg(p.surface)
                    .border_b_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div().flex_1().child(
                            Progress::new("update-download-progress")
                                .small()
                                .value(update_progress as f32),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(label),
                    ),
            )
        })
}
