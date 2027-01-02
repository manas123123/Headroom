use crate::{
    analytics::heatmap::{
        YEARLY_HM_COLORS, YearlyHeatmap, compute_yearly_heatmap_from_daily,
    },
    auth::now_epoch_secs,
    design::{ShellTokens, c, dur_ms, rgb_a},
    domain::ProviderId,
    state::{Action, AppState},
    storage::{DbHandle, history_repo::daily_max_used},
    ui::components::f_card,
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

type HmCacheEntry = (Vec<(ProviderId, Option<u8>)>, bool, Arc<YearlyHeatmap>);

thread_local! {
    static HM_CACHE: RefCell<Option<HmCacheEntry>> = const { RefCell::new(None) };
}

pub fn clear_cache() {
    HM_CACHE.with(|c| *c.borrow_mut() = None);
}

fn cached_yearly_heatmap(
    inputs: &[(ProviderId, Option<u8>)],
    history_cleared: bool,
) -> Arc<YearlyHeatmap> {
    HM_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((prev_in, prev_clr, hm)) = slot.as_ref()
            && *prev_clr == history_cleared
            && prev_in.as_slice() == inputs
        {
            return hm.clone();
        }
        let built = if history_cleared || inputs.is_empty() {
            Arc::new(compute_yearly_heatmap_from_daily(
                &std::collections::HashMap::new(),
                true,
            ))
        } else {
            let pids: Vec<usize> = inputs.iter().map(|(id, _)| id.0).collect();
            let since = now_epoch_secs() - 370 * 86_400;
            let mut daily = DbHandle::open_default()
                .ok()
                .and_then(|db| daily_max_used(&db, &pids, since).ok())
                .unwrap_or_default();
            // Reflect the latest live reading for today immediately even before the next poll.
            let today = now_epoch_secs().div_euclid(86_400);
            for &(_, rem_opt) in inputs {
                if let Some(rem) = rem_opt {
                    let used = 100u32.saturating_sub(u32::from(rem));
                    daily
                        .entry(today)
                        .and_modify(|cur| *cur = (*cur).max(used))
                        .or_insert(used);
                }
            }
            Arc::new(compute_yearly_heatmap_from_daily(&daily, false))
        };
        *slot = Some((inputs.to_vec(), history_cleared, built.clone()));
        built
    })
}

pub(super) fn render_heatmap_card(
    state: &AppState,
    ids: &[ProviderId],
    t: ShellTokens,
    content_width: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let hm_inputs: Vec<_> = ids
        .iter()
        .map(|&id| (id, state.quota(id, 0, false).remaining))
        .collect();
    let hm = cached_yearly_heatmap(&hm_inputs, state.history_cleared);

    let mut months_row = div().flex().items_end().gap(px(3.)).pl(px(34.)).w_full();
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
    let selected_key = state.ins_selected_cell.as_deref();
    let mut selected_pos: Option<(usize, usize)> = None;
    let mut hovered_tip: Option<(usize, usize, String)> = None;
    if let Some(sel_k) = selected_key {
        'find_sel: for (ci, col) in hm.cols.iter().enumerate() {
            for (ri, cell) in col.iter().enumerate() {
                if cell.key == sel_k {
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
            if ci < hm_move.cols.len()
                && ri < hm_move.cols[ci].len()
                && last_hover_idx.get() != Some((ci, ri))
            {
                last_hover_idx.set(Some((ci, ri)));
                on_grid_move(
                    Action::OverviewHoverHmCell(Some(hm_move.cols[ci][ri].key.clone())),
                    w,
                    cx,
                );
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
                color: rgb_a(0x000000, 0.42).into(),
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

    hm_card
        .with_animation(
            "ov-hm-in",
            Animation::new(dur_ms(300, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.22) / 0.78).clamp(0.0, 1.0);
                el.opacity(0.15 + 0.85 * p).mt(px(8. * (1.0 - p)))
            },
        )
        .into_any_element()
}
