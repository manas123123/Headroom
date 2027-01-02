use crate::{
    design::{ShellTokens, c, dur_ms},
    domain::ProviderId,
    providers::registry,
    state::AppState,
    ui::components::{rgba_from_rgb, ring_gauge_el},
};
use gpui::{Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px};

pub(super) fn render_kpi_strip(state: &AppState, ids: &[ProviderId], t: ShellTokens) -> AnyElement {
    let mut all_qs = Vec::with_capacity(ids.len() * 2);
    let mut q5_rems = Vec::with_capacity(ids.len());
    for &id in ids {
        let q0 = state.quota(id, 0, false);
        let q1 = state.quota(id, 1, false);
        if let Some(r) = q0.remaining {
            q5_rems.push(r);
            all_qs.push((id, 0usize, q0, r));
        }
        if let Some(r) = q1.remaining {
            all_qs.push((id, 1usize, q1, r));
        }
    }
    let avg5: u8 = if q5_rems.is_empty() {
        0
    } else {
        (q5_rems.iter().map(|&r| u32::from(r)).sum::<u32>() / q5_rems.len() as u32) as u8
    };
    let lowest = all_qs.iter().min_by_key(|x| x.3).copied();

    let avg_col = if avg5 <= state.alert_5h_pct {
        t.err
    } else if avg5 <= 35 {
        t.warn
    } else {
        t.accent
    };
    let avg_trk = rgba_from_rgb(t.text >> 8, 0.14);

    let kpi_strip = div()
        .flex()
        .gap(px(12.))
        .w_full()
        .child(ov_stat_card(
            "ov-kpi-providers",
            "Providers",
            div()
                .text_size(px(21.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.text))
                .child(format!("{}", ids.len())),
            None,
            t,
        ))
        .child(ov_stat_card(
            "ov-kpi-avg5",
            "Avg 5h Headroom",
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(21.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(t.text))
                        .child(format!("{avg5}%")),
                )
                .child(ring_gauge_el(
                    f32::from(avg5) / 100.0,
                    20.,
                    2.6,
                    avg_trk,
                    avg_col,
                )),
            None,
            t,
        ))
        .child(ov_stat_card(
            "ov-kpi-tight",
            "Tightest Quota",
            div()
                .text_size(px(21.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(match lowest {
                    Some(x) if x.3 <= state.alert_5h_pct => t.err,
                    Some(x) if x.3 <= 35 => t.warn,
                    _ => t.text,
                }))
                .child(lowest.map_or("—".to_string(), |x| format!("{}%", x.3))),
            lowest.map(|x| {
                format!(
                    "{} · {}",
                    registry::get(x.0).meta.short,
                    if x.1 == 1 { "Wk" } else { "5h" }
                )
            }),
            t,
        ))
        .child(ov_stat_card(
            "ov-kpi-reset",
            "Next Reset",
            div()
                .text_size(px(21.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.text))
                .child(lowest.map_or("—".to_string(), |x| x.2.fmt_reset(false))),
            lowest.map(|x| x.2.clock.unwrap_or("—").to_string()),
            t,
        ));

    kpi_strip
        .with_animation(
            "ov-kpi-in",
            Animation::new(dur_ms(220, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| el.opacity(0.2 + 0.8 * d).mt(px(8. * (1.0 - d))),
        )
        .into_any_element()
}

fn ov_stat_card(
    id: &'static str,
    label: &'static str,
    value: gpui::Div,
    right_sub: Option<String>,
    t: ShellTokens,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .px(px(16.))
        .py(px(13.))
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(crate::design::card_shadows(t))
        .hover(move |s| s.border_color(c(t.stroke_strong)))
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(t.text_3))
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .gap(px(8.))
                .child(value)
                .when_some(right_sub, |d, s| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(c(t.text_3))
                            .truncate()
                            .child(s),
                    )
                }),
        )
}
