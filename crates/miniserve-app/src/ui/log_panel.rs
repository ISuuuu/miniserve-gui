use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;
use crate::ui::theme::Palette;

fn log_line_color(line: &str) -> Hsla {
    let lower = line.to_lowercase();
    if line.contains("[ERROR]") || lower.contains("error") || lower.contains("failed") {
        rgb(0xf87171).into()
    } else if line.contains("[WARN]") || lower.contains("warn") {
        rgb(0xfbbf24).into()
    } else if line.contains("[INFO]") || lower.contains("started") || line.contains("Server event")
    {
        rgb(0x38bdf8).into()
    } else if line.contains("http://") || line.contains("https://") {
        rgb(0x34d399).into()
    } else {
        rgb(0xe2e8f0).into()
    }
}

pub fn render_log_panel(app: &MiniserveApp, cx: &mut Context<MiniserveApp>) -> impl IntoElement {
    let locale: Locale = app.locale;
    let p = Palette::for_mode(app.is_dark);
    let logs = app.logs.clone();
    let log_count = logs.len();

    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .rounded(px(10.0))
        .overflow_hidden()
        .border_1()
        .border_color(p.border)
        .bg(p.surface)
        .shadow_sm()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .px(px(18.0))
                .py(px(9.0))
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
                            Icon::new(IconName::FileText)
                                .size(px(14.0))
                                .text_color(p.text_muted),
                        )
                        .child(text(locale, "log.title"))
                        .when(log_count > 0, |el| {
                            el.child(
                                div()
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded_full()
                                    .bg(p.surface_subtle)
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_muted)
                                    .child(log_count.to_string()),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            Button::new("btn-copy-logs")
                                .ghost()
                                .xsmall()
                                .h(px(24.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .text_size(px(12.0))
                                .disabled(log_count == 0)
                                .icon(Icon::new(IconName::Copy))
                                .label(text(locale, "log.copy"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.copy_logs(window, cx);
                                })),
                        )
                        .child(
                            Button::new("btn-clear-logs")
                                .ghost()
                                .xsmall()
                                .h(px(24.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .text_size(px(12.0))
                                .label(text(locale, "log.clear"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_logs(cx);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .id("log-scroll-box")
                .track_scroll(&app.log_scroll_handle)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .bg(p.terminal_bg)
                .px(px(18.0))
                .py(px(14.0))
                .flex()
                .flex_col()
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(px(12.0))
                .line_height(px(21.0))
                .child(if logs.is_empty() {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_color(rgb(0x64748b))
                        .child(
                            div()
                                .text_color(rgb(0x6366f1))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("$"),
                        )
                        .child(text(locale, "log.empty"))
                        .child(div().text_color(rgb(0x34d399)).child("▊"))
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .children(logs.into_iter().map(|entry| {
                            let color = log_line_color(&entry.text);
                            div()
                                .id(("log-line", entry.id))
                                .text_color(color)
                                .child(entry.text)
                        }))
                        .into_any_element()
                }),
        )
}
