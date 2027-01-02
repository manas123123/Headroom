mod layout_dock;
mod skins_dock;
mod stage;
mod taskbar_dock;
mod themes_dock;

pub use stage::studio_stage_scale;

use crate::{
    design::{ShellTokens, c, dur_ms, rgb_a},
    domain::{ProviderId, SkinFilter, StudioTab, ThemeFilter},
    state::{Action, AppState},
    ui::{
        components::{BtnSize, BtnVariant, f_btn, f_card, page_title, seg_btn, seg_group, toggle_switch},
        drag_flip::{DragFlipController, drag_event_layer},
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, ScrollHandle, div, ease_out_quint, prelude::*,
    px,
};

pub fn render_studio(
    state: &AppState,
    t: ShellTokens,
    drag: &DragFlipController,
    scroll_handle: &ScrollHandle,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
    on_drop_commit: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> AnyElement {
    let on_restore = on_action.clone();
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(page_title("Studio", t))
        .child(
            f_btn(
                "st-restore",
                "Restore defaults",
                BtnVariant::Default,
                BtnSize::Sm,
                t,
            )
            .on_click(move |_, w, cx| on_restore(Action::RestoreStudioDefaults, w, cx)),
        );

    let stage_card = stage::render_stage_card(state, t, drag, scroll_handle, on_action);

    let mut tabs = div()
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(7.))
        .bg(c(t.card_solid))
        .border_1()
        .border_color(c(t.stroke));
    for tab in StudioTab::ALL {
        let active = state.studio_tab == tab;
        let cb = on_action.clone();
        tabs = tabs.child(
            div()
                .id(gpui::ElementId::Name(format!("st-tab-{}", tab.label()).into()))
                .px(px(12.))
                .py(px(6.))
                .rounded(px(7.))
                .text_size(px(12.5))
                .cursor_pointer()
                .when(active, |d| {
                    d.bg(rgb_a(t.text >> 8, 0.09))
                        .text_color(c(t.text))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!active, |d| {
                    d.text_color(c(t.text_2))
                        .hover(move |s| s.text_color(c(t.text)))
                })
                .on_click(move |_, w, cx| cb(Action::SetStudioTab(tab), w, cx))
                .child(tab.label()),
        );
    }

    let dock_right: AnyElement = match state.studio_tab {
        StudioTab::Themes => {
            let mut fseg = seg_group(t);
            for tf in ThemeFilter::ALL {
                let cb = on_action.clone();
                fseg = fseg.child(
                    seg_btn(
                        gpui::ElementId::Name(format!("st-tf-{}", tf.label()).into()),
                        tf.label(),
                        state.theme_filter == tf,
                        t,
                    )
                    .on_click(move |_, w, cx| cb(Action::SetThemeFilter(tf), w, cx)),
                );
            }
            let on_cust = on_action.clone();
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(fseg)
                .child(
                    f_btn(
                        "st-cust-btn",
                        "Custom",
                        if state.custom_open {
                            BtnVariant::Accent
                        } else {
                            BtnVariant::Default
                        },
                        BtnSize::Sm,
                        t,
                    )
                    .on_click(move |_, w, cx| on_cust(Action::ToggleCustomThemePanel, w, cx)),
                )
                .into_any_element()
        }
        StudioTab::Skins => {
            let mut fseg = seg_group(t);
            for sf in SkinFilter::ALL {
                let cb = on_action.clone();
                fseg = fseg.child(
                    seg_btn(
                        gpui::ElementId::Name(format!("skf-{}", sf.label()).into()),
                        sf.label(),
                        state.skin_filter == sf,
                        t,
                    )
                    .on_click(move |_, w, cx| cb(Action::SetSkinFilter(sf), w, cx)),
                );
            }
            fseg.into_any_element()
        }
        StudioTab::Taskbar => {
            let on_tb0 = on_action.clone();
            let on_tb1 = on_action.clone();
            seg_group(t)
                .child(
                    seg_btn("st-tb-left", "Bottom-left", !state.tray_only, t)
                        .on_click(move |_, w, cx| on_tb0(Action::SetTrayOnly(false), w, cx)),
                )
                .child(
                    seg_btn("st-tb-tray", "System tray", state.tray_only, t)
                        .on_click(move |_, w, cx| on_tb1(Action::SetTrayOnly(true), w, cx)),
                )
                .into_any_element()
        }
        StudioTab::Layout => {
            let on_hot = on_action.clone();
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(c(t.text_2))
                        .child("Hot corner"),
                )
                .child(
                    toggle_switch("st-hot-sw", state.hot_enabled, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_hot(Action::ToggleHotCorner, w, cx)),
                )
                .into_any_element()
        }
    };

    let dock_body = match state.studio_tab {
        StudioTab::Themes => themes_dock::render_themes_dock(state, t, on_action),
        StudioTab::Skins => skins_dock::render_skins_dock(state, t, on_action),
        StudioTab::Taskbar => taskbar_dock::render_taskbar_dock(state, t, on_action),
        StudioTab::Layout => layout_dock::render_layout_dock(state, t, on_action),
    };

    let dock_card = f_card(t)
        .p_0()
        .gap_0()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .px(px(14.))
                .py(px(10.))
                .rounded_t(px(11.))
                .bg(rgb_a(t.text >> 8, 0.025))
                .border_b_1()
                .border_color(c(t.stroke))
                .child(tabs)
                .child(dock_right),
        )
        .child(
            div()
                .w_full()
                .p(px(14.))
                .when(!state.custom_open, |d| d.h(px(336.)).overflow_hidden())
                .flex()
                .flex_col()
                .child(dock_body)
                .with_animation(
                    gpui::ElementId::Name(format!("studio-tab-{:?}", state.studio_tab).into()),
                    Animation::new(dur_ms(180, state.reduced_motion))
                        .with_easing(ease_out_quint()),
                    |el, d| el.opacity(0.2 + 0.8 * d).mt(px(6. * (1.0 - d))),
                ),
        );

    let page_div = div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(header)
        .child(stage_card)
        .child(dock_card);
    let on_start = |_: &mut gpui::Window, _: &mut gpui::App| {};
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
        page_div,
    )
    .into_any_element()
}
