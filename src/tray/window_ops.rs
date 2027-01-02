use std::{
    io,
    mem::size_of,
    ptr::{null, null_mut},
    sync::OnceLock,
};

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    UI::WindowsAndMessaging::*,
};
use windows_sys::w;

pub(super) fn native_handle(window: &Window) -> io::Result<HWND> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| io::Error::other(format!("Unable to get the popup window: {error}")))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(raw) => Ok(raw.hwnd.get() as HWND),
        _ => Err(io::Error::other("The popup has no Windows handle.")),
    }
}

fn load_app_icon() -> HICON {
    let logo = include_bytes!("../../assets/headroom-tray.png");
    unsafe { CreateIconFromResourceEx(logo.as_ptr(), logo.len() as u32, 1, 0x0003_0000, 0, 0, 0) }
}

pub fn set_window_icon(window: &Window) {
    static APP_ICON: OnceLock<isize> = OnceLock::new();
    let icon = *APP_ICON.get_or_init(|| load_app_icon() as isize) as HICON;
    if icon.is_null() {
        return;
    }
    if let Ok(hwnd) = native_handle(window) {
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, icon as LPARAM);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, icon as LPARAM);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum TopResizeEdge {
    Top,
    TopLeft,
    TopRight,
}

pub fn begin_top_resize(window: &Window, edge: TopResizeEdge) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ReleaseCapture() -> i32;
    }
    let wmsz = match edge {
        TopResizeEdge::Top => WMSZ_TOP,
        TopResizeEdge::TopLeft => WMSZ_TOPLEFT,
        TopResizeEdge::TopRight => WMSZ_TOPRIGHT,
    };
    if let Ok(hwnd) = native_handle(window) {
        unsafe {
            if IsZoomed(hwnd) != 0 {
                return;
            }
            ReleaseCapture();
            PostMessageW(hwnd, WM_SYSCOMMAND, (SC_SIZE + wmsz) as WPARAM, 0);
        }
    }
}

pub fn open_external_url(url: &str) {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return;
    }
    let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            null_mut(),
            w!("open"),
            wide.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn toggle_maximize(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        unsafe {
            let cmd = if IsZoomed(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_MAXIMIZE
            };
            ShowWindowAsync(hwnd, cmd);
        }
    }
}

pub fn begin_window_drag(window: &Window) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ReleaseCapture() -> i32;
    }
    if let Ok(hwnd) = native_handle(window) {
        unsafe {
            const WM_NCLBUTTONDOWN: u32 = 0x00A1;
            const HTCAPTION: WPARAM = 2;
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let lparam: LPARAM =
                (((pt.y as i16 as u16) as isize) << 16) | ((pt.x as i16 as u16) as isize);
            ReleaseCapture();
            SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, lparam);
        }
    }
}

pub fn is_window_hidden_or_minimized(window: &Window) -> bool {
    native_handle(window).is_ok_and(|h| unsafe { IsWindowVisible(h) == 0 || IsIconic(h) != 0 })
}

pub fn hide_popup(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
    }
}

pub fn enable_window_backdrop(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        enable_hwnd_backdrop(hwnd);
    }
}

pub(super) fn enable_hwnd_backdrop(hwnd: HWND) {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *const std::ffi::c_void,
            cbattribute: u32,
        ) -> i32;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    // Keep native dark frame/shadow without extending Mica/Acrylic blur behind our opaque #070707 canvas.
    unsafe {
        let dark: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const u32).cast(),
            size_of::<u32>() as u32,
        );
    }
}

pub(super) fn disable_dwm_popup_border(hwnd: HWND) {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *const std::ffi::c_void,
            cbattribute: u32,
        ) -> i32;
    }
    const DWMWA_NCRENDERING_POLICY: u32 = 2;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMNCRP_DISABLED: u32 = 1;
    const DWMWCP_DONOTROUND: u32 = 1;
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    unsafe {
        let ncrp = DWMNCRP_DISABLED;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&ncrp as *const u32).cast(),
            size_of::<u32>() as u32,
        );
        let corner = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const u32).cast(),
            size_of::<u32>() as u32,
        );
        let color = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&color as *const u32).cast(),
            size_of::<u32>() as u32,
        );
    }
}
