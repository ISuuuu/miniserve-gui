use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::ui::theme::Palette;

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
        let p = Palette::for_mode(cx.theme().is_dark());
        let active = self.active;

        let (bg, bg_hover, border, text_color) = if active {
            (
                p.primary_soft,
                p.primary_soft_hover,
                p.primary_border,
                p.primary,
            )
        } else {
            (p.pill_bg, p.pill_hover, transparent_black(), p.pill_text)
        };

        // 固定 12px 指示器容器，确保激活/未激活切换时胶囊宽度不抖动
        let indicator = if active {
            div()
                .size(px(12.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(p.primary_soft_hover)
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(6.0)).rounded_full().bg(p.primary_solid))
        } else {
            div()
                .size(px(12.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(7.0)).rounded_full().bg(p.pill_dot))
        };

        div()
            .id(self.id)
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(10.0))
            .py(px(4.5))
            .rounded(px(10.0))
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(text_color)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .whitespace_nowrap()
            .hover(move |s| s.bg(bg_hover))
            .child(indicator)
            .child(self.label)
            .when_some(self.on_toggle, |el, handler| {
                el.on_click(move |ev, window, cx| handler(ev, window, cx))
            })
            .when_some(self.on_hover, |el, handler| {
                el.on_hover(move |hovered, window, cx| handler(hovered, window, cx))
            })
    }
}
