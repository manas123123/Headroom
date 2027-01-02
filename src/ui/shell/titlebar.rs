use crate::{
    design::{ShellTokens, c},
    state::Action,
};
use gpui::{AnyElement, Window, div, prelude::*, px, rgb};

pub(super) fn render_titlebar(
    window: &Window,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_close = on_action.clone();
    div()
        .h(px(40.))
        .flex_none()
        .flex()
        .items_center()
        .child(
            div()
                .flex_1()
                .h_full()
                .when(!window.is_maximized(), |d| d.pt(px(6.)))
                .child({
                    let d = div()
                        .id("drag-titlebar")
                        .size_full()
                        .window_control_area(gpui::WindowControlArea::Drag);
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
                }),
        )
        .child(
            div()
                .flex()
                .h_full()
                .child(
                    div()
                        .id("cap-min")
                        .w(px(44.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .text_color(c(t.text_2))
                        .cursor_pointer()
                        .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                        .on_click(move |_, w, _| w.minimize_window())
                        .child("─"),
                )
                .child(
                    div()
                        .id("cap-max")
                        .w(px(44.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.))
                        .text_color(c(t.text_2))
                        .cursor_pointer()
                        .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                        .on_click(move |_, w, _| {
                            #[cfg(windows)]
                            crate::tray::toggle_maximize(w);
                            #[cfg(not(windows))]
                            w.zoom_window();
                        })
                        .child(
                            div()
                                .size(px(10.))
                                .border_1()
                                .border_color(c(t.text_2))
                                .rounded(px(1.)),
                        ),
                )
                .child(
                    div()
                        .id("cap-close")
                        .w(px(44.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .text_color(c(t.text_2))
                        .cursor_pointer()
                        .hover(move |s| s.bg(c(t.danger_bg)).text_color(rgb(0xffffff)))
                        .on_click(move |_, w, cx| {
                            on_close(Action::Relaunch, w, cx);
                        })
                        .child("✕"),
                ),
        )
        .into_any_element()
}

pub(super) fn render_top_resize_handles(window: &Window) -> Option<AnyElement> {
    #[cfg(windows)]
    if !window.is_maximized() {
        use crate::tray::{TopResizeEdge, begin_top_resize};
        return Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(6.))
                .flex()
                .child(
                    div()
                        .id("resize-tl")
                        .w(px(12.))
                        .h_full()
                        .cursor(gpui::CursorStyle::ResizeUpLeftDownRight)
                        .on_mouse_down(gpui::MouseButton::Left, |_, w, cx| {
                            cx.stop_propagation();
                            begin_top_resize(w, TopResizeEdge::TopLeft);
                        }),
                )
                .child(
                    div()
                        .id("resize-t")
                        .flex_1()
                        .h_full()
                        .cursor(gpui::CursorStyle::ResizeUpDown)
                        .on_mouse_down(gpui::MouseButton::Left, |_, w, cx| {
                            cx.stop_propagation();
                            begin_top_resize(w, TopResizeEdge::Top);
                        }),
                )
                .child(
                    div()
                        .id("resize-tr")
                        .w(px(12.))
                        .h_full()
                        .cursor(gpui::CursorStyle::ResizeUpRightDownLeft)
                        .on_mouse_down(gpui::MouseButton::Left, |_, w, cx| {
                            cx.stop_propagation();
                            begin_top_resize(w, TopResizeEdge::TopRight);
                        }),
                )
                .into_any_element(),
        );
    }
    #[cfg(not(windows))]
    let _ = window;
    None
}
