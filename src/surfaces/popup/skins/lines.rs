use crate::{
    providers::LINE_OFFSETS,
    ui::components::{rgba_from_rgb, sparkline_svg_el},
};
use gpui::{AnyElement, div, prelude::*, px};

pub(super) fn render(rem: u8, bar_rgb: u32, scale: f32, card_inner_w: f32) -> AnyElement {
    let stroke_col = rgba_from_rgb(bar_rgb, 1.0);
    let pts: Vec<(f32, f32)> = LINE_OFFSETS
        .iter()
        .enumerate()
        .map(|(i, &o)| {
            let y_pct = (rem.saturating_add(o)).min(100) as f32 / 100.0;
            (
                i as f32 / (LINE_OFFSETS.len() - 1) as f32,
                0.92 - y_pct * 0.82,
            )
        })
        .collect();
    div()
        .w_full()
        .h(px(26.0 * scale))
        .overflow_hidden()
        .child(sparkline_svg_el(
            &pts,
            stroke_col,
            1.8 * scale,
            card_inner_w,
            26.0 * scale,
            2.0,
        ))
        .into_any_element()
}
