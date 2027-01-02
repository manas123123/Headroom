use crate::{
    analytics::burndown::HIST_STEPS,
    design::{ShellTokens, c, rgb_a},
    domain::InsightsRange,
    providers::registry,
    state::{Action, AppState},
    ui::{
        components::{f_card, svg_hex_alpha, svg_icon},
        pages::insights::data::{InsightsData, SVG_H, SVG_W, TIMELINE_STEPS, TimelineSeries, format_ago},
    },
};
use std::{cell::RefCell, sync::Arc};

use gpui::{AnyElement, FontWeight, div, prelude::*, px, relative, rgb};

type SawtoothCacheEntry = ((usize, u8, bool), String);

thread_local! {
    static SAWTOOTH_SVG_CACHE: RefCell<Option<SawtoothCacheEntry>> =
        const { RefCell::new(None) };
}

pub(super) fn clear_cache() {
    SAWTOOTH_SVG_CACHE.with(|c| *c.borrow_mut() = None);
}

pub(super) fn render_timeline_card(
    state: &AppState,
    data: &Arc<InsightsData>,
    t: ShellTokens,
    content_width: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let win = state.ins_window;
    let range = state.ins_range;
    let n = TIMELINE_STEPS;

    let mut tl_legend = div().flex().flex_wrap().items_center().gap(px(10.));
    for s in data.series_list.iter().take(4) {
        tl_legend = tl_legend.child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.))
                .text_color(c(t.text_2))
                .child(div().w(px(8.)).h(px(3.)).rounded_full().bg(rgb(s.col)))
                .child(registry::get(s.id).meta.short),
        );
    }
    if data.series_list.len() > 4 {
        tl_legend = tl_legend.child(
            div()
                .text_size(px(10.5))
                .text_color(c(t.text_3))
                .child(format!("+{}", data.series_list.len() - 4)),
        );
    }

    let x_ticks: Vec<&str> = match range {
        InsightsRange::H24 => vec!["24h ago", "18h ago", "12h ago", "6h ago", "Now"],
        InsightsRange::D7 => vec![
            "7d ago", "6d ago", "5d ago", "4d ago", "3d ago", "2d ago", "1d ago", "Now",
        ],
        InsightsRange::D30 => vec!["30d ago", "22d ago", "15d ago", "7d ago", "Now"],
        InsightsRange::D90 => vec!["90d ago", "68d ago", "45d ago", "22d ago", "Now"],
        InsightsRange::Y1 => vec!["12m ago", "9m ago", "6m ago", "3m ago", "Now"],
        InsightsRange::All => vec!["Start", "1y ago", "6m ago", "2m ago", "Now"],
    };

    let svg_key = (Arc::as_ptr(data) as usize, data.alert_pct, t.is_light());
    let timeline_svg = SAWTOOTH_SVG_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((prev_key, prev_svg)) = slot.as_ref()
            && *prev_key == svg_key
        {
            return prev_svg.clone();
        }
        let built = build_sawtooth_svg(&data.series_list, data.alert_pct, t, SVG_W, SVG_H);
        *slot = Some((svg_key, built.clone()));
        built
    });
    let chart_w = (content_width - 88.).clamp(280., 1240.);
    let chart_h = 192.0_f32;
    let mut plot = div()
        .relative()
        .flex_1()
        .h(px(chart_h))
        .child(
            div()
                .absolute()
                .inset_0()
                .child(svg_icon(timeline_svg, chart_w, chart_h)),
        )
        .child(
            div()
                .absolute()
                .right(px(4.))
                .bottom(relative(f32::from(data.alert_pct) / 100.0 + 0.02))
                .text_size(px(9.5))
                .text_color(rgb_a(t.err >> 8, 0.8))
                .child(format!("Alert {}%", data.alert_pct)),
        );
    for &idx in &data.limit_hit_pts {
        plot = plot.child(
            div()
                .absolute()
                .left(relative(idx as f32 / n as f32))
                .bottom(px(-3.5))
                .ml(px(-3.5))
                .size(px(7.))
                .rounded_full()
                .bg(c(t.err))
                .border_1()
                .border_color(c(t.card)),
        );
    }
    for s in &data.series_list {
        plot = plot.child(
            div()
                .absolute()
                .right(px(-4.))
                .top(relative(1.0 - f32::from(s.end_rem) / 100.0))
                .mt(px(-4.))
                .size(px(8.))
                .rounded_full()
                .bg(rgb(s.col)),
        );
    }

    let mut hover_layer = div().absolute().inset_0().flex();
    for hi in 0..=HIST_STEPS {
        let on_enter = on_action.clone();
        let on_leave = on_action.clone();
        hover_layer = hover_layer.child(
            div()
                .id(gpui::ElementId::Name(format!("ins-tl-hv-{hi}").into()))
                .flex_1()
                .h_full()
                .on_hover(move |hovered, w, cx| {
                    if *hovered {
                        on_enter(Action::InsightsHoverBurndownEnter(hi), w, cx);
                    } else {
                        on_leave(Action::InsightsHoverBurndownLeave(hi), w, cx);
                    }
                }),
        );
    }
    plot = plot.child(hover_layer);

    if let Some(hi) = state.ins_bd_hover
        && !data.tl_empty
    {
        let frac = hi as f32 / HIST_STEPS as f32;
        let sample_idx = ((frac * n as f32).round() as usize).min(n);
        let tip_hdr = if hi == HIST_STEPS {
            "Now".to_string()
        } else {
            format_ago(range, 1.0 - frac)
        };
        plot = plot.child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(frac))
                .w(px(1.))
                .bg(rgb_a(t.text >> 8, 0.28)),
        );
        for s in &data.series_list {
            let v = s.step_vals[sample_idx];
            plot = plot.child(
                div()
                    .absolute()
                    .left(relative(frac))
                    .top(relative(1.0 - f32::from(v) / 100.0))
                    .ml(px(-4.))
                    .mt(px(-4.))
                    .size(px(8.))
                    .rounded_full()
                    .bg(rgb(s.col))
                    .border_1()
                    .border_color(c(t.card)),
            );
        }
        let mut tip = div()
            .absolute()
            .top(px(8.))
            .min_w(px(138.))
            .p(px(9.))
            .rounded(px(8.))
            .bg(rgb_a(t.card_solid >> 8, 0.96))
            .border_1()
            .border_color(c(t.stroke_strong))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .pb(px(3.))
                    .border_b_1()
                    .border_color(c(t.stroke))
                    .text_size(px(10.))
                    .text_color(c(t.text_3))
                    .child(tip_hdr),
            );
        tip = if hi >= 7 {
            tip.right(px(12.))
        } else {
            tip.left(relative((frac + 0.03).min(0.75)))
        };
        for s in data.series_list.iter().take(5) {
            let v = s.step_vals[sample_idx];
            tip = tip.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .text_size(px(11.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_color(c(t.text_2))
                            .child(div().size(px(6.)).rounded_full().bg(rgb(s.col)))
                            .child(registry::get(s.id).meta.short),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child(format!("{v}%")),
                    ),
            );
        }
        plot = plot.child(tip);
    }

    f_card(t)
        .h(px(292.))
        .flex_none()
        .overflow_hidden()
        .p(px(16.))
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child("Quota Timeline"),
                        )
                        .child(tl_legend),
                )
                .child(
                    div()
                        .px(px(8.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.06))
                        .text_size(px(10.5))
                        .text_color(c(t.text_3))
                        .child(format!(
                            "{} · {}",
                            if win == 0 { "5h" } else { "Weekly" },
                            if range == InsightsRange::All {
                                "All time"
                            } else {
                                range.short_label()
                            }
                        )),
                ),
        )
        .child(if data.tl_empty {
            div()
                .h(px(216.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(c(t.text_3))
                .child("No recorded readings yet.")
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .gap(px(10.))
                        .child(
                            div()
                                .w(px(32.))
                                .h(px(chart_h))
                                .flex_none()
                                .flex()
                                .flex_col()
                                .justify_between()
                                .items_end()
                                .text_size(px(10.))
                                .text_color(c(t.text_3))
                                .child("100%")
                                .child("50%")
                                .child("0%"),
                        )
                        .child(plot),
                )
                .child(
                    div()
                        .pl(px(42.))
                        .flex()
                        .justify_between()
                        .text_size(px(10.))
                        .text_color(c(t.text_3))
                        .children(x_ticks),
                )
                .into_any_element()
        })
        .into_any_element()
}

fn build_sawtooth_svg(
    series: &[TimelineSeries],
    alert_pct: u8,
    t: ShellTokens,
    w: f32,
    h: f32,
) -> String {
    let (grid_hex, _) = svg_hex_alpha(t.text);
    let (err_hex, _) = svg_hex_alpha(t.err);
    let mut defs = String::new();
    let mut body = String::new();

    for v in [0.0_f32, 50.0, 100.0] {
        let y = (1.0 - v / 100.0) * h;
        body.push_str(&format!(
            r#"<line x1="0" y1="{y:.1}" x2="{w:.1}" y2="{y:.1}" stroke="{grid_hex}" stroke-opacity="0.08" stroke-width="1"/>"#
        ));
    }
    let alert_y = (1.0 - f32::from(alert_pct) / 100.0) * h;
    body.push_str(&format!(
        r#"<line x1="0" y1="{alert_y:.1}" x2="{w:.1}" y2="{alert_y:.1}" stroke="{err_hex}" stroke-opacity="0.34" stroke-width="1" stroke-dasharray="4 4"/>"#
    ));

    for s in series {
        let col_hex = format!("#{:06x}", s.col);
        defs.push_str(&format!(
            r#"<linearGradient id="g{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="{col_hex}" stop-opacity="0.14"/><stop offset="100%" stop-color="{col_hex}" stop-opacity="0.00"/></linearGradient>"#,
            id = s.id.0
        ));
        for coords in &s.seg_polys {
            if coords.is_empty() {
                continue;
            }
            let mut d = format!("M{:.1},{:.1}", coords[0].0, coords[0].1);
            for i in 1..coords.len() {
                let p0 = coords[i - 1];
                let p1 = coords[i];
                let cx = (p0.0 + p1.0) * 0.5;
                d.push_str(&format!(
                    " C{cx:.1},{:.1} {cx:.1},{:.1} {:.1},{:.1}",
                    p0.1, p1.1, p1.0, p1.1
                ));
            }
            let first = coords[0];
            let last = coords[coords.len() - 1];
            let area = format!("{d} L{:.1},{h:.1} L{:.1},{h:.1} Z", last.0, first.0);
            body.push_str(&format!(
                r#"<path d="{area}" fill="url(#g{id})"/><path d="{d}" fill="none" stroke="{col_hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
                id = s.id.0
            ));
        }
        for &(jx, jy_low) in &s.reset_jumps {
            body.push_str(&format!(
                r#"<line x1="{jx:.1}" y1="{jy_low:.1}" x2="{jx:.1}" y2="0" stroke="{col_hex}" stroke-opacity="0.34" stroke-width="1.2" stroke-dasharray="2 3"/>"#
            ));
        }
    }

    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{rw:.0}" height="{rh:.0}" viewBox="0 0 {w:.0} {h:.0}" preserveAspectRatio="none"><defs>{defs}</defs>{body}</svg>"#,
        rw = w * 1.5,
        rh = h * 1.5,
    )
}
