use std::{
    collections::HashMap,
    ptr::null,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use gpui::Window;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::ValidateRect,
    UI::WindowsAndMessaging::*,
};

use super::window_ops::native_handle;

struct PacerEntry {
    orig_proc: WNDPROC,
    last_paint_ms: u64,
    active_until_ms: u64,
    hover_until_ms: u64,
    last_mouse_lparam: LPARAM,
    last_size_lparam: LPARAM,
    in_size_move: bool,
    size_changed_in_loop: bool,
    client_pixels: u32,
    is_readout: bool,
}

static PACER_EPOCH: OnceLock<Instant> = OnceLock::new();
static UI_ACTIVE_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static DRAG_ACTIVE_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static PACER_MAP: OnceLock<Mutex<HashMap<isize, PacerEntry>>> = OnceLock::new();

fn pacer_now_ms() -> u64 {
    PACER_EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn pacer_map() -> &'static Mutex<HashMap<isize, PacerEntry>> {
    PACER_MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn mark_ui_active_ms(duration_ms: u64) {
    let until = pacer_now_ms().saturating_add(duration_ms);
    UI_ACTIVE_UNTIL_MS.fetch_max(until, Ordering::Relaxed);
}

pub fn mark_drag_active_ms(duration_ms: u64) {
    let until = pacer_now_ms().saturating_add(duration_ms);
    DRAG_ACTIVE_UNTIL_MS.fetch_max(until, Ordering::Relaxed);
}

pub fn mark_ui_active() {
    mark_ui_active_ms(80);
}

pub fn install_frame_pacer(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        install_hwnd_frame_pacer(hwnd, false);
    }
}

pub(super) fn install_hwnd_frame_pacer(hwnd: HWND, is_readout: bool) {
    let key = hwnd as isize;
    if let Ok(guard) = pacer_map().lock()
        && guard.contains_key(&key)
    {
        return;
    }
    let prev = unsafe {
        SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            frame_pacer_proc as *const () as usize as isize,
        )
    };
    if prev == 0 {
        return;
    }
    let orig_proc: WNDPROC = unsafe { std::mem::transmute::<isize, WNDPROC>(prev) };
    let mut rc = RECT::default();
    let initial_pixels = if unsafe { GetClientRect(hwnd, &mut rc) } != 0 {
        ((rc.right - rc.left).max(0) as u32).saturating_mul((rc.bottom - rc.top).max(0) as u32)
    } else {
        0
    };
    if let Ok(mut guard) = pacer_map().lock() {
        guard.insert(
            key,
            PacerEntry {
                orig_proc,
                last_paint_ms: 0,
                active_until_ms: pacer_now_ms().saturating_add(220),
                hover_until_ms: 0,
                last_mouse_lparam: -1,
                last_size_lparam: -1,
                in_size_move: false,
                size_changed_in_loop: false,
                client_pixels: initial_pixels,
                is_readout,
            },
        );
    }
}

unsafe extern "system" fn frame_pacer_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_GPUI_FORCE_UPDATE_WINDOW: u32 = WM_USER + 5;
    const WM_MOUSELEAVE: u32 = 0x02A3;
    const WM_TIMER_MSG: u32 = 0x0113;
    const SIZE_MOVE_LOOP_TIMER_ID: usize = 1;
    const MK_LBUTTON_FLAG: usize = 0x0001;
    let key = hwnd as isize;
    let now = pacer_now_ms();

    if msg == WM_NCDESTROY {
        let removed = pacer_map().lock().ok().and_then(|mut m| m.remove(&key));
        if let Some(entry) = removed
            && entry.orig_proc.is_some()
        {
            unsafe {
                if let Some(orig) = entry.orig_proc {
                    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig as *const () as usize as isize);
                }
                return CallWindowProcW(entry.orig_proc, hwnd, msg, wparam, lparam);
            }
        }
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    let (orig_proc, drop_paint, drop_msg) = {
        let Ok(mut guard) = pacer_map().lock() else {
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        };
        let Some(entry) = guard.get_mut(&key) else {
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        };
        let orig = entry.orig_proc;
        let mut drop_paint = false;
        let mut drop_msg = false;
        match msg {
            WM_MOUSEMOVE | WM_NCMOUSEMOVE => {
                if lparam != entry.last_mouse_lparam {
                    entry.last_mouse_lparam = lparam;
                    if msg == WM_MOUSEMOVE && (wparam & MK_LBUTTON_FLAG) != 0 {
                        // Sliders paint on value changes; card drags opt in via mark_drag_active_ms.
                    } else {
                        entry.hover_until_ms = entry.hover_until_ms.max(now.saturating_add(36));
                    }
                }
            }
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
                entry.hover_until_ms = entry.hover_until_ms.max(now.saturating_add(50));
                entry.last_paint_ms = 0;
            }
            WM_LBUTTONUP => {
                DRAG_ACTIVE_UNTIL_MS.store(0, Ordering::Relaxed);
                entry.last_paint_ms = 0;
                entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(80));
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP
            | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_KEYDOWN | WM_KEYUP | WM_CHAR => {
                entry.last_paint_ms = 0;
                entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(80));
            }
            WM_ENTERSIZEMOVE => {
                entry.in_size_move = true;
                entry.size_changed_in_loop = false;
            }
            WM_EXITSIZEMOVE => {
                entry.in_size_move = false;
                entry.size_changed_in_loop = false;
                entry.last_paint_ms = 0;
                entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(60));
            }
            WM_MOVE => {}
            WM_SIZE => {
                let w = (lparam & 0xFFFF) as u32;
                let h = ((lparam >> 16) & 0xFFFF) as u32;
                entry.client_pixels = w.saturating_mul(h);
                if lparam != entry.last_size_lparam {
                    entry.last_size_lparam = lparam;
                    if entry.in_size_move {
                        entry.size_changed_in_loop = true;
                    }
                    entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(60));
                }
            }
            WM_TIMER_MSG if wparam == SIZE_MOVE_LOOP_TIMER_ID => {
                if entry.in_size_move && !entry.size_changed_in_loop {
                    drop_msg = true;
                } else if entry.in_size_move && entry.size_changed_in_loop {
                    if now.saturating_sub(entry.last_paint_ms) < 33 {
                        drop_msg = true;
                    } else {
                        entry.last_paint_ms = now;
                    }
                }
            }
            WM_GPUI_FORCE_UPDATE_WINDOW => {
                if entry.in_size_move && !entry.size_changed_in_loop {
                    drop_msg = true;
                } else {
                    entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(100));
                }
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_ACTIVATE | WM_SETFOCUS | WM_KILLFOCUS
            | WM_SHOWWINDOW | WM_DPICHANGED => {
                entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(220));
            }
            WM_PAINT => {
                if unsafe { IsWindowVisible(hwnd) } == 0 {
                    drop_paint = true;
                } else {
                    let global_active = UI_ACTIVE_UNTIL_MS.load(Ordering::Relaxed);
                    let global_drag = DRAG_ACTIVE_UNTIL_MS.load(Ordering::Relaxed);
                    let is_active = now <= entry.active_until_ms || now <= global_active;
                    let is_hover = now <= entry.hover_until_ms;
                    let is_large = entry.client_pixels > 400_000;
                    if entry.in_size_move && !entry.size_changed_in_loop {
                        drop_paint = true;
                    } else {
                        let min_gap_ms = if entry.in_size_move {
                            33
                        } else if now <= global_drag {
                            8
                        } else if is_active {
                            16
                        } else if is_hover {
                            if is_large { 33 } else { 16 }
                        } else if entry.is_readout {
                            5000
                        } else {
                            2000
                        };
                        if now.saturating_sub(entry.last_paint_ms) < min_gap_ms {
                            drop_paint = true;
                        } else {
                            entry.last_paint_ms = now;
                        }
                    }
                }
            }
            _ => {}
        }
        (orig, drop_paint, drop_msg)
    };

    if drop_msg {
        return 0;
    }
    if drop_paint {
        unsafe { ValidateRect(hwnd, null()) };
        return 0;
    }
    unsafe { CallWindowProcW(orig_proc, hwnd, msg, wparam, lparam) }
}
