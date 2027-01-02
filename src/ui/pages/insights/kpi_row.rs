use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::InsightsRange,
    providers::registry,
    state::AppState,
    surfaces::readout::provider_mark_for_bg,
    ui::{
        components::{rgba_from_rgb, ring_gauge_el, svg_icon},
        pages::insights::data::InsightsData,
    },
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px, relative, rgb};

pub(super) fn render_kpi_row(state: &AppState, data: &InsightsData, t: ShellTokens) -> AnyElement {
    let range = state.ins_range;
    let hit_col = if data.limit_hits == 0 {
        t.ok
    } else if data.limit_hits >= 3 {
        t.err
    } else {
        t.warn
    };
    let hit_tag = if data.limit_hits == 0 {
        if range == InsightsRange::All {
            "none all time".to_string()
        } else {
            format!("none in {}", range.short_label())
        }
    } else if range == InsightsRange::All {
        "all time".to_string()
    } else {
        format!("in last {}", range.short_label())
    };
    let mut pips = div().flex().items_center().gap(px(3.5));
    for i in 0..5usize {
        let lit = i < data.limit_hits.min(5);
        pips = pips.child(
            div()
                .size(px(5.))
                .rounded_full()
                .bg(if lit {
                    c(hit_col)
                } else {
                    rgb_a(t.text >> 8, 0.14)
                }),
        );
    }

    let mut spark = div().flex().items_end().gap(px(2.5)).h(px(18.));
    for (i, &p) in data.hour_pcts.iter().enumerate() {
        let bh = ((f32::from(p) / f32::from(data.max_h_pct)) * 18.0).max(4.0);
        spark = spark.child(
            div()
                .w(px(3.))
                .h(px(bh))
                .rounded(px(2.))
                .bg(if i == data.peak_idx {
                    c(t.accent)
                } else {
                    rgb_a(t.text >> 8, 0.20)
                }),
        );
    }

    let ico_hit = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="13" height="13" fill="none"><path d="M8 2.4L14 13H2L8 2.4Z" stroke="#{hex:06x}" stroke-width="1.4" stroke-linejoin="round"/><path d="M8 6.4v3M8 11.2h.01" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round"/></svg>"##,
        hex = hit_col >> 8
    );
    let ico_cyc = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="13" height="13" fill="none"><circle cx="8" cy="8" r="5.3" stroke="#{hex:06x}" stroke-width="1.4" stroke-dasharray="22 12" stroke-linecap="round"/></svg>"##,
        hex = t.text_2 >> 8
    );
    let ico_top = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="13" height="13" fill="none"><path d="M8 2.2l1.6 3.5 3.8.5-2.8 2.6.7 3.8L8 10.7 4.7 12.6l.7-3.8L2.6 6.2l3.8-.5L8 2.2Z" stroke="#{hex:06x}" stroke-width="1.35" stroke-linejoin="round"/></svg>"##,
        hex = t.text_2 >> 8
    );
    let ico_clk = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="13" height="13" fill="none"><circle cx="8" cy="8" r="5.5" stroke="#{hex:06x}" stroke-width="1.4"/><path d="M8 5v3.2l2.1 1.3" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
        hex = t.text_2 >> 8
    );

    div()
        .flex()
        .gap(px(12.))
        .w_full()
        .child(ins_kpi_card(
            ico_hit,
            rgb_a(hit_col >> 8, 0.14),
            "Limit hits",
            hit_tag,
            div()
                .text_size(px(23.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(hit_col))
                .child(format!("{}", data.limit_hits)),
            Some(pips.into_any_element()),
            t,
        ))
        .child(ins_kpi_card(
            ico_cyc,
            rgb_a(t.text >> 8, 0.07),
            "Avg cycle used",
            "before reset".to_string(),
            div()
                .text_size(px(23.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.text))
                .child(format!("{}%", data.avg_cycle_used)),
            Some(ring_gauge_el(
                f32::from(data.avg_cycle_used) / 100.0,
                22.,
                2.6,
                rgba_from_rgb(t.text >> 8, 0.12),
                t.accent,
            )),
            t,
        ))
        .child(if data.active.len() >= 2 {
            let (top_id, top_pct, top_col) = data.top_share;
            ins_kpi_card(
                ico_top,
                rgb_a(t.text >> 8, 0.07),
                "Most used",
                format!("{top_pct}% share"),
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(t.text))
                    .child(provider_mark_for_bg(top_id, 22., t.is_light()))
                    .child(registry::get(top_id).meta.short),
                Some(
                    div()
                        .w(px(44.))
                        .h(px(5.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.10))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative((f32::from(top_pct) / 100.0).clamp(0.05, 1.0)))
                                .rounded_full()
                                .bg(rgb(top_col)),
                        )
                        .into_any_element(),
                ),
                t,
            )
        } else {
            ins_kpi_card(
                ico_top,
                rgb_a(t.text >> 8, 0.07),
                "Active streak",
                if range == InsightsRange::All {
                    "all time".to_string()
                } else {
                    format!("in last {}", range.short_label())
                },
                div()
                    .text_size(px(23.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(t.text))
                    .child(format!("{}d", data.solo_streak)),
                None,
                t,
            )
        })
        .child(ins_kpi_card(
            ico_clk,
            rgb_a(t.text >> 8, 0.07),
            "Peak time",
            format!("{}% of usage", data.peak_pct),
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.text))
                .child(data.peak_range),
            Some(spark.into_any_element()),
            t,
        ))
        .into_any_element()
}

fn ins_kpi_card(
    icon_svg: String,
    icon_bg: gpui::Rgba,
    label: &'static str,
    pill: String,
    value: gpui::Div,
    right_vis: Option<AnyElement>,
    t: ShellTokens,
) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(11.))
        .px(px(15.))
        .py(px(13.))
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(crate::design::card_shadows(t))
        .hover(move |s| s.border_color(c(t.stroke_strong)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .min_w_0()
                        .child(
                            div()
                                .size(px(24.))
                                .flex_none()
                                .rounded(px(7.))
                                .bg(icon_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(svg_icon(icon_svg, 13., 13.)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c(t.text_2))
                                .truncate()
                                .child(label),
                        ),
                )
                .child(
                    div()
                        .px(px(7.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.05))
                        .text_size(px(10.5))
                        .text_color(c(t.text_3))
                        .whitespace_nowrap()
                        .child(pill),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(value)
                .when_some(right_vis, |d, el| d.child(el)),
        )
}
