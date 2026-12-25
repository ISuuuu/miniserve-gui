use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;
use crate::ui::theme::Palette;
use crate::ui::toggle_pill::TogglePill;

fn section_title(icon: IconName, title: &'static str, is_first: bool, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .mt(if is_first { px(0.0) } else { px(12.0) })
        .mb(px(8.0))
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(8.0))
        .bg(p.primary_soft)
        .text_size(px(11.0))
        .font_weight(FontWeight::BOLD)
        .text_color(p.primary)
        .child(Icon::new(icon).size(px(13.0)).text_color(p.primary))
        .child(title)
}

fn form_row(label: &'static str, control: impl IntoElement, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .mb(px(8.0))
        .child(
            div()
                .w(px(90.0))
                .flex_shrink_0()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_main)
                .flex()
                .justify_end()
                .whitespace_nowrap()
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(control))
}

pub fn render_config_panel(
    app: &MiniserveApp,
    bottom_left_radius: Pixels,
    cx: &mut Context<MiniserveApp>,
) -> impl IntoElement {
    let locale: Locale = app.locale;
    let p = Palette::for_mode(app.is_dark);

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
        p.text_hint
    } else {
        p.text_main
    };
    let primary_border = p.primary_border;
    let folder_btn_hover = p.folder_btn_hover;
    let primary_soft = p.primary_soft;
    let primary = p.primary;
    let text_main = p.text_main;

    div()
        .relative()
        .w(px(336.0))
        .flex_shrink_0()
        .h_full()
        .bg(p.surface)
        .rounded_bl(bottom_left_radius)
        .border_r_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .child(
            div()
                .id("config-scroll-area")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(14.0))
                .pt(px(12.0))
                .pb(px(18.0))
                .flex()
                .flex_col()
                .child(section_title(
                    IconName::Settings,
                    text(locale, "config.basic"),
                    true,
                    &p,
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
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(p.border_strong)
                                .bg(p.input_bg)
                                .hover(move |s| s.border_color(primary_border))
                                .flex()
                                .items_center()
                                .overflow_hidden()
                                .cursor_pointer()
                                .text_size(px(13.0))
                                .text_color(path_text_color)
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(path_display)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.config.path_history.is_empty() {
                                        this.pick_folder(cx);
                                    } else {
                                        this.path_history_open = !this.path_history_open;
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(
                            div()
                                .id("btn-pick-folder")
                                .flex_shrink_0()
                                .h(px(28.0))
                                .w(px(32.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(p.folder_btn_border)
                                .bg(p.folder_btn_bg)
                                .hover(move |s| s.bg(folder_btn_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .child(
                                    Icon::new(IconName::FolderOpen)
                                        .size(px(14.0))
                                        .text_color(p.folder_btn_fg),
                                )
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
                                    .top(px(34.0))
                                    .left_0()
                                    .w(px(268.0))
                                    .max_h(px(240.0))
                                    .overflow_y_scroll()
                                    .p(px(5.0))
                                    .rounded(px(10.0))
                                    .bg(p.popup_bg)
                                    .border_1()
                                    .border_color(p.border)
                                    .shadow_lg()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .children(history.into_iter().enumerate().map(|(i, item)| {
                                        let is_active =
                                            miniserve_core::utils::paths_equivalent(&item, &cur);
                                        let select_path = item.clone();
                                        let remove_path = item.clone();
                                        div()
                                            .id(("path-history-item", i))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.0))
                                            .px(px(8.0))
                                            .py(px(6.0))
                                            .rounded(px(6.0))
                                            .cursor_pointer()
                                            .when(is_active, |r| {
                                                r.bg(primary_soft)
                                                    .text_color(primary)
                                                    .font_weight(FontWeight::MEDIUM)
                                            })
                                            .when(!is_active, |r| {
                                                r.text_color(text_main)
                                                    .hover(move |s| s.bg(primary_soft))
                                            })
                                            .child(
                                                div()
                                                    .id(("path-history-select", i))
                                                    .flex_1()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .text_ellipsis()
                                                    .whitespace_nowrap()
                                                    .text_size(px(12.0))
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
                    &p,
                ))
                .child(form_row(
                    text(locale, "config.port"),
                    Input::new(&app.port_input)
                        .small()
                        .h(px(28.0))
                        .text_size(px(13.0)),
                    &p,
                ))
                .child(form_row(
                    text(locale, "config.interface"),
                    Select::new(&app.interface_select)
                        .small()
                        .h(px(28.0))
                        .text_size(px(13.0)),
                    &p,
                ))
                .child(section_title(
                    IconName::Lock,
                    text(locale, "config.security"),
                    false,
                    &p,
                ))
                .child(form_row(
                    text(locale, "config.username"),
                    Input::new(&app.username_input)
                        .small()
                        .h(px(28.0))
                        .text_size(px(13.0)),
                    &p,
                ))
                .child(form_row(
                    text(locale, "config.password"),
                    Input::new(&app.password_input)
                        .small()
                        .h(px(28.0))
                        .text_size(px(13.0))
                        .mask_toggle(),
                    &p,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .pl(px(98.0))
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
                    false,
                    &p,
                ))
                .child(form_row(
                    text(locale, "config.colorScheme"),
                    Select::new(&app.color_scheme_select)
                        .small()
                        .h(px(28.0))
                        .text_size(px(13.0)),
                    &p,
                ))
                .child(form_row(
                    text(locale, "config.title"),
                    Input::new(&app.title_input)
                        .small()
                        .h(px(28.0))
                        .text_size(px(13.0)),
                    &p,
                ))
                .child(section_title(
                    IconName::Zap,
                    text(locale, "config.advanced"),
                    false,
                    &p,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .pl(px(98.0))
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
                .h(px(28.0))
                .px(px(14.0))
                .border_t_1()
                .border_color(p.border)
                .bg(p.surface_subtle)
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.0))
                .text_color(p.text_muted)
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .when(!hint_text.is_empty(), |el| {
                    el.child(
                        div()
                            .size(px(5.0))
                            .rounded_full()
                            .flex_shrink_0()
                            .bg(p.primary),
                    )
                })
                .child(hint_text),
        )
}
