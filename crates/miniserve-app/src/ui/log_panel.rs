use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;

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
    let is_dark = app.is_dark;
    let header_bg = if is_dark {
        rgb(0x0f172a)
    } else {
        rgb(0xffffff)
    };
    let text_main = if is_dark {
        rgb(0xf8fafc)
    } else {
        rgb(0x0f172a)
    };
    let border = cx.theme().border;
    let logs = app.logs.clone();

    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .rounded(px(10.0))
        .overflow_hidden()
        .border_1()
        .border_color(border)
        .bg(header_bg)
        .flex()
        .flex_col()
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .px(px(16.0))
                .py(px(8.0))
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
                        .child(Icon::new(IconName::FileText).small())
                        .child(text(locale, "log.title")),
                )
                .child(
                    Button::new("btn-clear-logs")
                        .ghost()
                        .xsmall()
                        .label(text(locale, "log.clear"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clear_logs(cx);
                        })),
                ),
        )
        .child(
            div()
                .id("log-scroll-box")
                .track_scroll(&app.log_scroll_handle)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .bg(rgb(0x0f172a))
                .px(px(16.0))
                .py(px(12.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .child(if logs.is_empty() {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_color(rgb(0x64748b))
                        .child(div().text_color(rgb(0x6366f1)).child("$"))
                        .child(text(locale, "log.empty"))
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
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
