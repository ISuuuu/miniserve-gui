use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;

pub fn render_about_modal(app: &MiniserveApp, cx: &mut Context<MiniserveApp>) -> impl IntoElement {
    let locale: Locale = app.locale;
    let is_dark = app.is_dark;
    let modal_bg = if is_dark {
        rgb(0x0f172a)
    } else {
        rgb(0xffffff)
    };
    let text_main = if is_dark {
        rgb(0xf8fafc)
    } else {
        rgb(0x0f172a)
    };
    let link_color = if is_dark {
        rgb(0x60a5fa)
    } else {
        rgb(0x2563eb)
    };
    let text_muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let version = env!("CARGO_PKG_VERSION");
    let has_update = app.has_update;
    let available_ver = app.available_update.as_ref().map(|u| u.version.clone());
    let busy = app.checking_update || app.update_downloading;
    let update_downloading = app.update_downloading;
    let update_progress = app.update_progress;
    let icon_image = app.app_icon.clone();

    div()
        .id("about-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(hsla(0.0, 0.0, 0.0, 0.45))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.about_open = false;
            cx.notify();
        }))
        .child(
            div()
                .id("about-modal-card")
                .w(px(380.0))
                .rounded(px(12.0))
                .bg(modal_bg)
                .border_1()
                .border_color(border)
                .shadow_lg()
                .p(px(24.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.0))
                .on_click(|_, _, cx| cx.stop_propagation())
                .when_some(icon_image, |el, icon| {
                    el.child(img(icon).size(px(56.0)).rounded(px(12.0)))
                })
                .child(
                    div()
                        .id("about-project-link")
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(text_main)
                        .cursor_pointer()
                        .child("miniserve-gui")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_external_url(
                                "https://github.com/ISuuuu/miniserve-gui",
                                window,
                                cx,
                            );
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(Tag::primary().small().child(format!("v{version}")))
                        .when_some(if has_update { available_ver } else { None }, |row, ver| {
                            let label = match locale {
                                Locale::ZhCn => format!("发现新版本 v{ver}"),
                                Locale::En => format!("New version v{ver} available"),
                            };
                            row.child(Tag::danger().small().child(label))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(4.0))
                        .text_sm()
                        .text_color(text_muted)
                        .child(text(locale, "app.description"))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .text_xs()
                                .child(text(locale, "app.basedOnPrefix"))
                                .child(
                                    div()
                                        .id("about-upstream-link")
                                        .text_color(link_color)
                                        .cursor_pointer()
                                        .child("svenstaro/miniserve")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_external_url(
                                                "https://github.com/svenstaro/miniserve",
                                                window,
                                                cx,
                                            );
                                        })),
                                ),
                        ),
                )
                .when(update_downloading, |el| {
                    let label = match locale {
                        Locale::ZhCn => format!("正在下载更新 {:.1}%", update_progress),
                        Locale::En => format!("Downloading update {:.1}%", update_progress),
                    };
                    el.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                Progress::new("about-update-progress")
                                    .small()
                                    .value(update_progress as f32),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(text_muted)
                                    .text_center()
                                    .child(label),
                            ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .pt(px(8.0))
                        .child(if has_update {
                            Button::new("btn-update-now")
                                .primary()
                                .small()
                                .loading(busy)
                                .disabled(busy)
                                .icon(Icon::new(IconName::Download))
                                .label(text(locale, "about.updateNow"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.check_or_install_update_action(window, cx);
                                }))
                        } else {
                            Button::new("btn-check-update")
                                .primary()
                                .outline()
                                .small()
                                .loading(busy)
                                .disabled(busy)
                                .label(text(locale, "about.checkUpdate"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.check_or_install_update_action(window, cx);
                                }))
                        })
                        .child(
                            Button::new("btn-close-about")
                                .outline()
                                .small()
                                .label(text(locale, "about.close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.about_open = false;
                                    cx.notify();
                                })),
                        ),
                ),
        )
}

pub fn render_deb_update_modal(
    app: &MiniserveApp,
    cx: &mut Context<MiniserveApp>,
) -> impl IntoElement {
    let locale: Locale = app.locale;
    let is_dark = app.is_dark;
    let modal_bg = if is_dark {
        rgb(0x0f172a)
    } else {
        rgb(0xffffff)
    };
    let text_main = if is_dark {
        rgb(0xf8fafc)
    } else {
        rgb(0x0f172a)
    };
    let text_muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let ver = app
        .available_update
        .as_ref()
        .map(|u| u.version.as_str())
        .unwrap_or("");
    let content = match locale {
        Locale::ZhCn => format!(
            "发现新版本 v{ver}，当前 [DEB安装版] 不支持自动更新。是否前往下载页面手动更新？"
        ),
        Locale::En => format!(
            "New version v{ver} found, but [DEB Package] does not support auto-update. Go to download page?"
        ),
    };

    div()
        .id("deb-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(hsla(0.0, 0.0, 0.0, 0.50))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.deb_update_prompt_open = false;
            cx.notify();
        }))
        .child(
            div()
                .id("deb-modal-card")
                .w(px(380.0))
                .rounded(px(12.0))
                .bg(modal_bg)
                .border_1()
                .border_color(border)
                .shadow_lg()
                .p(px(20.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(text_main)
                        .child(text(locale, "about.checkUpdate")),
                )
                .child(div().text_sm().text_color(text_muted).child(content))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(
                            Button::new("btn-deb-later")
                                .outline()
                                .small()
                                .label(text(locale, "update.later"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.deb_update_prompt_open = false;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("btn-deb-download")
                                .primary()
                                .small()
                                .label(text(locale, "update.goToDownload"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.deb_update_prompt_open = false;
                                    let url = text(locale, "update.releasePage");
                                    this.open_external_url(url, window, cx);
                                })),
                        ),
                ),
        )
}
