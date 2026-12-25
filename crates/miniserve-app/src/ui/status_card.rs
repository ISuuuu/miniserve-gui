use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{format_url_scroll_hint, text, Locale};

use crate::app::MiniserveApp;
use crate::ui::theme::{pill_badge, Palette};

const URL_LIST_MAX_HEIGHT: f32 = 158.0;
const URL_VISIBLE_COUNT: usize = 3;

fn should_show_url_scroll_hint(url_count: usize, max_scroll_offset_y: Pixels) -> bool {
    url_count > URL_VISIBLE_COUNT || max_scroll_offset_y > px(1.0)
}

pub fn render_status_card(app: &MiniserveApp, cx: &mut Context<MiniserveApp>) -> impl IntoElement {
    let locale: Locale = app.locale;
    let is_dark = app.is_dark;
    let p = Palette::for_mode(is_dark);
    let running = app.server_status.running;
    let pid = app.server_status.pid;
    let urls = app.server_urls.clone();
    let url_count = urls.len();
    let has_url_overflow =
        should_show_url_scroll_hint(url_count, app.url_scroll_handle.max_offset().y);
    let hovered_idx = app.hovered_url_idx;
    let qr_to_show = hovered_idx
        .and_then(|i| app.qr_images.get(i))
        .and_then(|o| o.clone());
    let copy_success = app.copy_success.clone();

    let primary_soft = p.primary_soft;
    let primary_border = p.primary_border;
    let surface_subtle = p.surface_subtle;
    let link_color = p.primary;
    let success_fg = p.success;

    div()
        .flex_shrink_0()
        .w_full()
        .rounded(px(10.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .when(running, |card| {
            let pid_label = match pid {
                Some(p) => format!("PID {p}"),
                None => "PID -".to_string(),
            };
            card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(18.0))
                    .py(px(10.0))
                    .border_b_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_main)
                            .child(
                                div()
                                    .size(px(8.0))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .bg(p.success_dot),
                            )
                            .child(
                                Icon::new(IconName::Cpu)
                                    .size(px(14.0))
                                    .text_color(p.text_muted),
                            )
                            .child(text(locale, "status.running")),
                    )
                    .child(pill_badge(
                        pid_label,
                        p.success_soft,
                        p.success_border,
                        p.success,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(20.0))
                    .px(px(18.0))
                    .py(px(16.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .max_w(px(480.0))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id("url-list-scroll")
                                            .track_scroll(&app.url_scroll_handle)
                                            .w_full()
                                            .max_h(px(URL_LIST_MAX_HEIGHT))
                                            .overflow_y_scroll()
                                            .when(has_url_overflow, |el| el.pr(px(14.0)))
                                            .flex()
                                            .flex_col()
                                            .gap(px(7.0))
                                            .children(urls.into_iter().enumerate().map(
                                                |(idx, url)| {
                                                    let is_active = hovered_idx == Some(idx);
                                                    let copied = copy_success.contains(&idx);
                                                    let open_url = url.clone();
                                                    let copy_url = url.clone();
                                                    div()
                                                        .id(("url-row", idx))
                                                        .w_full()
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(10.0))
                                                        .px(px(14.0))
                                                        .py(px(7.0))
                                                        .rounded(px(8.0))
                                                        .border_1()
                                                        .border_color(if is_active {
                                                            primary_border
                                                        } else {
                                                            transparent_black()
                                                        })
                                                        .bg(if is_active {
                                                            primary_soft
                                                        } else {
                                                            surface_subtle
                                                        })
                                                        .hover(move |s| {
                                                            s.bg(primary_soft)
                                                                .border_color(primary_border)
                                                        })
                                                        .on_hover(cx.listener(
                                                            move |this, hovered, _, cx| {
                                                                if *hovered {
                                                                    this.hovered_url_idx =
                                                                        Some(idx);
                                                                } else if this.hovered_url_idx
                                                                    == Some(idx)
                                                                {
                                                                    this.hovered_url_idx = None;
                                                                }
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(
                                                            div()
                                                                .id(("url-link", idx))
                                                                .flex_1()
                                                                .min_w_0()
                                                                .overflow_hidden()
                                                                .text_ellipsis()
                                                                .whitespace_nowrap()
                                                                .text_size(px(13.5))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(link_color)
                                                                .cursor_pointer()
                                                                .child(url)
                                                                .on_click(cx.listener(
                                                                    move |this, _, window, cx| {
                                                                        this.open_external_url(
                                                                            &open_url, window, cx,
                                                                        );
                                                                    },
                                                                )),
                                                        )
                                                        .child(
                                                            Button::new(("url-copy", idx))
                                                                .ghost()
                                                                .xsmall()
                                                                .h(px(24.0))
                                                                .px(px(8.0))
                                                                .rounded(px(6.0))
                                                                .text_size(px(12.0))
                                                                .when(copied, |b| {
                                                                    b.text_color(success_fg)
                                                                })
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
                                                                .on_click(cx.listener(
                                                                    move |this, _, window, cx| {
                                                                        this.copy_url(
                                                                            &copy_url, idx, window,
                                                                            cx,
                                                                        );
                                                                    },
                                                                )),
                                                        )
                                                },
                                            )),
                                    )
                                    .child(
                                        div().absolute().inset_0().child(
                                            Scrollbar::vertical(&app.url_scroll_handle)
                                                .id("url-list-scrollbar")
                                                .mode(ScrollbarMode::Always)
                                                .viewport_from_layout()
                                                .styles(|styles| {
                                                    styles
                                                        .track(|s| {
                                                            s.width(px(10.0))
                                                                .bg(transparent_black())
                                                        })
                                                        .track_hover(|s| {
                                                            s.width(px(10.0)).bg(p.surface_subtle)
                                                        })
                                                        .track_active(|s| {
                                                            s.width(px(10.0)).bg(p.surface_subtle)
                                                        })
                                                        .thumb(|s| {
                                                            s.bg(p.border_strong)
                                                                .width(px(5.0))
                                                                .inset(px(2.5))
                                                                .radius(px(9999.0))
                                                                .min_length(px(28.0))
                                                        })
                                                        .thumb_hover(|s| {
                                                            s.bg(p.text_hint)
                                                                .width(px(6.0))
                                                                .inset(px(2.0))
                                                                .radius(px(9999.0))
                                                                .min_length(px(28.0))
                                                        })
                                                        .thumb_active(|s| {
                                                            s.bg(p.text_muted)
                                                                .width(px(6.0))
                                                                .inset(px(2.0))
                                                                .radius(px(9999.0))
                                                                .min_length(px(28.0))
                                                        })
                                                }),
                                        ),
                                    ),
                            )
                            .when(has_url_overflow, |el| {
                                el.child(
                                    div()
                                        .w_full()
                                        .max_w(px(480.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(4.0))
                                        .text_size(px(11.5))
                                        .text_color(p.text_muted)
                                        .child(
                                            Icon::new(IconName::ChevronsUpDown)
                                                .size(px(12.0))
                                                .text_color(p.text_muted),
                                        )
                                        .child(format_url_scroll_hint(locale, url_count)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .size(px(152.0))
                            .flex_shrink_0()
                            .rounded(px(10.0))
                            .bg(p.qr_bg)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .overflow_hidden()
                            .child(if let Some(qr) = qr_to_show {
                                div()
                                    .p(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(0xffffff))
                                    .when(is_dark, |el| el.opacity(0.92))
                                    .child(img(qr).size(px(128.0)).rounded(px(4.0)))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(8.0))
                                    .px(px(10.0))
                                    .text_color(p.text_muted)
                                    .child(Icon::new(IconName::QrCode).size(px(44.0)).opacity(0.38))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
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
                    .py(px(22.0))
                    .px(px(18.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .size(px(34.0))
                            .rounded(px(10.0))
                            .bg(p.surface_subtle)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(IconName::Cpu)
                                    .size(px(16.0))
                                    .text_color(p.text_muted),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_main)
                            .child(text(locale, "status.notRunning")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.text_muted)
                            .child(text(locale, "status.hint")),
                    ),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::should_show_url_scroll_hint;
    use gpui_kit::px;

    #[test]
    fn test_should_show_url_scroll_hint() {
        assert!(!should_show_url_scroll_hint(0, px(0.0)));
        assert!(!should_show_url_scroll_hint(3, px(0.0)));
        assert!(!should_show_url_scroll_hint(3, px(1.0)));
        assert!(should_show_url_scroll_hint(4, px(0.0)));
        assert!(should_show_url_scroll_hint(2, px(12.0)));
    }
}
