use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

/// 统一视觉调色板（浅色 / 暗色语义色Token）
#[derive(Clone, Copy)]
pub struct Palette {
    pub app_bg: Hsla,
    pub surface: Hsla,
    pub surface_subtle: Hsla,
    pub sidebar_bg: Hsla,
    pub input_bg: Hsla,
    pub popup_bg: Hsla,
    pub terminal_bg: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text_main: Hsla,
    pub text_muted: Hsla,
    pub text_hint: Hsla,
    pub primary: Hsla,
    pub primary_solid: Hsla,
    pub primary_soft: Hsla,
    pub primary_soft_hover: Hsla,
    pub primary_border: Hsla,
    pub success: Hsla,
    pub success_dot: Hsla,
    pub success_soft: Hsla,
    pub success_border: Hsla,
    pub warning: Hsla,
    pub warning_dot: Hsla,
    pub warning_soft: Hsla,
    pub warning_border: Hsla,
    pub danger: Hsla,
    pub danger_dot: Hsla,
    pub danger_soft: Hsla,
    pub danger_border: Hsla,
    pub qr_bg: Hsla,
    pub backdrop: Hsla,
    pub pill_bg: Hsla,
    pub pill_hover: Hsla,
    pub pill_text: Hsla,
    pub pill_dot: Hsla,
    pub folder_btn_bg: Hsla,
    pub folder_btn_hover: Hsla,
    pub folder_btn_border: Hsla,
    pub folder_btn_fg: Hsla,
}

impl Palette {
    pub fn for_mode(is_dark: bool) -> Self {
        if is_dark {
            Self {
                app_bg: rgb(0x080c14).into(),
                surface: rgb(0x0f172a).into(),
                surface_subtle: rgb(0x162033).into(),
                sidebar_bg: rgb(0x0b1222).into(),
                input_bg: rgb(0x09101f).into(),
                popup_bg: rgb(0x131c31).into(),
                terminal_bg: rgb(0x0b1220).into(),
                border: rgb(0x1e293b).into(),
                border_strong: rgb(0x334155).into(),
                text_main: rgb(0xf8fafc).into(),
                text_muted: rgb(0x94a3b8).into(),
                text_hint: rgb(0x64748b).into(),
                primary: rgb(0x60a5fa).into(),
                primary_solid: rgb(0x3b82f6).into(),
                primary_soft: hsla(217.0 / 360.0, 0.91, 0.60, 0.14),
                primary_soft_hover: hsla(217.0 / 360.0, 0.91, 0.60, 0.22),
                primary_border: hsla(213.0 / 360.0, 0.94, 0.68, 0.34),
                success: rgb(0x34d399).into(),
                success_dot: rgb(0x10b981).into(),
                success_soft: hsla(160.0 / 360.0, 0.84, 0.39, 0.15),
                success_border: hsla(160.0 / 360.0, 0.84, 0.39, 0.30),
                warning: rgb(0xfbbf24).into(),
                warning_dot: rgb(0xf59e0b).into(),
                warning_soft: hsla(38.0 / 360.0, 0.92, 0.50, 0.15),
                warning_border: hsla(38.0 / 360.0, 0.92, 0.50, 0.30),
                danger: rgb(0xfb7185).into(),
                danger_dot: rgb(0xf43f5e).into(),
                danger_soft: hsla(350.0 / 360.0, 0.89, 0.60, 0.16),
                danger_border: hsla(350.0 / 360.0, 0.89, 0.60, 0.32),
                qr_bg: rgb(0x162033).into(),
                backdrop: hsla(222.0 / 360.0, 0.47, 0.06, 0.54),
                pill_bg: rgb(0x1e293b).into(),
                pill_hover: rgb(0x334155).into(),
                pill_text: rgb(0xcbd5e1).into(),
                pill_dot: rgb(0x64748b).into(),
                // 暗色模式下使用柔和青蓝防刺眼（借鉴旧版 .path-row .n-button）
                folder_btn_bg: hsla(199.0 / 360.0, 0.89, 0.56, 0.15),
                folder_btn_hover: hsla(199.0 / 360.0, 0.89, 0.56, 0.24),
                folder_btn_border: hsla(199.0 / 360.0, 0.89, 0.56, 0.32),
                folder_btn_fg: rgb(0x38bdf8).into(),
            }
        } else {
            Self {
                app_bg: rgb(0xfafafa).into(),
                surface: rgb(0xffffff).into(),
                surface_subtle: rgb(0xf8fafc).into(),
                sidebar_bg: rgb(0xf8fafc).into(),
                input_bg: rgb(0xffffff).into(),
                popup_bg: rgb(0xffffff).into(),
                terminal_bg: rgb(0x0f172a).into(),
                border: rgb(0xe2e8f0).into(),
                border_strong: rgb(0xcbd5e1).into(),
                text_main: rgb(0x0f172a).into(),
                text_muted: rgb(0x64748b).into(),
                text_hint: rgb(0x94a3b8).into(),
                primary: rgb(0x2563eb).into(),
                primary_solid: rgb(0x2563eb).into(),
                primary_soft: hsla(221.0 / 360.0, 0.83, 0.53, 0.08),
                primary_soft_hover: hsla(221.0 / 360.0, 0.83, 0.53, 0.13),
                primary_border: hsla(221.0 / 360.0, 0.83, 0.53, 0.26),
                success: rgb(0x059669).into(),
                success_dot: rgb(0x10b981).into(),
                success_soft: hsla(160.0 / 360.0, 0.84, 0.39, 0.10),
                success_border: hsla(160.0 / 360.0, 0.84, 0.39, 0.24),
                warning: rgb(0xd97706).into(),
                warning_dot: rgb(0xf59e0b).into(),
                warning_soft: hsla(38.0 / 360.0, 0.92, 0.50, 0.11),
                warning_border: hsla(38.0 / 360.0, 0.92, 0.50, 0.26),
                danger: rgb(0xe11d48).into(),
                danger_dot: rgb(0xf43f5e).into(),
                danger_soft: hsla(350.0 / 360.0, 0.89, 0.60, 0.10),
                danger_border: hsla(350.0 / 360.0, 0.89, 0.60, 0.25),
                qr_bg: rgb(0xf8fafc).into(),
                backdrop: hsla(222.0 / 360.0, 0.47, 0.06, 0.54),
                pill_bg: rgb(0xf1f5f9).into(),
                pill_hover: rgb(0xe2e8f0).into(),
                pill_text: rgb(0x334155).into(),
                pill_dot: rgb(0x94a3b8).into(),
                folder_btn_bg: rgb(0x2563eb).into(),
                folder_btn_hover: rgb(0x1d4ed8).into(),
                folder_btn_border: rgb(0x2563eb).into(),
                folder_btn_fg: rgb(0xffffff).into(),
            }
        }
    }
}

/// 应用全局组件主题与设计 Token（必须在 Theme::change 之后再覆写 colors 与 radius）。
pub fn apply_app_theme(is_dark: bool, window: Option<&mut Window>, cx: &mut App) {
    Theme::change(
        if is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        window,
        cx,
    );

    let has_fira_code = cx
        .text_system()
        .all_font_names()
        .iter()
        .any(|name| name == "Fira Code");

    Theme::update(cx, |theme| {
        theme.radius = px(8.0);
        theme.radius_lg = px(12.0);
        theme.notification.placement = Anchor::TopCenter;
        theme.notification.margins.top = px(58.0);

        if has_fira_code {
            theme.mono_font_family = "Fira Code".into();
        }

        let c = &mut theme.colors;
        if is_dark {
            c.primary = rgb(0x3b82f6).into();
            c.primary_hover = rgb(0x60a5fa).into();
            c.primary_active = rgb(0x2563eb).into();
            c.primary_foreground = rgb(0xffffff).into();

            c.success = rgb(0x10b981).into();
            c.success_hover = rgb(0x34d399).into();
            c.success_active = rgb(0x059669).into();
            c.success_foreground = rgb(0xffffff).into();

            c.danger = rgb(0xf43f5e).into();
            c.danger_hover = rgb(0xfb7185).into();
            c.danger_active = rgb(0xe11d48).into();
            c.danger_foreground = rgb(0xffffff).into();

            c.warning = rgb(0xf59e0b).into();

            c.border = rgb(0x1e293b).into();
            c.input = rgb(0x334155).into();
            c.ring = rgb(0x3b82f6).into();

            c.secondary = rgb(0x1e293b).into();
            c.secondary_hover = rgb(0x334155).into();
            c.secondary_active = rgb(0x475569).into();
            c.secondary_foreground = rgb(0xe2e8f0).into();

            c.background = rgb(0x080c14).into();
            c.foreground = rgb(0xf8fafc).into();
            c.muted = rgb(0x1e293b).into();
            c.muted_foreground = rgb(0x94a3b8).into();

            c.popover = rgb(0x0f172a).into();
            c.popover_foreground = rgb(0xf8fafc).into();

            c.list = rgb(0x0f172a).into();
            c.list_hover = hsla(217.0 / 360.0, 0.91, 0.60, 0.14);
            c.list_active = hsla(217.0 / 360.0, 0.91, 0.60, 0.20);
            c.list_active_border = hsla(213.0 / 360.0, 0.94, 0.68, 0.35);

            c.progress_bar = rgb(0x3b82f6).into();
            c.switch = rgb(0x334155).into();
            c.title_bar = rgb(0x0b1222).into();
            c.title_bar_border = rgb(0x1e293b).into();
            c.window_border = rgb(0x334155).into();
        } else {
            c.primary = rgb(0x2563eb).into();
            c.primary_hover = rgb(0x3b82f6).into();
            c.primary_active = rgb(0x1d4ed8).into();
            c.primary_foreground = rgb(0xffffff).into();

            c.success = rgb(0x10b981).into();
            c.success_hover = rgb(0x34d399).into();
            c.success_active = rgb(0x059669).into();
            c.success_foreground = rgb(0xffffff).into();

            c.danger = rgb(0xf43f5e).into();
            c.danger_hover = rgb(0xfb7185).into();
            c.danger_active = rgb(0xe11d48).into();
            c.danger_foreground = rgb(0xffffff).into();

            c.warning = rgb(0xf59e0b).into();

            c.border = rgb(0xe2e8f0).into();
            c.input = rgb(0xcbd5e1).into();
            c.ring = rgb(0x2563eb).into();

            c.secondary = rgb(0xf1f5f9).into();
            c.secondary_hover = rgb(0xe2e8f0).into();
            c.secondary_active = rgb(0xcbd5e1).into();
            c.secondary_foreground = rgb(0x334155).into();

            c.background = rgb(0xfafafa).into();
            c.foreground = rgb(0x0f172a).into();
            c.muted = rgb(0xf1f5f9).into();
            c.muted_foreground = rgb(0x64748b).into();

            c.popover = rgb(0xffffff).into();
            c.popover_foreground = rgb(0x0f172a).into();

            c.list = rgb(0xffffff).into();
            c.list_hover = hsla(221.0 / 360.0, 0.83, 0.53, 0.08);
            c.list_active = hsla(221.0 / 360.0, 0.83, 0.53, 0.12);
            c.list_active_border = hsla(221.0 / 360.0, 0.83, 0.53, 0.30);

            c.progress_bar = rgb(0x2563eb).into();
            c.switch = rgb(0xcbd5e1).into();
            c.title_bar = rgb(0xf8fafc).into();
            c.title_bar_border = rgb(0xe2e8f0).into();
            c.window_border = rgb(0xcbd5e1).into();
        }
    });
}

/// 带圆点指示器的状态徽章（高 26px、12px 字号、柔和边框与浅底）。
pub fn status_badge(
    label: impl Into<SharedString>,
    dot_color: Hsla,
    bg: Hsla,
    border: Hsla,
    fg: Hsla,
) -> Div {
    div()
        .h(px(26.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_nowrap()
        .child(
            div()
                .size(px(6.0))
                .rounded_full()
                .flex_shrink_0()
                .bg(dot_color),
        )
        .child(label.into())
}

/// 胶囊标签（版本号、PID、新版本提示等）。
pub fn pill_badge(label: impl Into<SharedString>, bg: Hsla, border: Hsla, fg: Hsla) -> Div {
    div()
        .px(px(9.0))
        .py(px(2.5))
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_nowrap()
        .child(label.into())
}
