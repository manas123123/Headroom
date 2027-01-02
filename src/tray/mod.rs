mod hot_corner;
mod icon;
pub mod os_integration;
mod pacer;
mod placement;
mod popup_window;
mod readout_window;
mod window_ops;

pub use pacer::{install_frame_pacer, mark_drag_active_ms, mark_ui_active_ms};
pub use window_ops::{
    TopResizeEdge, begin_top_resize, begin_window_drag, enable_window_backdrop,
    is_window_hidden_or_minimized, open_external_url, set_window_icon, toggle_maximize,
};

use std::{
    error::Error,
    io,
    mem::size_of,
    ptr::{null, null_mut},
    sync::{Arc, Mutex},
};

use async_channel::Sender;
use gpui::{
    App, AppContext, Bounds, Global, TitlebarOptions, WindowBounds, WindowHandle, WindowOptions,
    px, size,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
    UI::WindowsAndMessaging::*,
};
use windows_sys::w;

use crate::{
    backend::{BackendEvent, BackendHandle, PollerConfig},
    domain::{
        AlertDnd, AlertResetScope, ConnectionState, Page, PopupMode, ProviderSnapshot, QuotaWindow,
    },
    providers::registry,
    state::{Action, AppState, ToastMessage, reduce},
    storage::{
        DbHandle, history_repo::latest_for_provider, settings_repo::load_settings,
    },
    ui::HeadroomApp,
};

use hot_corner::{HotWatchShared, HotWatchState, sync_hot_watch, watch_hot_corner};
use icon::{OPEN_ITEM, QUIT_ITEM, SETTINGS_ITEM, TRAY_CLASS, Tray};
use pacer::install_hwnd_frame_pacer;
use placement::{corner_target, fillet_insets};
use popup_window::{
    PopupAnim, PopupWindow, create_popup, hide_popup_animated, popup_dimensions, show_popup,
};
use readout_window::{ReadoutWindow, create_readout_window};
use window_ops::{enable_hwnd_backdrop, native_handle};

pub(super) struct TrayState(pub(super) AppState);
impl Global for TrayState {}

pub(super) struct FullWindow(pub(super) WindowHandle<HeadroomApp>);
impl Global for FullWindow {}

pub(super) struct TrayEvents(pub(super) Sender<Event>);
impl Global for TrayEvents {}

pub(super) struct BackendGlobal(pub(super) BackendHandle);
impl Global for BackendGlobal {}

const HOVER_DELAY_MS: u64 = 220;

pub(super) enum Event {
    Activate(POINT),
    ShowTray(RECT, HWND),
    HotCorner(RECT),
    ShowDesktopNotch,
    ShowDesktopFloat,
    Open(Page),
    Menu(POINT),
    ExplorerStarted,
    Quit,
}

fn show_error(error: &dyn Error) {
    let message: Vec<_> = error.to_string().encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            null_mut(),
            message.as_ptr(),
            w!("Headroom"),
            MB_OK | MB_ICONERROR,
        )
    };
}

pub fn open_full_window(page: Page, cx: &mut App) -> gpui::Result<()> {
    if let Some(handle) = cx.try_global::<FullWindow>().map(|window| window.0)
        && let Ok(result) = handle.update(cx, |view, window, cx| {
            view.state.page = page;
            view.state.notice = None;
            let synced = cx.global::<TrayState>().0.clone();
            view.state.ins_selected = synced.ins_selected;
            view.state.ins_window = synced.ins_window;
            let hwnd = native_handle(window)?;
            unsafe {
                ShowWindowAsync(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            mark_ui_active_ms(220);
            cx.notify();
            Ok::<_, io::Error>(())
        })
    {
        return Ok(result?);
    }

    let initial_state = {
        let mut s = cx.global::<TrayState>().0.clone();
        s.page = page;
        s
    };
    let events = cx.try_global::<TrayEvents>().map(|e| e.0.clone());

    let bounds = Bounds::centered(None, size(px(1280.), px(920.)), cx);
    let window = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(1280.), px(920.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Headroom".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        },
        |window, cx| {
            window.set_window_title("Headroom");
            set_window_icon(window);
            let events_quit = events.clone();
            let events_pop = events.clone();
            let hwnd_opt = native_handle(window).ok();
            cx.new(|cx| {
                let mut app = HeadroomApp::new(initial_state, cx);
                app.on_sync_tray = Some(Box::new(|next_state, cx| {
                    cx.set_global(TrayState(next_state.clone()));
                    if let Some(bg) = cx.try_global::<BackendGlobal>() {
                        bg.0.save_settings(next_state.to_persisted_settings());
                        bg.0.update_config(
                            next_state.enabled_order.clone(),
                            next_state.refresh_sec,
                            next_state.retention_days,
                            next_state.record_history,
                        );
                    }
                    sync_hot_watch(cx);
                }));
                app.on_desktop_popup = Some(Box::new(move |mode, _| {
                    if let Some(tx) = &events_pop {
                        let ev = match mode {
                            PopupMode::Notch => Event::ShowDesktopNotch,
                            PopupMode::Tray => Event::ShowDesktopFloat,
                        };
                        let _ = tx.try_send(ev);
                    }
                }));
                app.on_hide_or_quit = Some(Box::new(move |quit, cx| {
                    if quit {
                        if let Some(tx) = &events_quit {
                            let _ = tx.try_send(Event::Quit);
                        } else {
                            cx.quit();
                        }
                    } else if let Some(hwnd) = hwnd_opt {
                        unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
                    }
                }));
                app
            })
        },
    )?;
    let hwnd = window.update(cx, |_, window, _| native_handle(window))??;
    install_hwnd_frame_pacer(hwnd, false);
    enable_hwnd_backdrop(hwnd);
    cx.set_global(FullWindow(window));
    unsafe {
        ShowWindowAsync(hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

pub fn run(cx: &mut App) {
    if !unsafe { FindWindowW(TRAY_CLASS, null()) }.is_null() {
        cx.quit();
        return;
    }
    let mut initial_state = AppState::new();
    let mut show_onboarding = true;
    if let Ok(db) = DbHandle::open_default() {
        if let Ok(Some(saved)) = load_settings(&db) {
            initial_state.apply_persisted_settings(&saved);
            show_onboarding = !saved.onboarding_completed;
        }
        // Hydrate latest persisted snapshots for instant first-frame display.
        for &pid in &initial_state.enabled_order.clone() {
            let w0 = latest_for_provider(&db, pid.0, 0).ok().flatten();
            let w1 = latest_for_provider(&db, pid.0, 1).ok().flatten();
            if w0.is_some() || w1.is_some() {
                let captured_at = w0
                    .as_ref()
                    .or(w1.as_ref())
                    .map_or(0, |r| r.captured_at);
                let to_win = |r: Option<crate::storage::history_repo::SnapshotRow>| QuotaWindow {
                    remaining: r.as_ref().and_then(|x| x.remaining),
                    reset: None,
                    clock: None,
                    reset_at: r.as_ref().and_then(|x| x.reset_at),
                    elapsed: 0,
                    unused: false,
                };
                let credits = w0.as_ref().and_then(|x| x.credits);
                if let Some(slot) = initial_state.live_snapshots.get_mut(pid.0) {
                    *slot = Some(ProviderSnapshot {
                        provider_id: pid,
                        captured_at,
                        connection: ConnectionState::Ready,
                        windows: [to_win(w0), to_win(w1)],
                        credits,
                        resets_avail: None,
                    });
                }
            }
        }
    }
    if show_onboarding {
        initial_state.onboarding_open = true;
        initial_state.onboarding_detected = crate::auth::cli_probe::scan_all();
    }
    let poller_cfg = PollerConfig {
        enabled_order: initial_state.enabled_order.clone(),
        refresh_sec: initial_state.refresh_sec,
        retention_days: initial_state.retention_days,
        record_history: initial_state.record_history,
    };
    let backend = BackendHandle::spawn(poller_cfg);
    let backend_rx = backend.event_rx.clone();
    cx.set_global(BackendGlobal(backend));
    cx.set_global(TrayState(initial_state));
    cx.spawn(async move |cx| {
        while let Ok(ev) = backend_rx.recv().await {
            let _ = cx.update(|cx| match ev {
                BackendEvent::Snapshot(snap) => {
                    let mut next = cx.global::<TrayState>().0.clone();
                    let _ = reduce(&mut next, Action::ApplyLiveSnapshot(snap));
                    cx.set_global(TrayState(next));
                    crate::ui::pages::overview::clear_cache();
                    crate::ui::pages::insights::clear_cache();
                    if let Some(win) = cx.try_global::<FullWindow>().map(|w| w.0) {
                        let _ = win.update(cx, |view, _, cx| {
                            let _ = reduce(&mut view.state, Action::ApplyLiveSnapshot(snap));
                            cx.notify();
                        });
                    }
                }
                BackendEvent::ResetDetected {
                    provider_id,
                    window_idx,
                } => {
                    let s = &cx.global::<TrayState>().0;
                    if !s.alert_enabled || s.alert_dnd != AlertDnd::Off {
                        return;
                    }
                    let ov = s
                        .alert_overrides
                        .get(provider_id.0)
                        .and_then(|x| *x);
                    if ov.is_some_and(|o| o.muted) {
                        return;
                    }
                    let reset_on = ov.map_or(s.alert_reset, |o| o.reset_on);
                    let scope = ov.map_or(s.alert_reset_scope, |o| o.reset_scope);
                    let matches_scope = matches!(
                        (scope, window_idx),
                        (AlertResetScope::Both, _)
                            | (AlertResetScope::FiveHour, 0)
                            | (AlertResetScope::Weekly, 1)
                    );
                    if !reset_on || !matches_scope {
                        return;
                    }
                    let win_lbl = if window_idx == 0 { "5h" } else { "Weekly" };
                    let toast = ToastMessage {
                        title: format!("{} quota reset", registry::get(provider_id).meta.short),
                        body: format!("{win_lbl} window is back at 100%."),
                    };
                    if let Some(win) = cx.try_global::<FullWindow>().map(|w| w.0) {
                        let _ = win.update(cx, |view, _, cx| {
                            view.state.toast = Some(toast);
                            cx.notify();
                        });
                    }
                }
                BackendEvent::HistoryCleared => {
                    let mut next = cx.global::<TrayState>().0.clone();
                    next.history_cleared = true;
                    cx.set_global(TrayState(next));
                    if let Some(win) = cx.try_global::<FullWindow>().map(|w| w.0) {
                        let _ = win.update(cx, |view, _, cx| {
                            view.state.history_cleared = true;
                            cx.notify();
                        });
                    }
                }
            });
        }
    })
    .detach();
    cx.set_global(PopupAnim::default());
    let (wake_tx, wake_rx) = async_channel::bounded::<()>(1);
    let watch_shared = Arc::new(Mutex::new(HotWatchShared {
        hot: None,
        tray_only: false,
        rw_hwnd: 0,
        popup_hwnd: 0,
        wake_tx: Some(wake_tx),
    }));
    cx.set_global(HotWatchState(watch_shared.clone()));
    sync_hot_watch(cx);
    let (mut tray, events) = match Tray::new() {
        Ok(tray) => tray,
        Err(error) => {
            show_error(&error);
            cx.quit();
            return;
        }
    };
    cx.set_global(TrayEvents(tray.callbacks.events.clone()));
    let hot_corner = cx.spawn({
        let sender = tray.callbacks.events.clone();
        async move |cx| watch_hot_corner(cx, sender, watch_shared, wake_rx).await
    });
    cx.spawn(async move |cx| {
        let _ = create_readout_window(cx);
        let mut popup: Option<HWND> = None;
        let mut pointer_tracking = None;
        let mut hover_pending = None;
        let event_tx = tray.callbacks.events.clone();
        while let Ok(event) = events.recv().await {
            match event {
                Event::Activate(point) => {
                    let hover_open = cx
                        .update(|cx| cx.global::<TrayState>().0.hover_open)
                        .unwrap_or(true);
                    if !hover_open {
                        continue;
                    }
                    if let Some(window) = popup
                        && unsafe { IsWindowVisible(window) } != 0
                    {
                        continue;
                    }
                    let anchor = tray.icon_rect(point);
                    let icon_surface = unsafe {
                        WindowFromPoint(POINT {
                            x: anchor.left + (anchor.right - anchor.left) / 2,
                            y: anchor.top + (anchor.bottom - anchor.top) / 2,
                        })
                    };
                    let tx = event_tx.clone();
                    hover_pending = Some(cx.spawn(async move |cx| {
                        let start = std::time::Instant::now();
                        let delay = std::time::Duration::from_millis(HOVER_DELAY_MS);
                        loop {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(40))
                                .await;
                            let mut cursor = POINT::default();
                            if unsafe { GetCursorPos(&mut cursor) } == 0 {
                                return;
                            }
                            let inside = cursor.x >= anchor.left
                                && cursor.x < anchor.right
                                && cursor.y >= anchor.top
                                && cursor.y < anchor.bottom;
                            if !inside || unsafe { WindowFromPoint(cursor) } != icon_surface {
                                return;
                            }
                            if start.elapsed() >= delay {
                                let _ = tx.try_send(Event::ShowTray(anchor, icon_surface));
                                return;
                            }
                        }
                    }));
                }
                Event::ShowTray(_, _)
                | Event::HotCorner(_)
                | Event::ShowDesktopNotch
                | Event::ShowDesktopFloat => {
                    hover_pending = None;
                    if matches!(event, Event::ShowDesktopFloat)
                        && let Some(window) = popup
                        && unsafe { IsWindowVisible(window) } != 0
                    {
                        let _ = cx.update(|cx| hide_popup_animated(window, cx));
                        continue;
                    }
                    let (anchor, from_corner, from_button, icon_surface) = match event {
                        Event::ShowTray(bounds, surface) => (bounds, false, false, surface),
                        Event::HotCorner(bounds) => (bounds, true, false, unsafe {
                            WindowFromPoint(POINT {
                                x: bounds.left + (bounds.right - bounds.left) / 2,
                                y: bounds.top + (bounds.bottom - bounds.top) / 2,
                            })
                        }),
                        Event::ShowDesktopNotch => {
                            let bounds = cx
                                .update(|cx| {
                                    let s = &cx.global::<TrayState>().0;
                                    corner_target(s.hot_position, s.second_display)
                                        .or_else(|| corner_target(s.hot_position, false))
                                        .unwrap_or_default()
                                })
                                .unwrap_or_default();
                            (bounds, true, true, null_mut())
                        }
                        Event::ShowDesktopFloat => {
                            let rw_rect = cx
                                .update(|cx| {
                                    if cx.global::<TrayState>().0.tray_only {
                                        return None;
                                    }
                                    cx.try_global::<ReadoutWindow>().and_then(|rw| {
                                        let mut rect = RECT::default();
                                        (unsafe { GetWindowRect(rw.hwnd, &mut rect) } != 0)
                                            .then_some(rect)
                                    })
                                })
                                .ok()
                                .flatten();
                            let bounds = if let Some(rect) = rw_rect {
                                rect
                            } else {
                                let icon_r = tray.icon_rect(POINT { x: 0, y: 0 });
                                if icon_r.right - icon_r.left > 1
                                    || icon_r.left != 0
                                    || icon_r.top != 0
                                {
                                    icon_r
                                } else {
                                    let mon = unsafe {
                                        MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
                                    };
                                    let mut info = MONITORINFO {
                                        cbSize: size_of::<MONITORINFO>() as u32,
                                        ..Default::default()
                                    };
                                    if !mon.is_null()
                                        && unsafe { GetMonitorInfoW(mon, &mut info) } != 0
                                    {
                                        RECT {
                                            left: info.rcWork.right - 1,
                                            top: info.rcWork.bottom,
                                            right: info.rcWork.right,
                                            bottom: info.rcWork.bottom + 1,
                                        }
                                    } else {
                                        icon_r
                                    }
                                }
                            };
                            (bounds, false, true, null_mut())
                        }
                        _ => unreachable!(),
                    };
                    if popup.is_none() {
                        match create_popup(cx) {
                            Ok(window) => popup = Some(window),
                            Err(error) => {
                                show_error(error.as_ref());
                                continue;
                            }
                        }
                    }
                    if let Some(window) = popup
                        && (unsafe { IsWindowVisible(window) } == 0 || from_button)
                    {
                        let Ok((width, height, corner_pos)) = cx.update(|cx| {
                            let mut s = cx.global::<TrayState>().0.clone();
                            let cp = if from_corner {
                                s.popup_mode = PopupMode::Notch;
                                s.popup_anchor = s.hot_position;
                                Some(s.hot_position)
                            } else {
                                s.popup_mode = PopupMode::Tray;
                                None
                            };
                            let dims = popup_dimensions(&s);
                            let (fl, ft, fr, fb) = cp.map_or((0., 0., 0., 0.), fillet_insets);
                            let next_seq = cx
                                .try_global::<PopupAnim>()
                                .map_or(1, |a| a.seq.wrapping_add(1));
                            cx.set_global(PopupAnim {
                                seq: next_seq,
                                closing: false,
                                target_w: dims.0,
                                target_h: dims.1,
                            });
                            cx.set_global(TrayState(s));
                            (dims.0 + fl + fr, dims.1 + ft + fb, cp)
                        }) else {
                            break;
                        };
                        let _ = cx.update(|cx| {
                            if let Some(pop) = cx.try_global::<PopupWindow>().map(|p| p.0) {
                                let _ = pop.update(cx, |_, win, cx| {
                                    win.resize(size(px(width), px(height)));
                                    cx.notify();
                                });
                            }
                        });
                        if let Err(error) = show_popup(window, anchor, corner_pos, width, height) {
                            show_error(&error);
                            continue;
                        }
                        pointer_tracking = Some(cx.spawn(async move |cx| {
                            let mut outside_ticks = 0;
                            let mut waiting_entry = from_button;
                            while unsafe { IsWindowVisible(window) } != 0 {
                                cx.background_executor()
                                    .timer(std::time::Duration::from_millis(75))
                                    .await;
                                let pinned = cx
                                    .update(|cx| cx.global::<TrayState>().0.popup_pinned)
                                    .unwrap_or(false);
                                if pinned {
                                    outside_ticks = 0;
                                    waiting_entry = false;
                                    continue;
                                }
                                let mut cursor = POINT::default();
                                let mut bounds = RECT::default();
                                if unsafe {
                                    GetCursorPos(&mut cursor) == 0
                                        || GetWindowRect(window, &mut bounds) == 0
                                } {
                                    break;
                                }
                                let contains = |rect: RECT| {
                                    cursor.x >= rect.left
                                        && cursor.x < rect.right
                                        && cursor.y >= rect.top
                                        && cursor.y < rect.bottom
                                };
                                let over_icon = !icon_surface.is_null()
                                    && contains(anchor)
                                    && (from_corner
                                        || unsafe { WindowFromPoint(cursor) } == icon_surface);
                                if over_icon || contains(bounds) {
                                    outside_ticks = 0;
                                    waiting_entry = false;
                                    let _ = cx.update(|cx| {
                                        let cur = cx
                                            .try_global::<PopupAnim>()
                                            .copied()
                                            .unwrap_or_default();
                                        if cur.closing {
                                            cx.set_global(PopupAnim {
                                                seq: cur.seq.wrapping_add(1),
                                                closing: false,
                                                target_w: cur.target_w,
                                                target_h: cur.target_h,
                                            });
                                            if let Some(pop) =
                                                cx.try_global::<PopupWindow>().map(|p| p.0)
                                            {
                                                let _ = pop.update(cx, |_, _, cx| cx.notify());
                                            }
                                        }
                                    });
                                } else {
                                    outside_ticks += 1;
                                    let limit = if waiting_entry { 40 } else { 5 };
                                    if outside_ticks >= limit {
                                        let _ = cx.update(|cx| {
                                            hide_popup_animated(window, cx);
                                        });
                                    }
                                }
                            }
                        }));
                    }
                }
                Event::Menu(point) => {
                    hover_pending = None;
                    if let Some(window) = popup {
                        unsafe { ShowWindowAsync(window, SW_HIDE) };
                    }
                    let selected = tray.show_menu(point) as usize;
                    if selected == QUIT_ITEM {
                        break;
                    }
                    if selected == SETTINGS_ITEM || selected == OPEN_ITEM {
                        let target = if selected == SETTINGS_ITEM {
                            Page::Settings
                        } else {
                            Page::Overview
                        };
                        let _ = tray.callbacks.events.try_send(Event::Open(target));
                    }
                }
                Event::Open(page) => {
                    hover_pending = None;
                    if let Some(window) = popup {
                        unsafe { ShowWindowAsync(window, SW_HIDE) };
                    } else {
                        match create_popup(cx) {
                            Ok(window) => popup = Some(window),
                            Err(error) => {
                                show_error(error.as_ref());
                                continue;
                            }
                        }
                    }
                    if let Ok(Err(error)) = cx.update(|cx| open_full_window(page, cx)) {
                        show_error(error.as_ref());
                    }
                }
                Event::ExplorerStarted => {
                    tray.registered = false;
                    if let Err(error) = tray.register() {
                        show_error(&error);
                        break;
                    }
                }
                Event::Quit => {
                    hover_pending = None;
                    break;
                }
            }
        }
        drop(hover_pending);
        drop(pointer_tracking);
        drop(hot_corner);
        if let Some(window) = popup {
            unsafe { ShowWindow(window, SW_HIDE) };
        }
        drop(tray);
        let _ = cx.update(|cx| cx.quit());
    })
    .detach();
}
