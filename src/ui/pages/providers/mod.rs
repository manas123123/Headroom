mod available_tile;
mod enabled_card;
mod toolbar;

pub use enabled_card::render_provider_drag_ghost;

use crate::{
    design::{ShellTokens, c},
    domain::{ProviderCategory, ProviderFilter, ProviderId},
    providers::registry,
    state::{Action, AppState},
    ui::{
        components::{BtnSize, BtnVariant, f_btn, f_card, page_title, section_lbl},
        drag_flip::{DragFlipController, drag_event_layer, flip_container, flip_slot},
        shell::ClosingFlags,
    },
};
use gpui::{AnyElement, FontWeight, ScrollHandle, div, prelude::*, px};

#[allow(clippy::too_many_arguments)]
pub fn render_providers(
    state: &AppState,
    t: ShellTokens,
    closing: &ClosingFlags,
    content_width: f32,
    drag: &DragFlipController,
    scroll_handle: &ScrollHandle,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
    on_drop_commit: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> AnyElement {
    let enabled_cols = if content_width >= 1240. {
        3
    } else if content_width >= 680. {
        2
    } else {
        1
    };
    let avail_cols = if content_width >= 1320. {
        4
    } else if content_width >= 900. {
        3
    } else if content_width >= 560. {
        2
    } else {
        1
    };

    let query_lower = state.prov_query.trim().to_lowercase();
    let matches = |id: ProviderId| -> bool {
        let meta = registry::get(id).meta;
        if !query_lower.is_empty()
            && !meta.name.to_lowercase().contains(&query_lower)
            && !meta.short.to_lowercase().contains(&query_lower)
            && !meta.category.label().to_lowercase().contains(&query_lower)
        {
            return false;
        }
        let is_on = state.is_enabled(id);
        match state.prov_filter {
            ProviderFilter::All => true,
            ProviderFilter::Enabled => is_on,
            ProviderFilter::Available => !is_on,
            ProviderFilter::Ide => meta.category == ProviderCategory::Ide,
            ProviderFilter::Cli => meta.category == ProviderCategory::Cli,
            ProviderFilter::Web => meta.category == ProviderCategory::Web,
            ProviderFilter::Api => meta.category == ProviderCategory::Api,
        }
    };

    let enabled: Vec<ProviderId> = state
        .active_providers()
        .iter()
        .copied()
        .filter(|&id| matches(id))
        .collect();
    let enabled_order_keys: Vec<usize> = state.active_providers().iter().map(|id| id.0).collect();
    let available: Vec<ProviderId> = registry::all_ids()
        .into_iter()
        .filter(|&id| !state.is_enabled(id) && matches(id))
        .collect();

    let mut page = div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(page_title("Providers", t))
        .child(toolbar::render_toolbar(state, t, on_action));

    if enabled.is_empty() && available.is_empty() {
        let cb = on_action.clone();
        return page
            .child(
                f_card(t)
                    .items_center()
                    .py(px(34.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("No matching providers"),
                    )
                    .child(
                        f_btn("pf-reset", "Reset filters", BtnVariant::Default, BtnSize::Sm, t)
                            .on_click(move |_, w, cx| cb(Action::ResetProviderFilters, w, cx)),
                    ),
            )
            .into_any_element();
    }

    let any_dragging = drag.is_dragging();
    let mut grid_slot = div().flex().flex_col().gap(px(20.)).w_full();

    if !enabled.is_empty() {
        let mut grid = div().grid().grid_cols(enabled_cols).gap(px(12.)).w_full();
        for &id in &enabled {
            let ph = drag.placeholder_state(id.0);
            let card_el = enabled_card::render_enabled_card(
                state,
                id,
                t,
                closing,
                drag,
                ph,
                any_dragging,
                &enabled_order_keys,
                on_action,
            );
            grid = grid.child(flip_slot(drag.clone(), id.0, true, card_el));
        }
        grid_slot = grid_slot.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_lbl("Enabled", t))
                .child(grid),
        );
    }

    if !available.is_empty() {
        let mut grid = div().grid().grid_cols(avail_cols).gap(px(12.)).w_full();
        for &id in &available {
            let tile = available_tile::render_available_tile(id, any_dragging, t, on_action);
            grid = grid.child(flip_slot(drag.clone(), id.0, false, tile));
        }
        grid_slot = grid_slot.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_lbl("Available", t))
                .child(grid),
        );
    }

    page = page.child(flip_container(
        drag.clone(),
        scroll_handle.clone(),
        state.reduced_motion,
        grid_slot,
    ));

    let on_start = {
        let cb = on_action.clone();
        move |w: &mut gpui::Window, cx: &mut gpui::App| {
            cb(Action::CloseSourceMenu, w, cx);
        }
    };
    let on_reorder = {
        let cb = on_action.clone();
        move |from: usize, to: usize, w: &mut gpui::Window, cx: &mut gpui::App| {
            cb(
                Action::ReorderProvider {
                    from: ProviderId(from),
                    to: ProviderId(to),
                },
                w,
                cx,
            );
        }
    };
    let on_cancel = {
        let cb = on_action.clone();
        move |orig: Vec<usize>, w: &mut gpui::Window, cx: &mut gpui::App| {
            let order: Vec<ProviderId> = orig.into_iter().map(ProviderId).collect();
            cb(Action::RestoreProviderOrder(order), w, cx);
        }
    };

    drag_event_layer(
        drag.clone(),
        on_start,
        on_reorder,
        on_drop_commit,
        on_cancel,
        page,
    )
    .into_any_element()
}
