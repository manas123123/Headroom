use crate::{
    design::{ShellTokens, c, rgb_a},
    providers::registry,
    state::Action,
    surfaces::readout::provider_mark_for_bg,
    ui::{
        components::{BtnSize, BtnVariant, f_btn, f_card, svg_hex_alpha, svg_icon},
        pages::insights::data::InsightsData,
    },
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px, rgb};
use std::f32::consts::PI;

pub(super) fn render_share_card(
    data: &InsightsData,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_show_all = on_action.clone();
    let multi = data.active.len() >= 2;

    f_card(t)
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_hidden()
        .p(px(16.))
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(if multi {
                            "Provider Share"
                        } else {
                            "Cycle Efficiency"
                        }),
                )
                .child(if multi && !data.is_all {
                    f_btn("ins-show-all", "Show all", BtnVariant::Default, BtnSize::Sm, t)
                        .on_click(move |_, w, cx| on_show_all(Action::InsightsSelectAll, w, cx))
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(11.))
                        .text_color(c(t.text_3))
                        .child(if multi {
                            format!("{} providers", data.active.len())
                        } else {
                            registry::get(data.active[0]).meta.short.to_string()
                        })
                        .into_any_element()
                }),
        )
        .child(if multi {
            let seg_specs: Vec<(u8, u32, bool)> = data
                .share_data
                .iter()
                .map(|&(id, pct, col)| (pct, col, !data.is_all && !data.sel.contains(&id)))
                .collect();
            let donut_svg = build_donut_svg(&seg_specs, t);
            let center_sub = if data.is_all {
                format!("{} active", data.active.len())
            } else if data.sel.len() == 1 {
                registry::get(data.sel[0]).meta.short.to_string()
            } else {
                format!("{} selected", data.sel.len())
            };
            let mut list = div()
                .id("ins-share-list")
                .flex_1()
                .h_full()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(6.));
            for &(id, pct, col) in &data.share_data {
                let is_sel = !data.is_all && data.sel.contains(&id);
                let is_muted = !data.is_all && !data.sel.contains(&id);
                let on_pick = on_action.clone();
                list = list.child(
                    div()
                        .id(gpui::ElementId::Name(format!("ins-sh-{}", id.0).into()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(px(9.))
                        .bg(if is_sel {
                            rgb_a(t.accent >> 8, 0.10)
                        } else {
                            rgb_a(t.text >> 8, 0.03)
                        })
                        .border_1()
                        .border_color(if is_sel { c(t.accent) } else { c(t.stroke) })
                        .when(is_muted, |d| d.opacity(0.42))
                        .cursor_pointer()
                        .hover(move |s| s.border_color(c(t.stroke_strong)))
                        .on_click(move |_, w, cx| {
                            on_pick(Action::InsightsToggleProvider(id), w, cx)
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .min_w_0()
                                .child(div().size(px(8.)).rounded_full().bg(rgb(col)))
                                .child(provider_mark_for_bg(id, 18., t.is_light()))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c(t.text))
                                        .truncate()
                                        .child(registry::get(id).meta.short),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child(format!("{pct}%")),
                        ),
                );
            }
            div()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(18.))
                .child(donut_center(donut_svg, format!("{}%", data.filtered_pct), center_sub, t))
                .child(list)
                .into_any_element()
        } else {
            let eff_svg = build_donut_svg(&[(data.avg_cycle_used, t.accent >> 8, false)], t);
            div()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(18.))
                .child(donut_center(
                    eff_svg,
                    format!("{}%", data.avg_cycle_used),
                    "avg used".to_string(),
                    t,
                ))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(solo_stat_row(
                            "Completed cycles",
                            format!("{}", data.cycles),
                            t.text,
                            t,
                        ))
                        .child(solo_stat_row(
                            "Avg unspent",
                            format!("{}%", 100u8.saturating_sub(data.avg_cycle_used)),
                            t.text,
                            t,
                        ))
                        .child(solo_stat_row(
                            "Peak cycle",
                            format!("{}%", data.max_cycle_peak),
                            if data.max_cycle_peak >= 100 {
                                t.err
                            } else {
                                t.text
                            },
                            t,
                        )),
                )
                .into_any_element()
        })
        .into_any_element()
}

fn donut_center(svg: String, val: String, sub: String, t: ShellTokens) -> gpui::Div {
    div()
        .relative()
        .size(px(140.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(svg_icon(svg, 140., 140.))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(t.text))
                        .child(val),
                )
                .child(div().text_size(px(10.)).text_color(c(t.text_3)).child(sub)),
        )
}

fn solo_stat_row(label: &'static str, value: String, fg: u32, t: ShellTokens) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(9.))
        .bg(rgb_a(t.text >> 8, 0.03))
        .border_1()
        .border_color(c(t.stroke))
        .text_size(px(12.))
        .child(div().text_color(c(t.text_2)).child(label))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(fg))
                .child(value),
        )
}

fn build_donut_svg(segs: &[(u8, u32, bool)], t: ShellTokens) -> String {
    let r = 52.0_f32;
    let circ = 2.0 * PI * r;
    let (trk_hex, _) = svg_hex_alpha(t.text);
    let mut circles = format!(
        r#"<circle cx="70" cy="70" r="{r}" fill="none" stroke="{trk_hex}" stroke-opacity="0.08" stroke-width="15"/>"#
    );
    let mut offset = 0.0_f32;
    let gap = if segs.len() > 1 { 2.5 } else { 0.0 };
    for &(pct, col, muted) in segs {
        let raw_len = (f32::from(pct) / 100.0) * circ;
        let draw_len = (raw_len - gap).max(0.0);
        let col_hex = format!("#{:06x}", col);
        let op = if muted { 0.24 } else { 1.0 };
        circles.push_str(&format!(
            r#"<circle cx="70" cy="70" r="{r}" fill="none" stroke="{col_hex}" stroke-opacity="{op:.2}" stroke-width="15" stroke-dasharray="{draw_len:.2} {:.2}" stroke-dashoffset="{:.2}" transform="rotate(-90 70 70)"/>"#,
            (circ - draw_len).max(0.0),
            -offset
        ));
        offset += raw_len;
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="280" height="280" viewBox="0 0 140 140">{circles}</svg>"#
    )
}
