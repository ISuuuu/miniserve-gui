use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;

pub fn render_status_card(app: &MiniserveApp, cx: &mut Context<MiniserveApp>) -> impl IntoElement {
    let locale: Locale = app.locale;
    let is_dark = app.is_dark;
    let running = app.server_status.running;
    let pid = app.server_status.pid;
    let urls = app.server_urls.clone();
    let hovered_idx = app.hovered_url_idx;
    let qr_to_show = hovered_idx
        .and_then(|i| app.qr_images.get(i))
        .and_then(|o| o.clone());
    let copy_success = app.copy_success.clone();

    let card_bg = if is_dark {
        rgb(0x0f172a)
    } else {
        rgb(0xffffff)
    };
    let border = cx.theme().border;
    let text_main = if is_dark {
        rgb(0xf8fafc)
    } else {
        rgb(0x0f172a)
    };
    let text_muted = cx.theme().muted_foreground;
    let item_bg = if is_dark {
        rgb(0x1e293b)
    } else {
        rgb(0xf8fafc)
    };
    let item_hover = if is_dark {
        hsla(217.0 / 360.0, 0.91, 0.60, 0.14)
    } else {
        hsla(221.0 / 360.0, 0.83, 0.53, 0.08)
    };
    let link_color = if is_dark {
        rgb(0x60a5fa)
    } else {
        rgb(0x2563eb)
    };
    let qr_bg = if is_dark {
        rgb(0x1e293b)
    } else {
        rgb(0xfafafa)
    };

    div()
        .flex_shrink_0()
        .w_full()
        .rounded(px(10.0))
        .bg(card_bg)
        .border_1()
        .border_color(border)
        .when(running, |card| {
            let pid_label = match (locale, pid) {
                (_, Some(p)) => format!("PID {p}"),
                (_, None) => "PID -".to_string(),
            };
            card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(16.0))
                    .py(px(10.0))
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_main)
                            .child(Icon::new(IconName::Cpu).small())
                            .child(text(locale, "status.running")),
                    )
                    .child(Tag::success().small().child(pid_label)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(20.0))
                    .p(px(16.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_h(px(160.0))
                            .id("url-list-scroll")
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .children(urls.into_iter().enumerate().map(|(idx, url)| {
                                let is_active = hovered_idx == Some(idx);
                                let copied = copy_success.contains(&idx);
                                let open_url = url.clone();
                                let copy_url = url.clone();
                                div()
                                    .id(("url-row", idx))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if is_active {
                                        item_hover
                                    } else {
                                        item_bg.into()
                                    })
                                    .hover(move |s| s.bg(item_hover))
                                    .on_hover(cx.listener(move |this, hovered, _, cx| {
                                        if *hovered {
                                            this.hovered_url_idx = Some(idx);
                                        } else if this.hovered_url_idx == Some(idx) {
                                            this.hovered_url_idx = None;
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .id(("url-link", idx))
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(link_color)
                                            .cursor_pointer()
                                            .child(url)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_external_url(&open_url, window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new(("url-copy", idx))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(if copied {
                                                IconName::Check
                                            } else {
                                                IconName::Copy
                                            }))
                                            .label(if copied {
                                                text(locale, "status.copied")
                                            } else {
                                                text(locale, "status.copy")
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.copy_url(&copy_url, idx, window, cx);
                                            })),
                                    )
                            })),
                    )
                    .child(
                        div()
                            .size(px(150.0))
                            .flex_shrink_0()
                            .rounded(px(8.0))
                            .bg(qr_bg)
                            .border_1()
                            .border_color(border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .overflow_hidden()
                            .child(if let Some(qr) = qr_to_show {
                                img(qr).size(px(134.0)).rounded(px(6.0)).into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(8.0))
                                    .px(px(10.0))
                                    .text_color(text_muted)
                                    .child(Icon::new(IconName::QrCode).size(px(40.0)).opacity(0.45))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_center()
                                            .child(text(locale, "status.qrHint")),
                                    )
                                    .into_any_element()
                            }),
                    ),
            )
        })
        .when(!running, |card| {
            card.child(
                div()
                    .py(px(28.0))
                    .px(px(16.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(text_main)
                            .child(Icon::new(IconName::Cpu).small())
                            .child(text(locale, "status.notRunning")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(text_muted)
                            .child(text(locale, "status.hint")),
                    ),
            )
        })
}
