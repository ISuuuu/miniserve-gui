use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

type ToggleCallback = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type HoverCallback = Box<dyn Fn(&bool, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct TogglePill {
    id: ElementId,
    label: SharedString,
    active: bool,
    on_toggle: Option<ToggleCallback>,
    on_hover: Option<HoverCallback>,
}

impl TogglePill {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            active,
            on_toggle: None,
            on_hover: None,
        }
    }

    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }

    pub fn on_hover(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_hover = Some(Box::new(f));
        self
    }
}

impl RenderOnce for TogglePill {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_dark = cx.theme().is_dark();
        let active = self.active;

        let (bg, bg_hover, border, text_color, dot_color): (Hsla, Hsla, Hsla, Hsla, Hsla) =
            if active {
                if is_dark {
                    (
                        hsla(217.0 / 360.0, 0.91, 0.60, 0.12),
                        hsla(217.0 / 360.0, 0.91, 0.60, 0.20),
                        hsla(217.0 / 360.0, 0.91, 0.60, 0.35),
                        rgb(0x60a5fa).into(),
                        rgb(0x3b82f6).into(),
                    )
                } else {
                    (
                        hsla(221.0 / 360.0, 0.83, 0.53, 0.08),
                        hsla(221.0 / 360.0, 0.83, 0.53, 0.14),
                        hsla(221.0 / 360.0, 0.83, 0.53, 0.28),
                        rgb(0x2563eb).into(),
                        rgb(0x2563eb).into(),
                    )
                }
            } else if is_dark {
                (
                    rgb(0x1e293b).into(),
                    rgb(0x334155).into(),
                    hsla(0.0, 0.0, 0.0, 0.0),
                    rgb(0xcbd5e1).into(),
                    rgb(0x475569).into(),
                )
            } else {
                (
                    rgb(0xf1f5f9).into(),
                    rgb(0xe2e8f0).into(),
                    hsla(0.0, 0.0, 0.0, 0.0),
                    rgb(0x334155).into(),
                    rgb(0x94a3b8).into(),
                )
            };

        div()
            .id(self.id)
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(10.0))
            .py(px(4.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(text_color)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .whitespace_nowrap()
            .hover(move |s| s.bg(bg_hover))
            .child(div().size(px(8.0)).rounded_full().bg(dot_color))
            .child(self.label)
            .when_some(self.on_toggle, |el, handler| {
                el.on_click(move |ev, window, cx| handler(ev, window, cx))
            })
            .when_some(self.on_hover, |el, handler| {
                el.on_hover(move |hovered, window, cx| handler(hovered, window, cx))
            })
    }
}
