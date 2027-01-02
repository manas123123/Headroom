mod bars;
mod columns;
mod dots;
mod grid;
mod hatched;
mod lines;
mod numerals;

use crate::{
    design::{
        rgb_a,
        skin_registry::{SkinVisualizer, builtin_skin_registry, skin_id_key},
    },
    domain::{PopupTheme, QuotaWindow, SkinId},
};
use gpui::{AnyElement, div, prelude::*, px};

pub fn render_skin_vis(
    skin: SkinId,
    q: QuotaWindow,
    theme: PopupTheme,
    show_used: bool,
    alert_threshold: u8,
    scale: f32,
    card_inner_w: f32,
) -> AnyElement {
    let Some(rem) = q.remaining else {
        return div()
            .w_full()
            .h(px(5.0 * scale))
            .rounded_full()
            .bg(rgb_a(theme.text, 0.14))
            .into_any_element();
    };
    let val = if show_used {
        100u8.saturating_sub(rem)
    } else {
        rem
    };
    let bar_rgb = if rem <= alert_threshold {
        theme.alert
    } else {
        theme.accent
    };
    let visualizer = builtin_skin_registry()
        .get(skin_id_key(skin))
        .map_or(SkinVisualizer::Bars, |s| s.visualizer);

    match visualizer {
        SkinVisualizer::Dots => dots::render(val, theme, bar_rgb, scale),
        SkinVisualizer::Numerals => numerals::render(val, theme, bar_rgb, scale, 34.),
        SkinVisualizer::NumeralsCompact => numerals::render(val, theme, bar_rgb, scale, 26.),
        SkinVisualizer::Grid => grid::render(val, theme, bar_rgb, scale),
        SkinVisualizer::Lines => lines::render(rem, bar_rgb, scale, card_inner_w),
        SkinVisualizer::Columns => columns::render(rem, bar_rgb, scale),
        SkinVisualizer::Hatched => hatched::render(val, theme, bar_rgb, scale),
        SkinVisualizer::Balance => bars::render_balance(val, theme, bar_rgb, scale),
        SkinVisualizer::Bars => bars::render_inline(val, q, theme, bar_rgb, show_used, scale),
    }
}
