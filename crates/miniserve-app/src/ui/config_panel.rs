use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;
use crate::ui::toggle_pill::TogglePill;

fn section_title(icon: IconName, title: &'static str, is_dark: bool) -> impl IntoElement {
    let (bg, fg) = if is_dark {
        (hsla(217.0 / 360.0, 0.91, 0.60, 0.12), rgb(0x60a5fa))
    } else {
        (hsla(221.0 / 360.0, 0.83, 0.53, 0.08), rgb(0x2563eb))
    };
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .mt(px(10.0))
        .mb(px(4.0))
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(8.0))
        .bg(bg)
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(fg)
        .child(Icon::new(icon).small().text_color(fg))
        .child(title)
}

fn form_row(label: &'static str, control: impl IntoElement, is_dark: bool) -> impl IntoElement {
    let label_color = if is_dark {
        rgb(0xf8fafc)
    } else {
        rgb(0x0f172a)
    };
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .mb(px(8.0))
        .px(px(2.0))
        .child(
            div()
                .w(px(86.0))
                .flex_shrink_0()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(label_color)
                .flex()
                .justify_end()
                .whitespace_nowrap()
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(control))
}

pub fn render_config_panel(app: &MiniserveApp, cx: &mut Context<MiniserveApp>) -> impl IntoElement {
    let locale: Locale = app.locale;
    let is_dark = app.is_dark;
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
    let popup_bg = if is_dark {
        rgb(0x1e293b)
    } else {
        rgb(0xffffff)
    };
    let item_hover = if is_dark {
        hsla(217.0 / 360.0, 0.91, 0.60, 0.14)
    } else {
        hsla(221.0 / 360.0, 0.83, 0.53, 0.08)
    };
    let active_bg = if is_dark {
        hsla(217.0 / 360.0, 0.91, 0.60, 0.18)
    } else {
        hsla(221.0 / 360.0, 0.83, 0.53, 0.10)
    };
    let active_fg = if is_dark {
        rgb(0x60a5fa)
    } else {
        rgb(0x2563eb)
    };

    let current_path = app.config.path.clone();
    let history = app.config.path_history.clone();
    let show_history = app.path_history_open && !history.is_empty();
    let upload = app.config.upload;
    let mkdir = app.config.mkdir;
    let random_route = app.config.random_route;
    let webdav = app.config.webdav;
    let download = app.config.download;
    let readme = app.config.readme;
    let hidden = app.config.hidden;
    let hint_text = app.hovered_feature.map(|k| text(locale, k)).unwrap_or("");

    let path_display = if current_path.is_empty() {
        text(locale, "config.sharePathPlaceholder").to_string()
    } else {
        current_path.clone()
    };
    let path_text_color = if current_path.is_empty() {
        text_muted
    } else {
        text_main.into()
    };
    let input_bg = if is_dark {
        rgb(0x020617)
    } else {
        rgb(0xffffff)
    };

    div()
        .relative()
        .w(px(336.0))
        .flex_shrink_0()
        .h_full()
        .bg(card_bg)
        .border_r_1()
        .border_color(border)
        .flex()
        .flex_col()
        .child(
            div()
                .id("config-scroll-area")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(14.0))
                .pt(px(8.0))
                .pb(px(40.0))
                .flex()
                .flex_col()
                .child(section_title(
                    IconName::Settings,
                    text(locale, "config.basic"),
                    is_dark,
                ))
                .child(form_row(
                    text(locale, "config.sharePath"),
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("share-path-trigger")
                                .flex_1()
                                .min_w_0()
                                .h(px(28.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(border)
                                .bg(input_bg)
                                .flex()
                                .items_center()
                                .overflow_hidden()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(path_text_color)
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(path_display)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.config.path_history.is_empty() {
                                        this.path_history_open = !this.path_history_open;
                                        this.menu_open = false;
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(
                            Button::new("btn-pick-folder")
                                .primary()
                                .small()
                                .icon(Icon::new(IconName::FolderOpen))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.path_history_open = false;
                                    this.pick_folder(cx);
                                })),
                        )
                        .when(show_history, |el| {
                            let cur = current_path.clone();
                            el.child(deferred(
                                div()
                                    .id("path-history-popover")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .absolute()
                                    .top(px(32.0))
                                    .left_0()
                                    .w(px(220.0))
                                    .max_h(px(220.0))
                                    .overflow_y_scroll()
                                    .p(px(4.0))
                                    .rounded(px(8.0))
                                    .bg(popup_bg)
                                    .border_1()
                                    .border_color(border)
                                    .shadow_md()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .children(history.into_iter().enumerate().map(|(i, item)| {
                                        let is_active = item == cur;
                                        let select_path = item.clone();
                                        let remove_path = item.clone();
                                        div()
                                            .id(("path-history-item", i))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(4.0))
                                            .px(px(8.0))
                                            .py(px(5.0))
                                            .rounded(px(6.0))
                                            .cursor_pointer()
                                            .when(is_active, |r| {
                                                r.bg(active_bg).text_color(active_fg)
                                            })
                                            .when(!is_active, |r| {
                                                r.text_color(text_main)
                                                    .hover(move |s| s.bg(item_hover))
                                            })
                                            .child(
                                                div()
                                                    .id(("path-history-select", i))
                                                    .flex_1()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .text_ellipsis()
                                                    .whitespace_nowrap()
                                                    .text_xs()
                                                    .cursor_pointer()
                                                    .child(item)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.select_history_path(
                                                                &select_path,
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                            )
                                            .child(
                                                Button::new(("path-history-del", i))
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(Icon::new(IconName::X))
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            cx.stop_propagation();
                                                            this.remove_history_path(
                                                                &remove_path,
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                            )
                                    })),
                            ))
                        }),
                    is_dark,
                ))
                .child(form_row(
                    text(locale, "config.port"),
                    Input::new(&app.port_input).small(),
                    is_dark,
                ))
                .child(form_row(
                    text(locale, "config.interface"),
                    Select::new(&app.interface_select).small(),
                    is_dark,
                ))
                .child(section_title(
                    IconName::Lock,
                    text(locale, "config.security"),
                    is_dark,
                ))
                .child(form_row(
                    text(locale, "config.username"),
                    Input::new(&app.username_input).small(),
                    is_dark,
                ))
                .child(form_row(
                    text(locale, "config.password"),
                    Input::new(&app.password_input).small().mask_toggle(),
                    is_dark,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .pl(px(96.0))
                        .my(px(4.0))
                        .child(
                            TogglePill::new("pill-upload", text(locale, "config.upload"), upload)
                                .on_toggle(cx.listener(|this, _, _, cx| {
                                    this.config.upload = !this.config.upload;
                                    if !this.config.upload {
                                        this.config.mkdir = false;
                                    }
                                    this.schedule_save(cx);
                                    cx.notify();
                                })),
                        )
                        .when(upload, |el| {
                            el.child(
                                TogglePill::new("pill-mkdir", text(locale, "config.mkdir"), mkdir)
                                    .on_toggle(cx.listener(|this, _, _, cx| {
                                        this.config.mkdir = !this.config.mkdir;
                                        this.schedule_save(cx);
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .child(section_title(
                    IconName::Image,
                    text(locale, "config.display"),
                    is_dark,
                ))
                .child(form_row(
                    text(locale, "config.colorScheme"),
                    Select::new(&app.color_scheme_select).small(),
                    is_dark,
                ))
                .child(form_row(
                    text(locale, "config.title"),
                    Input::new(&app.title_input).small(),
                    is_dark,
                ))
                .child(section_title(
                    IconName::Zap,
                    text(locale, "config.advanced"),
                    is_dark,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .pl(px(96.0))
                        .my(px(4.0))
                        .child(
                            TogglePill::new(
                                "pill-random-route",
                                text(locale, "config.randomRoute"),
                                random_route,
                            )
                            .on_toggle(cx.listener(|this, _, _, cx| {
                                this.config.random_route = !this.config.random_route;
                                this.schedule_save(cx);
                                cx.notify();
                            }))
                            .on_hover(cx.listener(
                                |this, hovered, _, cx| {
                                    this.set_hovered_feature(*hovered, "features.randomRoute", cx);
                                },
                            )),
                        )
                        .child(
                            TogglePill::new("pill-webdav", text(locale, "config.webdav"), webdav)
                                .on_toggle(cx.listener(|this, _, _, cx| {
                                    this.config.webdav = !this.config.webdav;
                                    this.schedule_save(cx);
                                    cx.notify();
                                }))
                                .on_hover(cx.listener(|this, hovered, _, cx| {
                                    this.set_hovered_feature(*hovered, "features.webdav", cx);
                                })),
                        )
                        .child(
                            TogglePill::new(
                                "pill-download",
                                text(locale, "config.download"),
                                download,
                            )
                            .on_toggle(cx.listener(|this, _, _, cx| {
                                this.config.download = !this.config.download;
                                this.schedule_save(cx);
                                cx.notify();
                            }))
                            .on_hover(cx.listener(
                                |this, hovered, _, cx| {
                                    this.set_hovered_feature(*hovered, "features.download", cx);
                                },
                            )),
                        )
                        .child(
                            TogglePill::new("pill-readme", text(locale, "config.readme"), readme)
                                .on_toggle(cx.listener(|this, _, _, cx| {
                                    this.config.readme = !this.config.readme;
                                    this.schedule_save(cx);
                                    cx.notify();
                                }))
                                .on_hover(cx.listener(|this, hovered, _, cx| {
                                    this.set_hovered_feature(*hovered, "features.readme", cx);
                                })),
                        )
                        .child(
                            TogglePill::new("pill-hidden", text(locale, "config.hidden"), hidden)
                                .on_toggle(cx.listener(|this, _, _, cx| {
                                    this.config.hidden = !this.config.hidden;
                                    this.schedule_save(cx);
                                    cx.notify();
                                }))
                                .on_hover(cx.listener(|this, hovered, _, cx| {
                                    this.set_hovered_feature(*hovered, "features.hidden", cx);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .h(px(30.0))
                .px(px(12.0))
                .border_t_1()
                .border_color(border)
                .bg(if is_dark {
                    hsla(222.0 / 360.0, 0.47, 0.11, 0.90)
                } else {
                    hsla(0.0, 0.0, 1.0, 0.90)
                })
                .flex()
                .items_center()
                .text_xs()
                .text_color(text_muted)
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(hint_text),
        )
}
