use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;

pub fn render_header(app: &MiniserveApp, cx: &mut Context<MiniserveApp>) -> impl IntoElement {
    let locale: Locale = app.locale;
    let is_dark = app.is_dark;
    let running = app.server_status.running;
    let server_loading = app.server_loading;
    let engine_exists = app.engine_status.exists;
    let engine_version = app.engine_status.version.clone();
    let engine_downloading = app.engine_downloading;
    let engine_progress = app.engine_progress;
    let update_downloading = app.update_downloading;
    let update_progress = app.update_progress;
    let has_update = app.has_update;
    let menu_open = app.menu_open;

    let bg = if is_dark {
        rgb(0x0f172a)
    } else {
        rgb(0xffffff)
    };
    let border = cx.theme().border;
    let menu_bg = if is_dark {
        rgb(0x1e293b)
    } else {
        rgb(0xffffff)
    };
    let hover_bg = if is_dark {
        rgb(0x334155)
    } else {
        rgb(0xf1f5f9)
    };
    let text_main = if is_dark {
        rgb(0xf8fafc)
    } else {
        rgb(0x0f172a)
    };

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
                .px(px(16.0))
                .py(px(10.0))
                .bg(bg)
                .border_b_1()
                .border_color(border)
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
                        .gap(px(8.0))
                        .child(if engine_exists {
                            Tag::success().small().child(engine_tag_text)
                        } else {
                            Tag::warning().small().child(engine_tag_text)
                        })
                        .child(
                            Button::new("btn-engine")
                                .small()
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
                        .child(
                            Button::new("btn-theme")
                                .ghost()
                                .small()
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
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    Button::new("btn-menu")
                                        .ghost()
                                        .small()
                                        .icon(Icon::new(IconName::Settings))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.menu_open = !this.menu_open;
                                            this.path_history_open = false;
                                            cx.notify();
                                        })),
                                )
                                .when(has_update, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .top(px(2.0))
                                            .right(px(2.0))
                                            .size(px(8.0))
                                            .rounded_full()
                                            .bg(rgb(0xf43f5e)),
                                    )
                                })
                                .when(menu_open, |el| {
                                    el.child(deferred(
                                        div()
                                            .id("header-menu-popup")
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .absolute()
                                            .top(px(34.0))
                                            .right_0()
                                            .w(px(148.0))
                                            .p(px(4.0))
                                            .rounded(px(8.0))
                                            .bg(menu_bg)
                                            .border_1()
                                            .border_color(border)
                                            .shadow_md()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .id("menu-item-settings")
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .rounded(px(6.0))
                                                    .text_sm()
                                                    .text_color(text_main)
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover_bg))
                                                    .child(text(locale, "header.settings"))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.open_settings(cx);
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("menu-item-about")
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .rounded(px(6.0))
                                                    .text_sm()
                                                    .text_color(text_main)
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover_bg))
                                                    .child(text(locale, "header.about"))
                                                    .when(has_update, |row| {
                                                        row.child(
                                                            div()
                                                                .size(px(7.0))
                                                                .rounded_full()
                                                                .bg(rgb(0xf43f5e)),
                                                        )
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.open_about(cx);
                                                    })),
                                            ),
                                    ))
                                }),
                        ),
                ),
        )
        .when(engine_downloading, |el| {
            el.child(
                div()
                    .px(px(16.0))
                    .py(px(4.0))
                    .bg(bg)
                    .border_b_1()
                    .border_color(border)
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
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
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
                    .px(px(16.0))
                    .py(px(4.0))
                    .bg(bg)
                    .border_b_1()
                    .border_color(border)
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
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(label),
                    ),
            )
        })
}
