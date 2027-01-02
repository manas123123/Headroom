use crate::{
    analytics::heatmap::{YEARLY_HM_COLORS, YearlyHeatmap, compute_yearly_heatmap},
    design::{ShellTokens, c, dur_ms, rgb_a},
    domain::{Page, ProviderId, StudioTab, format_display_summary},
    providers::registry,
    state::{Action, AppState},
    surfaces::{
        popup::{PopupOpts, render_popup},
        readout::render_readout,
    },
    ui::components::{
        BtnSize, BtnVariant, f_btn, f_card, page_title, rgba_from_rgb, ring_gauge_el, subtitle,
        zebra_well,
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, Bounds, FontWeight, Pixels, canvas, div, ease_out_quint,
    fill, point, prelude::*, px, rgb, size,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

fn cached_yearly_heatmap(
    inputs: &[(ProviderId, Option<u8>)],
    history_cleared: bool,
) -> Arc<YearlyHeatmap> {
    thread_local! {
        static HM_CACHE: RefCell<Option<(Vec<(ProviderId, Option<u8>)>, bool, Arc<YearlyHeatmap>)>> =
            const { RefCell::new(None) };
    }
    HM_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((prev_in, prev_clr, hm)) = slot.as_ref()
            && *prev_clr == history_cleared
            && prev_in.as_slice() == inputs
        {
            return hm.clone();
        }
        let built = Arc::new(compute_yearly_heatmap(inputs, history_cleared));
        *slot = Some((inputs.to_vec(), history_cleared, built.clone()));
        built
    })
}

pub fn render_overview(
    state: &AppState,
    t: ShellTokens,
    content_width: f32,
    _scale_factor: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let ids = state.active_providers();
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(page_title("Overview", t));

    let mut page = div().flex().flex_col().gap(px(16.)).child(header);

    if ids.is_empty() {
        let on_browse = on_action.clone();
        return page
            .child(
                f_card(t)
                    .items_center()
                    .py(px(44.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("No providers enabled"),
                    )
                    .child(subtitle(
                        "Enable at least one provider to track live quotas, resets, and history.",
                        t,
                    ))
                    .child(
                        f_btn(
                            "ov-browse",
                            "Browse providers",
                            BtnVariant::Accent,
                            BtnSize::Md,
                            t,
                        )
                        .on_click(move |_, w, cx| {
                            on_browse(Action::Navigate(Page::Providers), w, cx)
                        }),
                    ),
            )
            .into_any_element();
    }

    // KPI computations
    let mut all_qs = Vec::new();
    let mut q5_rems = Vec::new();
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

    // 1. Top 4 separated stat cards (sentence-case labels, no live green dot)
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
    page = page.child(kpi_strip.with_animation(
        "ov-kpi-in",
        Animation::new(dur_ms(220, state.reduced_motion)).with_easing(ease_out_quint()),
        |el, d| el.opacity(0.2 + 0.8 * d).mt(px(8. * (1.0 - d))),
    ));

    // 2. Surface Bento (Popup Card left, Taskbar Readout + Hot Corner stacked right)
    let on_float = on_action.clone();
    let on_to_skins = on_action.clone();
    let on_to_tb = on_action.clone();
    let on_test_hot = on_action.clone();
    let on_to_layout = on_action.clone();

    let bento = div()
        .flex()
        .gap(px(14.))
        .w_full()
        .h(px(412.))
        .flex_none()
        .child(
            f_card(t)
                .id("ov-bento-popup")
                .flex_1()
                .h_full()
                .min_w_0()
                .gap(px(12.))
                .p(px(16.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child(format!("Popup Card · {}", state.skin.name())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    f_btn(
                                        "ov-float-btn",
                                        "Float",
                                        BtnVariant::Default,
                                        BtnSize::Sm,
                                        t,
                                    )
                                    .on_click(move |_, w, cx| on_float(Action::TogglePopup, w, cx)),
                                )
                                .child(ov_arrow_btn("ov-to-skins", t, move |w, cx| {
                                    on_to_skins(Action::SetStudioTab(StudioTab::Skins), w, cx);
                                    on_to_skins(Action::Navigate(Page::Studio), w, cx);
                                })),
                        ),
                )
                .child(
                    zebra_well(t)
                        .flex_1()
                        .min_h_0()
                        .h_full()
                        .overflow_hidden()
                        .p(px(14.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child({
                            let total_pages = ids.len().div_ceil(4).max(1);
                            let page_count_max = ids.len().min(4).max(1);
                            let rows_on_page = if state.skin.stacked()
                                || page_count_max == 1
                                || state.skin == crate::domain::SkinId::CompactRows
                            {
                                page_count_max
                            } else {
                                page_count_max.div_ceil(2)
                            };
                            let est_h = 64.0
                                + rows_on_page as f32 * 96.0
                                + if total_pages > 1 { 26.0 } else { 0.0 };
                            let fit_scale = (304.0 / est_h).clamp(0.45, 1.0);
                            render_popup(
                                state,
                                PopupOpts {
                                    skin: state.skin,
                                    live: true,
                                    interactive: true,
                                    fillets: None,
                                    external_fillets: false,
                                    scaled: true,
                                    id_prefix: "ov-prev",
                                    max_width: Some(300.),
                                    fill_window: false,
                                    scale_override: Some(fit_scale.clamp(0.55, 1.0)),
                                    theme_override: None,
                                    page_override: None,
                                    drag: None,
                                },
                                on_action.clone(),
                            )
                        }),
                ),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(
                    f_card(t)
                        .id("ov-bento-readout")
                        .flex_1()
                        .min_h_0()
                        .gap(px(10.))
                        .p(px(16.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.text))
                                        .child(format!("Taskbar Readout · {}", state.readout.name())),
                                )
                                .child(ov_arrow_btn("ov-to-tb", t, move |w, cx| {
                                    on_to_tb(Action::SetStudioTab(StudioTab::Taskbar), w, cx);
                                    on_to_tb(Action::Navigate(Page::Studio), w, cx);
                                })),
                        )
                        .child(
                            zebra_well(t)
                                .flex_1()
                                .min_h_0()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .px(px(14.))
                                        .py(px(9.))
                                        .rounded(px(10.))
                                        .bg(c(t.card_solid))
                                        .border_1()
                                        .border_color(c(t.stroke_strong))
                                        .child(render_readout(state, state.readout, true)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_size(px(11.))
                                .text_color(c(t.text_3))
                                .child(format_display_summary(&state.taskbar_displays))
                                .child(if state.hover_open {
                                    "Hover to open"
                                } else {
                                    "Click to open"
                                }),
                        ),
                )
                .child(
                    f_card(t)
                        .id("ov-bento-hotcorner")
                        .flex_1()
                        .min_h_0()
                        .gap(px(10.))
                        .p(px(16.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.text))
                                        .child(format!(
                                            "Hot Corner · {}",
                                            state.hot_position.label()
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            f_btn(
                                                "ov-test-hot",
                                                "Test",
                                                BtnVariant::Default,
                                                BtnSize::Sm,
                                                t,
                                            )
                                            .on_click(move |_, w, cx| {
                                                on_test_hot(Action::TestNotch, w, cx)
                                            }),
                                        )
                                        .child(ov_arrow_btn("ov-to-layout", t, move |w, cx| {
                                            on_to_layout(
                                                Action::SetStudioTab(StudioTab::Layout),
                                                w,
                                                cx,
                                            );
                                            on_to_layout(Action::Navigate(Page::Studio), w, cx);
                                        })),
                                ),
                        )
                        .child(
                            zebra_well(t)
                                .flex_1()
                                .min_h_0()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(mini_monitor_preview(
                                    state.hot_enabled,
                                    state.hot_position,
                                    state.reduced_motion,
                                    t,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_size(px(11.))
                                .text_color(c(t.text_3))
                                .child(if state.hot_enabled {
                                    format!("Dwell {} ms", state.delay_ms)
                                } else {
                                    "Off".to_string()
                                })
                                .child(format_display_summary(&state.hot_displays)),
                        ),
                ),
        );
    page = page.child(bento.with_animation(
        "ov-bento-in",
        Animation::new(dur_ms(260, state.reduced_motion)).with_easing(ease_out_quint()),
        |el, d| {
            let p = ((d - 0.12) / 0.88).clamp(0.0, 1.0);
            el.opacity(0.15 + 0.85 * p).mt(px(8. * (1.0 - p)))
        },
    ));

    // 3. Full-width 52-week Yearly Activity Heatmap (charcoal-to-coral ramp, single-canvas GPU batch)
    let hm_inputs: Vec<_> = ids
        .iter()
        .map(|&id| (id, state.quota(id, 0, false).remaining))
        .collect();
    let hm = cached_yearly_heatmap(&hm_inputs, state.history_cleared);

    let mut months_row = div()
        .flex()
        .items_end()
        .gap(px(3.))
        .pl(px(34.))
        .w_full();
    let mut month_map = [None; 52];
    for (col_idx, name) in &hm.month_labels {
        if *col_idx < 52 {
            month_map[*col_idx] = Some(*name);
        }
    }
    for m in month_map {
        months_row = months_row.child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(10.))
                .text_color(c(t.text_3))
                .whitespace_nowrap()
                .child(m.unwrap_or("")),
        );
    }

    let day_labels = div()
        .w(px(28.))
        .flex_none()
        .flex()
        .flex_col()
        .justify_between()
        .py(px(1.))
        .text_size(px(9.5))
        .text_color(c(t.text_3))
        .child("Mon")
        .child("Wed")
        .child("Fri");

    let cell_sz = ((content_width - 32. - 34. - 51. * 3.) / 52.).clamp(10., 22.);
    let grid_h = cell_sz * 7.0 + 3.0 * 6.0;
    let selected_key = state.ins_selected_cell.clone();
    let mut selected_pos: Option<(usize, usize)> = None;
    let mut hovered_tip: Option<(usize, usize, String)> = None;
    if let Some(ref sel_k) = selected_key {
        'find_sel: for (ci, col) in hm.cols.iter().enumerate() {
            for (ri, cell) in col.iter().enumerate() {
                if cell.key == *sel_k {
                    selected_pos = Some((ci, ri));
                    hovered_tip = Some((ci, ri, format!("{} · {}% used", cell.label, cell.pct)));
                    break 'find_sel;
                }
            }
        }
    }

    let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let bounds_paint = bounds_cell.clone();
    let bounds_move = bounds_cell;
    let hm_paint = hm.clone();
    let hm_move = hm.clone();
    let on_grid_move = on_action.clone();
    let on_grid_leave = on_action.clone();
    let last_hover_idx: Rc<Cell<Option<(usize, usize)>>> = Rc::new(Cell::new(selected_pos));
    let last_hover_leave = last_hover_idx.clone();
    let border_col = c(t.text);

    let hm_canvas = canvas(
        move |b, _, _| {
            bounds_paint.set(b);
            b
        },
        move |b, _, w, _| {
            let ox = f32::from(b.origin.x);
            let oy = f32::from(b.origin.y);
            let bw = f32::from(b.size.width);
            let gap = 3.0_f32;
            let cw = ((bw - gap * 51.0) / 52.0).max(4.0);
            let ch = cell_sz;
            for (ci, col) in hm_paint.cols.iter().enumerate() {
                let x = ox + ci as f32 * (cw + gap);
                for (ri, cell) in col.iter().enumerate() {
                    let y = oy + ri as f32 * (ch + gap);
                    let hex = YEARLY_HM_COLORS[cell.level.min(6)];
                    let fill_col = if cell.is_future {
                        rgb_a(hex, 0.28)
                    } else {
                        rgb(hex)
                    };
                    let mut quad = fill(
                        Bounds::new(point(px(x), px(y)), size(px(cw), px(ch))),
                        fill_col,
                    )
                    .corner_radii(px(3.));
                    if cell.is_today || selected_pos == Some((ci, ri)) {
                        quad = quad.border_widths(px(1.)).border_color(border_col);
                    }
                    w.paint_quad(quad);
                }
            }
        },
    )
    .size_full();

    let mut grid = div()
        .id("hm-grid")
        .relative()
        .flex_1()
        .min_w_0()
        .h(px(grid_h))
        .cursor_pointer()
        .on_mouse_move(move |ev, w, cx| {
            let b = bounds_move.get();
            let bw = f32::from(b.size.width);
            if bw <= 1.0 {
                return;
            }
            let gap = 3.0_f32;
            let cw = ((bw - gap * 51.0) / 52.0).max(4.0);
            let rx = f32::from(ev.position.x - b.origin.x);
            let ry = f32::from(ev.position.y - b.origin.y);
            if rx < 0.0 || ry < 0.0 || rx >= bw || ry >= grid_h {
                return;
            }
            let ci = (rx / (cw + gap)).floor() as usize;
            let ri = (ry / (cell_sz + gap)).floor() as usize;
            if ci < hm_move.cols.len() && ri < hm_move.cols[ci].len() {
                if last_hover_idx.get() != Some((ci, ri)) {
                    last_hover_idx.set(Some((ci, ri)));
                    on_grid_move(
                        Action::OverviewHoverHmCell(Some(hm_move.cols[ci][ri].key.clone())),
                        w,
                        cx,
                    );
                }
            }
        })
        .on_hover(move |hovered, w, cx| {
            if !*hovered && last_hover_leave.get().is_some() {
                last_hover_leave.set(None);
                on_grid_leave(Action::OverviewHoverHmCell(None), w, cx);
            }
        })
        .child(hm_canvas);

    if let Some((ci, ri, text)) = hovered_tip {
        let tip_w = 132.0_f32;
        let x_frac = (ci as f32 + 0.5) / 52.0;
        let y_top = ri as f32 * (cell_sz + 3.0) - 32.0;
        let tip = div()
            .absolute()
            .top(px(y_top))
            .w(px(tip_w))
            .px(px(10.))
            .py(px(5.))
            .rounded(px(6.))
            .bg(c(t.card_solid))
            .border_1()
            .border_color(c(t.stroke_strong))
            .shadow(vec![gpui::BoxShadow {
                color: rgb_a(0x0000_00, 0.42).into(),
                offset: point(px(0.), px(4.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
            }])
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c(t.text))
            .whitespace_nowrap()
            .child(text);
        let tip = if ci >= 47 {
            tip.right(px(0.))
        } else if ci <= 4 {
            tip.left(px(0.))
        } else {
            tip.left(gpui::relative(x_frac)).ml(px(-tip_w * 0.5))
        };
        grid = grid.child(tip);
    }

    let mut legend = div()
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(10.5))
        .text_color(c(t.text_3))
        .child("Less");
    for &hex in &YEARLY_HM_COLORS {
        legend = legend.child(div().size(px(10.)).rounded(px(2.)).bg(rgb(hex)));
    }
    legend = legend.child("More");

    let hm_card = f_card(t)
        .p(px(16.))
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Activity Heatmap"),
                )
                .child(legend),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(months_row)
                .child(div().flex().gap(px(6.)).child(day_labels).child(grid)),
        );

    page.child(hm_card.with_animation(
        "ov-hm-in",
        Animation::new(dur_ms(300, state.reduced_motion)).with_easing(ease_out_quint()),
        |el, d| {
            let p = ((d - 0.22) / 0.78).clamp(0.0, 1.0);
            el.opacity(0.15 + 0.85 * p).mt(px(8. * (1.0 - p)))
        },
    ))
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

fn ov_arrow_btn(
    id: &'static str,
    t: ShellTokens,
    on_click: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(26.))
        .flex_none()
        .rounded(px(7.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke_strong))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(14.))
        .text_color(c(t.text_2))
        .cursor_pointer()
        .hover(move |s| s.bg(c(t.card_hover)).text_color(c(t.text)))
        .on_click(move |_, w, cx| on_click(w, cx))
        .child("›")
}

fn mini_monitor_preview(
    enabled: bool,
    pos: crate::domain::HotPosition,
    reduced_motion: bool,
    t: ShellTokens,
) -> AnyElement {
    let screen_bg = if t.is_light() {
        c(t.mica)
    } else {
        rgb(0x0909_0b)
    };
    let mut mon = div()
        .relative()
        .overflow_hidden()
        .w(px(148.))
        .h(px(86.))
        .rounded(px(8.))
        .border_1()
        .border_color(c(t.stroke_strong))
        .bg(screen_bg);
    if !enabled {
        return mon
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.5))
            .text_color(c(t.text_3))
            .child("Off")
            .into_any_element();
    }
    let notch = div().absolute().bg(c(t.accent));
    let notch = match pos {
        crate::domain::HotPosition::TopLeft => notch
            .top_0()
            .left_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_br(px(6.)),
        crate::domain::HotPosition::TopCenter => notch
            .top_0()
            .left(px(55.))
            .w(px(38.))
            .h(px(11.))
            .rounded_b(px(5.)),
        crate::domain::HotPosition::TopRight => notch
            .top_0()
            .right_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_bl(px(6.)),
        crate::domain::HotPosition::MiddleLeft => notch
            .left_0()
            .top(px(28.))
            .w(px(11.))
            .h(px(30.))
            .rounded_r(px(5.)),
        crate::domain::HotPosition::MiddleRight => notch
            .right_0()
            .top(px(28.))
            .w(px(11.))
            .h(px(30.))
            .rounded_l(px(5.)),
        crate::domain::HotPosition::BottomLeft => notch
            .bottom_0()
            .left_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_tr(px(6.)),
        crate::domain::HotPosition::BottomCenter => notch
            .bottom_0()
            .left(px(55.))
            .w(px(38.))
            .h(px(11.))
            .rounded_t(px(5.)),
        crate::domain::HotPosition::BottomRight => notch
            .bottom_0()
            .right_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_tl(px(6.)),
    };
    mon = mon.child(notch.with_animation(
        gpui::ElementId::Name(format!("ov-notch-{pos:?}").into()),
        Animation::new(dur_ms(220, reduced_motion)).with_easing(ease_out_quint()),
        |el, d| el.opacity(0.25 + 0.75 * d),
    ));
    mon.into_any_element()
}
