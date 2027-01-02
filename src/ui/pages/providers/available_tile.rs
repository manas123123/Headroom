use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::ProviderId,
    providers::registry,
    state::Action,
    surfaces::readout::provider_mark_for_bg,
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub(super) fn render_available_tile(
    id: ProviderId,
    any_dragging: bool,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let meta = registry::get(id).meta;
    let cb = on_action.clone();
    div()
        .id(gpui::ElementId::Name(format!("pavail-{}", id.0).into()))
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(crate::design::card_shadows(t))
        .cursor_pointer()
        .when(!any_dragging, |d| {
            d.hover(move |s| {
                s.border_color(rgb_a(meta.brand_hex, 0.55))
                    .bg(c(t.card_hover))
            })
        })
        .on_click(move |_, w, cx| cb(Action::ToggleProvider(id), w, cx))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .min_w_0()
                .child(provider_logo_tile(id, 34., t))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .truncate()
                                .child(meta.name),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(c(t.text_3))
                                .child(meta.category.label()),
                        ),
                ),
        )
        .child(
            div()
                .px(px(10.))
                .py(px(4.))
                .rounded_full()
                .bg(rgb_a(t.text >> 8, 0.08))
                .border_1()
                .border_color(c(t.stroke_strong))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(t.text))
                .whitespace_nowrap()
                .child("+ Add"),
        )
        .into_any_element()
}

pub(super) fn provider_logo_tile(id: ProviderId, size_px: f32, t: ShellTokens) -> gpui::Div {
    let (bg, light_icon) = match id.0 {
        0 | 1 => (0xffff_ffff, true),
        5 => (0x0000_00ff, false),
        7 => (0x0b12_15ff, false),
        _ => (0x1818_1bff, false),
    };
    div()
        .size(px(size_px))
        .flex_none()
        .rounded(px((size_px * 0.26).round()))
        .bg(c(bg))
        .border_1()
        .border_color(if light_icon {
            rgb_a(0xffffff, 0.22)
        } else {
            c(t.stroke_strong)
        })
        .flex()
        .items_center()
        .justify_center()
        .child(provider_mark_for_bg(id, (size_px * 0.56).round(), light_icon))
}
