use crate::{
    design::{ShellTokens, c, dur_ms, rgb_a},
    domain::{AlertDnd, Page},
    state::{Action, AppState},
    ui::components::svg_icon,
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, Window, div, ease_out_quint, prelude::*, px,
    rgb,
};
use std::{cell::RefCell, time::Instant};

pub(super) fn render_sidebar(
    state: &AppState,
    window: &Window,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let collapsed = state.sidebar_collapsed;
    let on_sb = on_action.clone();
    let mut nav = div().flex().flex_col().gap(px(3.)).flex_1().px(px(10.));
    for p in [Page::Overview, Page::Insights, Page::Providers, Page::Studio] {
        let active = state.page == p;
        let cb = on_action.clone();
        nav = nav.child(nav_item(p, active, collapsed, false, t, cb));
    }
    let dnd_active = state.alert_dnd != AlertDnd::Off;
    let nav_foot = div()
        .flex_none()
        .px(px(10.))
        .pt(px(8.))
        .border_t_1()
        .border_color(c(t.stroke))
        .child(nav_item(
            Page::Settings,
            state.page == Page::Settings,
            collapsed,
            dnd_active,
            t,
            on_action.clone(),
        ));

    let sidebar_header = if !collapsed {
        div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .when(!window.is_maximized(), |d| d.pt(px(6.)))
            .child({
                let d = div()
                    .id("drag-sb-brand")
                    .flex_1()
                    .h_full()
                    .pl(px(14.))
                    .pr(px(8.))
                    .window_control_area(gpui::WindowControlArea::Drag)
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .text_size(px(14.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(t.text))
                    .child(svg_icon(
                        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="64" height="64"><rect width="512" height="512" rx="112" fill="#1a1a1a" stroke="#ffffff" stroke-opacity="0.22" stroke-width="20"/><g fill="#ffffff"><circle cx="188" cy="188" r="47"/><circle cx="324" cy="188" r="47"/><circle cx="188" cy="324" r="47"/></g><circle cx="324" cy="324" r="47" fill="#f5f5f5" fill-opacity="0.4"/></svg>"##.to_string(),
                        22.0,
                        22.0,
                    ))
                    .child("Headroom");
                #[cfg(windows)]
                let d = d.on_mouse_down(gpui::MouseButton::Left, |ev, w, cx| {
                    cx.stop_propagation();
                    if ev.click_count >= 2 {
                        crate::tray::toggle_maximize(w);
                    } else {
                        crate::tray::begin_window_drag(w);
                    }
                });
                d
            })
            .child(
                div()
                    .id("sb-toggle")
                    .size(px(26.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(c(t.text_3))
                    .cursor_pointer()
                    .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                    .on_click(move |_, w, cx| on_sb(Action::ToggleSidebar, w, cx))
                    .child(svg_icon(
                        format!(
                            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="64" height="64" fill="none"><rect x="2.5" y="3.5" width="15" height="13" rx="2" stroke="#{hex:06x}" stroke-width="1.5"/><path d="M7.5 3.5V16.5" stroke="#{hex:06x}" stroke-width="1.5"/></svg>"##,
                            hex = t.text_3 >> 8
                        ),
                        15.0,
                        15.0,
                    )),
            )
            .child(drag_spacer("drag-sb-r", Some(10.)))
    } else {
        div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .when(!window.is_maximized(), |d| d.pt(px(6.)))
            .child(drag_spacer("drag-sbc-l", None))
            .child(
                div()
                    .id("sb-toggle")
                    .size(px(26.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(c(t.text_3))
                    .cursor_pointer()
                    .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                    .on_click(move |_, w, cx| on_sb(Action::ToggleSidebar, w, cx))
                    .child("»"),
            )
            .child(drag_spacer("drag-sbc-r", None))
    };

    let sb_from_w = if collapsed { 204.0 } else { 58.0 };
    let sb_to_w = if collapsed { 58.0 } else { 204.0 };
    let sb_anim = {
        thread_local! {
            static SB_CACHE: RefCell<(bool, Option<Instant>)> = const { RefCell::new((false, None)) };
        }
        let dur = dur_ms(180, state.reduced_motion);
        SB_CACHE.with(|c| {
            let mut st = c.borrow_mut();
            if st.0 != collapsed {
                st.0 = collapsed;
                if state.reduced_motion {
                    st.1 = None;
                    false
                } else {
                    st.1 = Some(Instant::now());
                    true
                }
            } else if let Some(t0) = st.1 {
                if !state.reduced_motion && t0.elapsed() < dur {
                    true
                } else {
                    st.1 = None;
                    false
                }
            } else {
                false
            }
        })
    };

    let sidebar_base = div()
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        .pb(px(12.))
        .child(sidebar_header)
        .child(nav)
        .child(nav_foot);

    if sb_anim {
        sidebar_base
            .with_animation(
                gpui::ElementId::Name(format!("sb-w-{collapsed}").into()),
                Animation::new(dur_ms(180, state.reduced_motion)).with_easing(ease_out_quint()),
                move |el, d| el.w(px(sb_from_w + (sb_to_w - sb_from_w) * d)),
            )
            .into_any_element()
    } else {
        sidebar_base.w(px(sb_to_w)).into_any_element()
    }
}

fn drag_spacer(id: &'static str, width_px: Option<f32>) -> gpui::Stateful<gpui::Div> {
    let d = div()
        .id(id)
        .h_full()
        .window_control_area(gpui::WindowControlArea::Drag);
    let d = if let Some(w) = width_px {
        d.w(px(w))
    } else {
        d.flex_1()
    };
    #[cfg(windows)]
    let d = d.on_mouse_down(gpui::MouseButton::Left, |ev, w, cx| {
        cx.stop_propagation();
        if ev.click_count >= 2 {
            crate::tray::toggle_maximize(w);
        } else {
            crate::tray::begin_window_drag(w);
        }
    });
    d
}

fn nav_icon(page: Page, active: bool, t: ShellTokens) -> gpui::Div {
    let col = if active { t.accent } else { t.text_2 };
    let svg_str = match page {
        Page::Overview => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="64" height="64" fill="none"><rect x="2.2" y="2.2" width="5.8" height="5.8" rx="1.4" stroke="#{hex:06x}" stroke-width="1.45"/><rect x="10" y="2.2" width="5.8" height="5.8" rx="1.4" stroke="#{hex:06x}" stroke-width="1.45"/><rect x="2.2" y="10" width="5.8" height="5.8" rx="1.4" stroke="#{hex:06x}" stroke-width="1.45"/><rect x="10" y="10" width="5.8" height="5.8" rx="1.4" stroke="#{hex:06x}" stroke-width="1.45"/></svg>"##,
            hex = col >> 8
        ),
        Page::Insights => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="64" height="64" fill="none"><path d="M2.5 13.5L6.8 9.2L10 12.2L15.5 5.5" stroke="#{hex:06x}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/><path d="M12.2 5.5H15.5V8.8" stroke="#{hex:06x}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
            hex = col >> 8
        ),
        Page::Providers => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="64" height="64" fill="none"><path d="M9 2.5L15 5.8L9 9.1L3 5.8L9 2.5Z" stroke="#{hex:06x}" stroke-width="1.4" stroke-linejoin="round"/><path d="M3 9L9 12.3L15 9M3 12.2L9 15.5L15 12.2" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
            hex = col >> 8
        ),
        Page::Studio => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="64" height="64" fill="none"><path d="M9 2.4L10.9 6.7L15.6 7.1L12 10.2L13.1 14.8L9 12.3L4.9 14.8L6 10.2L2.4 7.1L7.1 6.7L9 2.4Z" stroke="#{hex:06x}" stroke-width="1.4" stroke-linejoin="round"/></svg>"##,
            hex = col >> 8
        ),
        Page::Settings => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="64" height="64" fill="none" stroke="#{hex:06x}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.93 4.93l2.12 2.12M16.95 16.95l2.12 2.12M2 12h3M19 12h3M4.93 19.07l2.12-2.12M16.95 7.05l2.12-2.12"/><circle cx="12" cy="12" r="7"/></svg>"##,
            hex = col >> 8
        ),
    };
    let bg = if active {
        rgb_a(t.accent >> 8, 0.14)
    } else {
        rgb_a(t.text >> 8, 0.04)
    };
    div()
        .size(px(26.))
        .flex_none()
        .rounded(px(7.))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(svg_icon(svg_str, 14.0, 14.0))
}

fn nav_item(
    p: Page,
    active: bool,
    collapsed: bool,
    dnd_dot: bool,
    t: ShellTokens,
    on_action: impl Fn(Action, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let mut row = div()
        .id(gpui::ElementId::Name(format!("nav-{}", p.label()).into()))
        .relative()
        .flex()
        .items_center()
        .when(collapsed, |d| d.justify_center().px_0().py(px(6.)))
        .when(!collapsed, |d| d.gap(px(9.)).px(px(8.)).py(px(6.)))
        .rounded(px(9.))
        .text_size(px(12.5))
        .cursor_pointer()
        .when(active, |d| {
            d.bg(rgb_a(t.text >> 8, 0.075))
                .text_color(c(t.text))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!active, |d| {
            d.text_color(c(t.text_2))
                .hover(move |s| s.bg(rgb_a(t.text >> 8, 0.045)).text_color(c(t.text)))
        })
        .on_click(move |_, w, cx| on_action(Action::Navigate(p), w, cx))
        .child(nav_icon(p, active, t));

    let dot = || {
        div()
            .size(px(6.))
            .rounded_full()
            .bg(rgb(0xf59e0b))
            .shadow(vec![gpui::BoxShadow {
                color: rgb_a(0xf59e0b, 0.65).into(),
                offset: gpui::point(px(0.), px(0.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
            }])
    };

    if !collapsed {
        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_nowrap()
                .child(p.label()),
        );
        if dnd_dot {
            row = row.child(dot().flex_none());
        }
    } else if dnd_dot {
        row = row.child(dot().absolute().top(px(5.)).right(px(9.)));
    }
    row
}
