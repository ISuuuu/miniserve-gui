use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::select::Select;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::i18n::{text, Locale};

use crate::app::MiniserveApp;
use crate::ui::theme::{pill_badge, Palette};

fn section_header(icon: IconName, title: &'static str, p: &Palette) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .size(px(22.0))
                .rounded(px(6.0))
                .bg(p.primary_soft)
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(icon).xsmall().text_color(p.primary)),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.primary)
                .child(title),
        )
}

pub fn render_settings_modal(
    app: &MiniserveApp,
    cx: &mut Context<MiniserveApp>,
) -> impl IntoElement {
    let locale: Locale = app.locale;
    let p = Palette::for_mode(app.is_dark);

    let autostart_enabled = app.autostart_enabled;
    let autostart_busy = app.autostart_busy;
    let silent_start = app.config.silent_start;

    let version = env!("CARGO_PKG_VERSION");
    let has_update = app.has_update;
    let available_ver = app.available_update.as_ref().map(|u| u.version.clone());
    let busy = app.checking_update || app.update_downloading;
    let update_downloading = app.update_downloading;
    let update_progress = app.update_progress;
    let icon_image = app.app_icon.clone();

    let primary = p.primary;
    let primary_soft = p.primary_soft;

    div()
        .id("settings-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop)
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
                .w(px(700.0))
                .rounded(px(14.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .shadow_lg()
                .overflow_hidden()
                .on_click(|_, _, cx| cx.stop_propagation())
                // 顶部标题栏
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(20.0))
                        .py(px(14.0))
                        .border_b_1()
                        .border_color(p.border)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .size(px(30.0))
                                        .rounded(px(8.0))
                                        .bg(p.primary_soft)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            Icon::new(IconName::Settings)
                                                .small()
                                                .text_color(p.primary),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.0))
                                        .child(
                                            div()
                                                .text_size(px(15.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_main)
                                                .child(text(locale, "settings.modalTitle")),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(p.text_muted)
                                                .child(text(locale, "settings.modalSubtitle")),
                                        ),
                                ),
                        )
                        .child(
                            Button::new("btn-close-settings-x")
                                .ghost()
                                .xsmall()
                                .size(px(26.0))
                                .rounded(px(9999.0))
                                .icon(Icon::new(IconName::X))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_open = false;
                                    cx.notify();
                                })),
                        ),
                )
                // 中部双栏主体
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        // 左侧栏：关于与更新
                        .child(
                            div()
                                .w(px(244.0))
                                .flex_shrink_0()
                                .bg(p.sidebar_bg)
                                .border_r_1()
                                .border_color(p.border)
                                .p(px(22.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .child(
                                    div()
                                        .size(px(64.0))
                                        .rounded(px(16.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.primary_border)
                                        .shadow_sm()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when_some(icon_image, |el, icon| {
                                            el.child(img(icon).size(px(48.0)).rounded(px(11.0)))
                                        }),
                                )
                                .child(
                                    div()
                                        .id("about-project-link")
                                        .mt(px(14.0))
                                        .text_size(px(20.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text_main)
                                        .cursor_pointer()
                                        .hover(move |s| s.text_color(primary))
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
                                        .mt(px(8.0))
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(6.0))
                                        .child(pill_badge(
                                            format!("v{version}"),
                                            p.primary_soft,
                                            p.primary_border,
                                            p.primary,
                                        ))
                                        .when_some(
                                            if has_update { available_ver } else { None },
                                            |row, ver| {
                                                let label = match locale {
                                                    Locale::ZhCn => format!("发现新版本 v{ver}"),
                                                    Locale::En => format!("New v{ver}"),
                                                };
                                                row.child(pill_badge(
                                                    label,
                                                    p.danger_soft,
                                                    p.danger_border,
                                                    p.danger,
                                                ))
                                            },
                                        ),
                                )
                                .child(
                                    div()
                                        .mt(px(10.0))
                                        .text_size(px(12.0))
                                        .line_height(px(19.0))
                                        .text_color(p.text_muted)
                                        .text_center()
                                        .child(text(locale, "app.description")),
                                )
                                // 更新操作区
                                .child(
                                    div()
                                        .w_full()
                                        .mt(px(14.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .when(update_downloading, |el| {
                                            let label = match locale {
                                                Locale::ZhCn => {
                                                    format!("正在下载更新 {:.1}%", update_progress)
                                                }
                                                Locale::En => {
                                                    format!(
                                                        "Downloading update {:.1}%",
                                                        update_progress
                                                    )
                                                }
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
                                                            .text_size(px(12.0))
                                                            .text_color(p.text_muted)
                                                            .text_center()
                                                            .child(label),
                                                    ),
                                            )
                                        })
                                        .child(if has_update {
                                            Button::new("btn-update-now")
                                                .w_full()
                                                .primary()
                                                .small()
                                                .h(px(30.0))
                                                .rounded(px(8.0))
                                                .text_size(px(13.0))
                                                .loading(busy)
                                                .disabled(busy)
                                                .icon(Icon::new(IconName::Download))
                                                .label(text(locale, "about.updateNow"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.check_or_install_update_action(window, cx);
                                                }))
                                        } else {
                                            Button::new("btn-check-update")
                                                .w_full()
                                                .primary()
                                                .outline()
                                                .small()
                                                .h(px(30.0))
                                                .rounded(px(8.0))
                                                .text_size(px(13.0))
                                                .loading(busy)
                                                .disabled(busy)
                                                .icon(Icon::new(IconName::RefreshCw))
                                                .label(text(locale, "about.checkUpdate"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.check_or_install_update_action(window, cx);
                                                }))
                                        }),
                                )
                                // 底部快捷链接区
                                .child(
                                    div()
                                        .mt_auto()
                                        .pt(px(16.0))
                                        .w_full()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(div().h(px(1.0)).w_full().bg(p.border).mb(px(6.0)))
                                        .child(
                                            div()
                                                .id("about-github-link")
                                                .w_full()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .rounded(px(8.0))
                                                .cursor_pointer()
                                                .text_size(px(12.0))
                                                .text_color(p.text_main)
                                                .hover(move |s| s.bg(primary_soft))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .child(
                                                            Icon::new(IconName::Github)
                                                                .xsmall()
                                                                .text_color(p.text_muted),
                                                        )
                                                        .child(text(locale, "about.githubRepo")),
                                                )
                                                .child(
                                                    Icon::new(IconName::ExternalLink)
                                                        .xsmall()
                                                        .text_color(p.text_muted),
                                                )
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
                                                .id("about-upstream-link")
                                                .w_full()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .rounded(px(8.0))
                                                .cursor_pointer()
                                                .text_size(px(12.0))
                                                .text_color(p.text_main)
                                                .hover(move |s| s.bg(primary_soft))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .child(
                                                            Icon::new(IconName::Info)
                                                                .xsmall()
                                                                .text_color(p.text_muted),
                                                        )
                                                        .child("svenstaro/miniserve"),
                                                )
                                                .child(
                                                    Icon::new(IconName::ExternalLink)
                                                        .xsmall()
                                                        .text_color(p.text_muted),
                                                )
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.open_external_url(
                                                        "https://github.com/svenstaro/miniserve",
                                                        window,
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(
                                            div()
                                                .mt(px(6.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .gap(px(4.0))
                                                .text_size(px(12.0))
                                                .text_color(p.text_muted)
                                                .child(text(locale, "app.basedOnPrefix"))
                                                .child(
                                                    div()
                                                        .text_color(p.primary)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .child("miniserve"),
                                                ),
                                        ),
                                ),
                        )
                        // 右侧栏：偏好设置
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p(px(20.0))
                                .flex()
                                .flex_col()
                                .gap(px(16.0))
                                // 常规与网络分组
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(section_header(
                                            IconName::Globe,
                                            text(locale, "settings.groupGeneral"),
                                            &p,
                                        ))
                                        .child(
                                            div()
                                                .rounded(px(10.0))
                                                .bg(p.surface_subtle)
                                                .border_1()
                                                .border_color(p.border)
                                                .px(px(16.0))
                                                .py(px(4.0))
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .py(px(10.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(12.0))
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(p.text_main)
                                                                .child(text(
                                                                    locale,
                                                                    "settings.language",
                                                                )),
                                                        )
                                                        .child(
                                                            div().w(px(168.0)).child(
                                                                Select::new(&app.language_select)
                                                                    .small()
                                                                    .h(px(28.0))
                                                                    .text_size(px(13.0)),
                                                            ),
                                                        ),
                                                )
                                                .child(div().h(px(1.0)).w_full().bg(p.border))
                                                .child(
                                                    div()
                                                        .py(px(10.0))
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(6.0))
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(p.text_main)
                                                                .child(text(
                                                                    locale,
                                                                    "config.proxy",
                                                                )),
                                                        )
                                                        .child(
                                                            Input::new(&app.proxy_input)
                                                                .small()
                                                                .h(px(28.0))
                                                                .text_size(px(13.0))
                                                                .cleanable(true),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(11.5))
                                                                .line_height(px(17.0))
                                                                .text_color(p.text_muted)
                                                                .child(text(
                                                                    locale,
                                                                    "config.proxyTooltip",
                                                                )),
                                                        ),
                                                ),
                                        ),
                                )
                                // 启动行为分组
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(section_header(
                                            IconName::Power,
                                            text(locale, "settings.groupStartup"),
                                            &p,
                                        ))
                                        .child(
                                            div()
                                                .rounded(px(10.0))
                                                .bg(p.surface_subtle)
                                                .border_1()
                                                .border_color(p.border)
                                                .px(px(16.0))
                                                .py(px(4.0))
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .py(px(10.0))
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
                                                                        .text_size(px(13.0))
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(p.text_main)
                                                                        .child(text(
                                                                            locale,
                                                                            "settings.autostart",
                                                                        )),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_size(px(11.5))
                                                                        .line_height(px(17.0))
                                                                        .text_color(p.text_muted)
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
                                                .child(div().h(px(1.0)).w_full().bg(p.border))
                                                .child(
                                                    div()
                                                        .py(px(10.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(12.0))
                                                        .when(!autostart_enabled, |el| {
                                                            el.opacity(0.55)
                                                        })
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(10.0))
                                                                .child(
                                                                    div()
                                                                        .w(px(2.0))
                                                                        .h(px(28.0))
                                                                        .flex_shrink_0()
                                                                        .rounded_full()
                                                                        .bg(p.border_strong),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_col()
                                                                        .gap(px(2.0))
                                                                        .child(
                                                                            div()
                                                                                .text_size(px(13.0))
                                                                                .font_weight(
                                                                                    FontWeight::MEDIUM,
                                                                                )
                                                                                .text_color(
                                                                                    p.text_main,
                                                                                )
                                                                                .child(text(
                                                                                    locale,
                                                                                    "settings.silentStart",
                                                                                )),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .text_size(px(11.5))
                                                                                .line_height(px(17.0))
                                                                                .text_color(
                                                                                    p.text_muted,
                                                                                )
                                                                                .child(text(
                                                                                    locale,
                                                                                    "settings.silentStartHint",
                                                                                )),
                                                                        ),
                                                                ),
                                                        )
                                                        .child(
                                                            Switch::new("switch-silent-start")
                                                                .checked(silent_start)
                                                                .disabled(!autostart_enabled)
                                                                .on_change(cx.listener(
                                                                    |this, checked, _, cx| {
                                                                        this.config.silent_start =
                                                                            *checked;
                                                                        this.schedule_save(cx);
                                                                        cx.notify();
                                                                    },
                                                                )),
                                                        ),
                                                ),
                                        ),
                                ),
                        ),
                )
                // 底部页脚栏
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(20.0))
                        .py(px(12.0))
                        .bg(p.sidebar_bg)
                        .border_t_1()
                        .border_color(p.border)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().size(px(6.0)).rounded_full().bg(p.success_dot))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(p.text_muted)
                                        .child(text(locale, "settings.autoSaveHint")),
                                ),
                        )
                        .child(
                            Button::new("btn-close-settings")
                                .outline()
                                .small()
                                .h(px(28.0))
                                .px(px(14.0))
                                .rounded(px(8.0))
                                .text_size(px(13.0))
                                .label(text(locale, "settings.close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_open = false;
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
    let p = Palette::for_mode(app.is_dark);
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
        .bg(p.backdrop)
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
                .rounded(px(14.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .shadow_lg()
                .p(px(20.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_main)
                        .child(text(locale, "about.checkUpdate")),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(p.text_muted)
                        .child(content),
                )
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
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(8.0))
                                .text_size(px(13.0))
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
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(8.0))
                                .text_size(px(13.0))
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
