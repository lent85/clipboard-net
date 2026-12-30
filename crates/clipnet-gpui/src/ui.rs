use crate::{icons, theme::Palette};
use gpui::{
    div, prelude::*, px, AnyElement, App, Div, ElementId, Hsla, SharedString, Stateful, Window,
};

#[derive(Clone, Copy)]
pub enum ButtonTone {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

fn tone_colors(tone: ButtonTone, p: Palette) -> (Hsla, Hsla, Hsla, Hsla) {
    match tone {
        ButtonTone::Primary => (p.accent_bg, p.accent_fg, p.accent_bg, p.accent),
        ButtonTone::Secondary => (p.panel, p.text, p.border_strong, p.hover),
        ButtonTone::Danger => (p.danger_bg, p.danger, p.danger.opacity(0.4), p.danger_bg),
        ButtonTone::Ghost => (
            p.panel.opacity(0.0),
            p.muted,
            p.border.opacity(0.0),
            p.hover,
        ),
    }
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tone: ButtonTone,
    disabled: bool,
    p: Palette,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (bg, fg, border, hover_bg) = tone_colors(tone, p);
    let mut el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px_3()
        .py_1p5()
        .rounded_lg()
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(if disabled { p.subtle } else { fg })
        .whitespace_nowrap()
        .child(label.into());
    if disabled {
        el = el.opacity(0.5);
    } else {
        el = el
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .on_click(move |_, window, cx| on_click(window, cx));
    }
    el
}

pub fn button_with_icon(
    id: impl Into<ElementId>,
    icon_name: &'static str,
    label: impl Into<SharedString>,
    tone: ButtonTone,
    disabled: bool,
    p: Palette,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (bg, fg, border, hover_bg) = tone_colors(tone, p);
    let icon_color = if disabled {
        p.subtle
    } else if matches!(tone, ButtonTone::Primary) {
        p.accent_fg
    } else if matches!(tone, ButtonTone::Danger) {
        p.danger
    } else {
        p.accent
    };
    let mut el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_3()
        .py_1p5()
        .rounded_lg()
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(if disabled { p.subtle } else { fg })
        .whitespace_nowrap()
        .child(icons::icon(icon_name, 14.0, icon_color))
        .child(label.into());
    if disabled {
        el = el.opacity(0.5);
    } else {
        el = el
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .on_click(move |_, window, cx| on_click(window, cx));
    }
    el
}

pub fn icon_button(
    id: impl Into<ElementId>,
    icon_name: &'static str,
    icon_color: Hsla,
    active_bg: Option<Hsla>,
    disabled: bool,
    p: Palette,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let bg = active_bg.unwrap_or_else(|| p.panel.opacity(0.0));
    let mut el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .p_1p5()
        .rounded_lg()
        .bg(bg)
        .child(icons::icon(
            icon_name,
            15.0,
            if disabled { p.subtle } else { icon_color },
        ));
    if disabled {
        el = el.opacity(0.5);
    } else {
        el = el
            .cursor_pointer()
            .hover(move |style| style.bg(p.hover))
            .on_click(move |_, window, cx| on_click(window, cx));
    }
    el
}

pub fn toggle_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    disabled: bool,
    p: Palette,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (bg, fg) = if enabled {
        (p.success, p.accent_fg)
    } else {
        (p.raised, p.muted)
    };
    let mut el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px_3()
        .py_1()
        .rounded_full()
        .bg(bg)
        .text_xs()
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(fg)
        .whitespace_nowrap()
        .child(label.into());
    if disabled {
        el = el.opacity(0.5);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.opacity(0.9))
            .on_click(move |_, window, cx| on_click(window, cx));
    }
    el
}

pub fn pill_badge(label: impl Into<SharedString>, color: Hsla, bg: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .px_2()
        .py_0p5()
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(color.opacity(0.3))
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(color)
        .whitespace_nowrap()
        .child(label.into())
}

pub fn card(p: Palette) -> Div {
    div()
        .bg(p.panel)
        .border_1()
        .border_color(p.border)
        .rounded_2xl()
}

pub fn panel(p: Palette) -> Div {
    div()
        .bg(p.panel)
        .border_1()
        .border_color(p.border)
        .rounded_xl()
}

pub fn section_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    p: Palette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(p.text)
                .child(title.into()),
        )
        .child(div().text_xs().text_color(p.muted).child(subtitle.into()))
}

pub fn checkbox(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
    p: Palette,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut el = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .text_xs()
        .text_color(if disabled { p.subtle } else { p.text })
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size_4()
                .flex_shrink_0()
                .rounded_sm()
                .border_1()
                .border_color(if checked {
                    p.accent_bg
                } else {
                    p.border_strong
                })
                .bg(if checked { p.accent_bg } else { p.input_bg })
                .when(checked, |this| {
                    this.child(icons::icon("check", 12.0, p.accent_fg))
                }),
        )
        .child(label.into());
    if disabled {
        el = el.opacity(0.5);
    } else {
        el = el
            .cursor_pointer()
            .on_click(move |_, window, cx| on_toggle(window, cx));
    }
    el
}

pub fn empty_state(message: impl Into<SharedString>, p: Palette) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .text_xs()
        .text_color(p.muted)
        .child(message.into())
        .into_any_element()
}

pub fn progress_bar(progress: f32, color: Hsla, track: Hsla) -> Div {
    let clamped = progress.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(6.))
        .rounded_full()
        .bg(track)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative(clamped))
                .rounded_full()
                .bg(color),
        )
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
