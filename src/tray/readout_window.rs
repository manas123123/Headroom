use std::{error::Error, mem::size_of};

use gpui::{
    App, AsyncApp, Bounds, Context, Global, Render, Window, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, point, prelude::*, px, rgb, size,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::*,
    },
};

use crate::{
    design::FONT_UI,
    domain::{ProviderId, ReadoutId, ThemeId},
    state::AppState,
    surfaces::readout::render_readout,
};

use super::{
    Event, TrayEvents, TrayState,
    hot_corner::sync_hot_watch,
    pacer::{install_hwnd_frame_pacer, mark_ui_active},
    window_ops::{disable_dwm_popup_border, native_handle},
};

#[derive(Clone, PartialEq, Eq)]
struct ReadoutKey {
    tray_only: bool,
    readout: ReadoutId,
    theme_id: ThemeId,
    custom_theme: (u32, u32, u32, u32, u32),
    show_used: bool,
    alert_threshold: u8,
    enabled_order: Vec<ProviderId>,
}

impl ReadoutKey {
    fn from_state(s: &AppState) -> Self {
        let ct = &s.custom_theme;
        Self {
            tray_only: s.tray_only,
            readout: s.readout,
            theme_id: s.theme_id,
            custom_theme: (ct.bg, ct.card, ct.accent, ct.text, ct.alert),
            show_used: s.show_used,
            alert_threshold: s.alert_threshold,
            enabled_order: s.enabled_order.clone(),
        }
    }
}

pub(super) struct ReadoutWindow {
    handle: WindowHandle<TaskbarReadout>,
    pub(super) hwnd: HWND,
    last_key: Option<ReadoutKey>,
    last_rect: Option<(i32, i32, i32, i32, bool)>,
    last_logical: Option<(f32, f32)>,
}
impl Global for ReadoutWindow {}

struct TaskbarReadout;

impl TaskbarReadout {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.observe_global::<TrayState>(|_, cx| {
            let key = ReadoutKey::from_state(&cx.global::<TrayState>().0);
            let unchanged = cx
                .try_global::<ReadoutWindow>()
                .is_some_and(|rw| rw.last_key.as_ref() == Some(&key));
            if unchanged {
                return;
            }
            if let Some(rw) = cx.try_global::<ReadoutWindow>() {
                let (handle, hwnd, last_rect, last_logical) =
                    (rw.handle, rw.hwnd, rw.last_rect, rw.last_logical);
                cx.set_global(ReadoutWindow {
                    handle,
                    hwnd,
                    last_key: Some(key),
                    last_rect,
                    last_logical,
                });
            }
            sync_readout_window(cx);
            cx.notify();
        })
        .detach();
        Self
    }
}

impl Render for TaskbarReadout {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if cx.global::<TrayState>().0.tray_only {
            return gpui::div().into_any_element();
        }
        let state = cx.global::<TrayState>().0.clone();
        let theme = state.active_theme();
        let events = cx.try_global::<TrayEvents>().map(|e| e.0.clone());
        let hwnd = cx.try_global::<ReadoutWindow>().map(|r| r.hwnd);
        gpui::div()
            .id("taskbar-readout-pill")
            .size_full()
            .flex()
            .items_center()
            .justify_start()
            .px(px(6.))
            .text_color(rgb(theme.text))
            .font_family(FONT_UI)
            .cursor_pointer()
            .on_click(move |_, _, _| {
                if let (Some(tx), Some(rw_hwnd)) = (&events, hwnd) {
                    let mut rect = RECT::default();
                    if unsafe { GetWindowRect(rw_hwnd, &mut rect) } != 0 {
                        let _ = tx.try_send(Event::ShowTray(rect, rw_hwnd));
                    }
                }
            })
            .child(render_readout(&state, state.readout, false))
            .into_any_element()
    }
}

fn readout_size(state: &AppState) -> (f32, f32) {
    let total = state.active_providers().len();
    let max_vis = if state.readout.is_logo_style() { 3 } else { 2 };
    let n = total.clamp(1, max_vis) as f32;
    let overflow_w = if total > max_vis { 32. } else { 0. };
    let w = if state.readout.is_logo_style() {
        28. + n * 68. + overflow_w
    } else if state.readout == ReadoutId::Numbers {
        28. + n * 56. + overflow_w
    } else {
        28. + n * 38. + overflow_w
    };
    (w.max(64.), 32.)
}

fn sync_readout_window(cx: &mut App) {
    let state = cx.global::<TrayState>().0.clone();
    let Some((handle, hwnd, last_key, last_rect, last_logical)) =
        cx.try_global::<ReadoutWindow>().map(|r| {
            (
                r.handle,
                r.hwnd,
                r.last_key.clone(),
                r.last_rect,
                r.last_logical,
            )
        })
    else {
        return;
    };
    if state.tray_only {
        if last_rect.is_some_and(|r| r.4) || last_rect.is_none() {
            unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
            cx.set_global(ReadoutWindow {
                handle,
                hwnd,
                last_key,
                last_rect: Some((0, 0, 0, 0, false)),
                last_logical,
            });
        }
        return;
    }
    let (w, h) = readout_size(&state);
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if monitor.is_null() || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return;
    }
    let (mut dpi_x, mut dpi_y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    let scale = if dpi_x > 0 { dpi_x as f32 / 96. } else { 1. };
    let pw = (w * scale).round() as i32;
    let ph = (h * scale).round() as i32;
    let screen = info.rcMonitor;
    let work = info.rcWork;
    let tb_h = screen.bottom - work.bottom;
    let top = if tb_h >= ph {
        work.bottom + (tb_h - ph) / 2
    } else {
        screen.bottom - ph - (8. * scale).round() as i32
    };
    let left = work.left + (12. * scale).round() as i32;
    let next_rect = (left, top, pw, ph, true);
    if last_rect != Some(next_rect) {
        mark_ui_active();
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                left,
                top,
                pw,
                ph,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    let need_resize = last_logical != Some((w, h));
    cx.set_global(ReadoutWindow {
        handle,
        hwnd,
        last_key,
        last_rect: Some(next_rect),
        last_logical: Some((w, h)),
    });
    if need_resize {
        cx.spawn(async move |cx| {
            let _ = cx.update(|cx| {
                let _ = handle.update(cx, |_, win, _| {
                    win.resize(size(px(w), px(h)));
                });
            });
        })
        .detach();
    }
}

pub(super) fn create_readout_window(cx: &mut AsyncApp) -> Result<(), Box<dyn Error>> {
    let handle = cx.update(|cx| {
        let (w, h) = readout_size(&cx.global::<TrayState>().0);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(0.), px(0.)),
                    size: size(px(w), px(h)),
                })),
                window_background: gpui::WindowBackgroundAppearance::Opaque,
                titlebar: None,
                show: false,
                focus: false,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Headroom Readout");
                cx.new(TaskbarReadout::new)
            },
        )
    })??;
    let hwnd = handle.update(cx, |_, window, _| native_handle(window))??;
    disable_dwm_popup_border(hwnd);
    install_hwnd_frame_pacer(hwnd, true);
    let _ = cx.update(|cx| {
        let key = ReadoutKey::from_state(&cx.global::<TrayState>().0);
        cx.set_global(ReadoutWindow {
            handle,
            hwnd,
            last_key: Some(key),
            last_rect: None,
            last_logical: None,
        });
        sync_readout_window(cx);
        sync_hot_watch(cx);
    });
    Ok(())
}
