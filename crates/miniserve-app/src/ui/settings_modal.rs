use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;

pub fn render_settings_modal(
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
    let card_bg = if is_dark {
        rgb(0x1e293b)
    } else {
        rgb(0xf8fafc)
    };
    let text_main = if is_dark {
        rgb(0xf8fafc)
    } else {
        rgb(0x0f172a)
    };
    let primary = if is_dark {
        rgb(0x60a5fa)
    } else {
        rgb(0x2563eb)
    };
    let text_muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let autostart_enabled = app.autostart_enabled;
    let autostart_busy = app.autostart_busy;
    let silent_start = app.config.silent_start;

    div()
        .id("settings-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(hsla(0.0, 0.0, 0.0, 0.45))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.settings_open = false;
            cx.notify();
        }))
        .child(
            div()
                .id("settings-modal-card")
                .w(px(460.0))
                .rounded(px(12.0))
                .bg(modal_bg)
                .border_1()
                .border_color(border)
                .shadow_lg()
                .overflow_hidden()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(18.0))
                        .py(px(12.0))
                        .border_b_1()
                        .border_color(border)
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(text_main)
                                .child(text(locale, "settings.title")),
                        )
                        .child(
                            Button::new("btn-close-settings-x")
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::X))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_open = false;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .p(px(18.0))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(primary)
                                        .child(Icon::new(IconName::Globe).small())
                                        .child(text(locale, "settings.groupGeneral")),
                                )
                                .child(
                                    div()
                                        .rounded(px(10.0))
                                        .bg(card_bg)
                                        .border_1()
                                        .border_color(border)
                                        .p(px(12.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(12.0))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(text_main)
                                                        .child(text(locale, "settings.language")),
                                                )
                                                .child(div().w(px(160.0)).child(
                                                    Select::new(&app.language_select).small(),
                                                )),
                                        )
                                        .child(div().h(px(1.0)).w_full().bg(border))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(text_main)
                                                        .child(text(locale, "config.proxy")),
                                                )
                                                .child(Input::new(&app.proxy_input).small())
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(text_muted)
                                                        .child(text(locale, "config.proxyTooltip")),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(primary)
                                        .child(Icon::new(IconName::Power).small())
                                        .child(text(locale, "settings.groupStartup")),
                                )
                                .child(
                                    div()
                                        .rounded(px(10.0))
                                        .bg(card_bg)
                                        .border_1()
                                        .border_color(border)
                                        .p(px(12.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(12.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(2.0))
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .text_color(text_main)
                                                                .child(text(
                                                                    locale,
                                                                    "settings.autostart",
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(text_muted)
                                                                .child(text(
                                                                    locale,
                                                                    "settings.autostartHint",
                                                                )),
                                                        ),
                                                )
                                                .child(
                                                    Switch::new("switch-autostart")
                                                        .checked(autostart_enabled)
                                                        .disabled(autostart_busy)
                                                        .on_change(cx.listener(
                                                            |this, checked, _, cx| {
                                                                this.set_autostart_action(
                                                                    *checked, cx,
                                                                );
                                                            },
                                                        )),
                                                ),
                                        )
                                        .child(div().h(px(1.0)).w_full().bg(border))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(12.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(2.0))
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .text_color(if autostart_enabled {
                                                                    text_main.into()
                                                                } else {
                                                                    text_muted
                                                                })
                                                                .child(text(
                                                                    locale,
                                                                    "settings.silentStart",
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(text_muted)
                                                                .child(text(
                                                                    locale,
                                                                    "settings.silentStartHint",
                                                                )),
                                                        ),
                                                )
                                                .child(
                                                    Switch::new("switch-silent-start")
                                                        .checked(silent_start)
                                                        .disabled(!autostart_enabled)
                                                        .on_change(cx.listener(
                                                            |this, checked, _, cx| {
                                                                this.config.silent_start = *checked;
                                                                this.schedule_save(cx);
                                                                cx.notify();
                                                            },
                                                        )),
                                                ),
                                        ),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(18.0))
                        .py(px(12.0))
                        .border_t_1()
                        .border_color(border)
                        .child(
                            div()
                                .text_xs()
                                .text_color(text_muted)
                                .child(text(locale, "settings.autoSaveHint")),
                        )
                        .child(
                            Button::new("btn-close-settings")
                                .outline()
                                .small()
                                .label(text(locale, "settings.close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_open = false;
                                    cx.notify();
                                })),
                        ),
                ),
        )
}
