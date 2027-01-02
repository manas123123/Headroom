use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use async_channel::{Receiver, Sender};
use gpui::{App, AsyncApp, Global};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::WindowsAndMessaging::*,
};

use crate::domain::HotPosition;

use super::{Event, TrayState, placement::corner_target, readout_window::ReadoutWindow};

pub(super) struct HotWatchShared {
    pub(super) hot: Option<(HotPosition, bool, u32)>,
    pub(super) tray_only: bool,
    pub(super) rw_hwnd: isize,
    pub(super) popup_hwnd: isize,
    pub(super) wake_tx: Option<Sender<()>>,
}

#[derive(Clone)]
pub(super) struct HotWatchState(pub(super) Arc<Mutex<HotWatchShared>>);
impl Global for HotWatchState {}

pub(super) fn sync_hot_watch(cx: &App) {
    let Some(shared) = cx.try_global::<HotWatchState>().map(|w| w.0.clone()) else {
        return;
    };
    let s = &cx.global::<TrayState>().0;
    let rw_hwnd = cx
        .try_global::<ReadoutWindow>()
        .map_or(0, |r| r.hwnd as isize);
    let wake_tx = if let Ok(mut guard) = shared.lock() {
        let next_hot = s
            .hot_enabled
            .then_some((s.hot_position, s.second_display, s.delay_ms));
        let changed = guard.hot != next_hot
            || guard.tray_only != s.tray_only
            || guard.rw_hwnd != rw_hwnd;
        guard.hot = next_hot;
        guard.tray_only = s.tray_only;
        guard.rw_hwnd = rw_hwnd;
        if changed { guard.wake_tx.clone() } else { None }
    } else {
        None
    };
    if let Some(tx) = wake_tx {
        let _ = tx.try_send(());
    }
}

pub(super) async fn watch_hot_corner(
    cx: &mut AsyncApp,
    sender: Sender<Event>,
    shared: Arc<Mutex<HotWatchShared>>,
    wake_rx: Receiver<()>,
) {
    let mut configuration = None;
    let mut target = None;
    let mut refresh_at = Instant::now();
    let mut entered = None;
    let mut opened = false;
    let mut last_topmost = Instant::now();
    loop {
        let (next, tray_only, rw_hwnd, popup_hwnd) = match shared.lock() {
            Ok(g) => (g.hot, g.tray_only, g.rw_hwnd as HWND, g.popup_hwnd as HWND),
            Err(_) => return,
        };
        let now = Instant::now();
        let popup_visible = !popup_hwnd.is_null() && unsafe { IsWindowVisible(popup_hwnd) } != 0;
        if !tray_only
            && !popup_visible
            && !rw_hwnd.is_null()
            && now.duration_since(last_topmost) >= Duration::from_millis(2000)
        {
            last_topmost = now;
            if !unsafe { GetWindow(rw_hwnd, GW_HWNDPREV) }.is_null() {
                unsafe {
                    let _ = SetWindowPos(
                        rw_hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }
        }
        if next != configuration {
            configuration = next;
            refresh_at = now;
            entered = None;
            opened = false;
        }
        let mut near_target = false;
        if let Some((pos, secondary, delay)) = next {
            if now >= refresh_at {
                target = corner_target(pos, secondary);
                refresh_at = now + Duration::from_secs(1);
            }
            let mut cursor = POINT::default();
            let got_cursor = unsafe { GetCursorPos(&mut cursor) != 0 };
            if got_cursor
                && let Some(bounds) = target
            {
                let pad = 80;
                near_target = cursor.x >= bounds.left - pad
                    && cursor.x < bounds.right + pad
                    && cursor.y >= bounds.top - pad
                    && cursor.y < bounds.bottom + pad;
            }
            if let Some(bounds) = target.filter(|bounds| {
                got_cursor
                    && cursor.x >= bounds.left
                    && cursor.x < bounds.right
                    && cursor.y >= bounds.top
                    && cursor.y < bounds.bottom
            }) {
                let start = entered.get_or_insert(now);
                if !opened && now.duration_since(*start) >= Duration::from_millis(delay as u64) {
                    if sender.try_send(Event::HotCorner(bounds)).is_err() {
                        return;
                    }
                    opened = true;
                }
            } else {
                entered = None;
                opened = false;
            }
        }
        if next.is_none() && (tray_only || rw_hwnd.is_null()) {
            while wake_rx.try_recv().is_ok() {}
            if wake_rx.recv().await.is_err() {
                return;
            }
            continue;
        }
        let interval = if next.is_some() {
            if near_target { 40 } else { 150 }
        } else {
            2000
        };
        cx.background_executor()
            .timer(Duration::from_millis(interval))
            .await;
    }
}
