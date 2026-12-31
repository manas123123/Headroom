use crate::design::{ShellTokens, c};
use gpui::{Div, ElementId, FontWeight, SharedString, div, prelude::*, px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnVariant {
    Default,
    Accent,
    Danger,
    Ghost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnSize {
    Md,
    Sm,
}

pub fn f_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    t: ShellTokens,
) -> gpui::Stateful<Div> {
    let (bg, border, fg, hover_bg) = match variant {
        BtnVariant::Default => (t.card, t.stroke_strong, t.text, t.card_hover),
        BtnVariant::Accent => (t.accent, t.accent, t.accent_text, t.accent),
        BtnVariant::Danger => (t.danger_bg, t.danger_bg, 0xffff_ffff, t.danger_bg),
        BtnVariant::Ghost => (0x0000_0000, 0x0000_0000, t.text_2, t.layer),
    };
    let (px_pad, py_pad, font_sz, min_h) = match size {
        BtnSize::Md => (12., 5., 12.5, 30.),
        BtnSize::Sm => (10., 0., 11.5, 26.),
    };
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(min_h))
        .px(px(px_pad))
        .py(px(py_pad))
        .rounded(px(7.))
        .bg(c(bg))
        .border_1()
        .border_color(c(border))
        .text_color(c(fg))
        .text_size(px(font_sz))
        .font_weight(match variant {
            BtnVariant::Accent | BtnVariant::Danger => FontWeight::SEMIBOLD,
            _ => FontWeight::MEDIUM,
        })
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| match variant {
            BtnVariant::Default => s
                .bg(c(hover_bg))
                .border_color(c(t.stroke_strong))
                .text_color(c(fg)),
            BtnVariant::Accent | BtnVariant::Danger => s.opacity(0.92),
            BtnVariant::Ghost => s.bg(c(hover_bg)).text_color(c(t.text)),
        })
        .active(move |s| match variant {
            BtnVariant::Accent | BtnVariant::Danger => s.opacity(0.84),
            _ => s.bg(c(t.card_solid)),
        })
        .child(label.into())
}
