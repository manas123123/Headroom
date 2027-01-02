use std::{
    io,
    mem::size_of,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{LPARAM, POINT, RECT},
    Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTOPRIMARY,
        MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromRect,
    },
    UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
};

use crate::domain::HotPosition;

pub(super) const POPUP_HEIGHT: f32 = 272.;

pub(super) fn popup_placement(
    anchor: RECT,
    corner_pos: Option<HotPosition>,
    width: f32,
    height: f32,
) -> io::Result<(RECT, i32)> {
    let monitor = unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let (mut dpi_x, mut dpi_y) = (96, 96);
    let dpi_result =
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    let scale = if dpi_result >= 0 && dpi_x > 0 {
        dpi_x as f32 / 96.
    } else {
        1.
    };
    let bounds = match corner_pos {
        Some(pos) => hot_corner_placement(pos, info.rcMonitor, scale, width, height),
        None => place_in_work_area(anchor, info.rcWork, scale, width, height),
    };
    Ok((bounds, (28.0 * scale).round() as i32))
}

pub(super) fn client_flush_origin(bounds: RECT, cx0: i32, cy0: i32) -> (i32, i32) {
    (bounds.left - cx0, bounds.top - cy0)
}

pub(super) fn hot_corner_placement(
    pos: HotPosition,
    screen: RECT,
    scale: f32,
    width: f32,
    height: f32,
) -> RECT {
    let width = ((width * scale).round() as i32).min(screen.right - screen.left);
    let height = ((height * scale).round() as i32).min(screen.bottom - screen.top);
    let mid_x = screen.left + (screen.right - screen.left - width) / 2;
    let mid_y = screen.top + (screen.bottom - screen.top - height) / 2;
    let (left, top) = match pos {
        HotPosition::TopLeft => (screen.left, screen.top),
        HotPosition::TopCenter => (mid_x, screen.top),
        HotPosition::TopRight => (screen.right - width, screen.top),
        HotPosition::MiddleLeft => (screen.left, mid_y),
        HotPosition::MiddleRight => (screen.right - width, mid_y),
        HotPosition::BottomLeft => (screen.left, screen.bottom - height),
        HotPosition::BottomCenter => (mid_x, screen.bottom - height),
        HotPosition::BottomRight => (screen.right - width, screen.bottom - height),
    };
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

pub(super) fn place_in_work_area(
    anchor: RECT,
    work: RECT,
    scale: f32,
    width: f32,
    height: f32,
) -> RECT {
    let gap = (8. * scale).round() as i32;
    let width = ((width * scale).round() as i32).min(work.right - work.left);
    let height = ((height * scale).round() as i32).min(work.bottom - work.top);
    let center_x = anchor.left + (anchor.right - anchor.left) / 2;
    let center_y = anchor.top + (anchor.bottom - anchor.top) / 2;
    let (left, top) = if center_x < work.left {
        (anchor.right + gap, anchor.bottom - height)
    } else if center_x >= work.right {
        (anchor.left - gap - width, anchor.bottom - height)
    } else if center_y < work.top || anchor.top - gap - height < work.top {
        (anchor.right - width, anchor.bottom + gap)
    } else {
        (anchor.right - width, anchor.top - gap - height)
    };
    let left = left.clamp(work.left, work.right - width);
    let top = top.clamp(work.top, work.bottom - height);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

pub(super) fn fillet_insets(pos: HotPosition) -> (f32, f32, f32, f32) {
    match pos {
        HotPosition::TopCenter | HotPosition::BottomCenter => (18., 0., 18., 0.),
        HotPosition::MiddleLeft | HotPosition::MiddleRight => (0., 18., 0., 18.),
        HotPosition::TopLeft => (0., 0., 18., 18.),
        HotPosition::TopRight => (18., 0., 0., 18.),
        HotPosition::BottomLeft => (0., 18., 18., 0.),
        HotPosition::BottomRight => (18., 18., 0., 0.),
    }
}

pub(super) fn corner_target(pos: HotPosition, secondary: bool) -> Option<RECT> {
    unsafe extern "system" fn first_secondary(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> i32 {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 && info.dwFlags & 1 == 0 {
            unsafe { *(data as *mut HMONITOR) = monitor };
            return 0;
        }
        1
    }
    let monitor = if secondary {
        let mut monitor: HMONITOR = null_mut();
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                null(),
                Some(first_secondary),
                (&mut monitor as *mut HMONITOR) as LPARAM,
            )
        };
        monitor
    } else {
        unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) }
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if monitor.is_null() || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }
    let s = info.rcMonitor;
    let mid_x = s.left + (s.right - s.left) / 2;
    let mid_y = s.top + (s.bottom - s.top) / 2;
    match pos {
        HotPosition::TopLeft => Some(RECT {
            left: s.left,
            top: s.top,
            right: s.left + 64,
            bottom: s.top + 8,
        }),
        HotPosition::TopCenter => Some(RECT {
            left: mid_x - 210,
            top: s.top,
            right: mid_x + 210,
            bottom: s.top + 8,
        }),
        HotPosition::TopRight => Some(RECT {
            left: s.right - 64,
            top: s.top,
            right: s.right,
            bottom: s.top + 8,
        }),
        HotPosition::MiddleLeft => Some(RECT {
            left: s.left,
            top: mid_y - 160,
            right: s.left + 8,
            bottom: mid_y + 160,
        }),
        HotPosition::MiddleRight => Some(RECT {
            left: s.right - 8,
            top: mid_y - 160,
            right: s.right,
            bottom: mid_y + 160,
        }),
        HotPosition::BottomLeft => Some(RECT {
            left: s.left,
            top: s.bottom - 8,
            right: s.left + 64,
            bottom: s.bottom,
        }),
        HotPosition::BottomCenter => Some(RECT {
            left: mid_x - 210,
            top: s.bottom - 8,
            right: mid_x + 210,
            bottom: s.bottom,
        }),
        HotPosition::BottomRight => Some(RECT {
            left: s.right - 64,
            top: s.bottom - 8,
            right: s.right,
            bottom: s.bottom,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::SkinId;

    #[test]
    fn positions_above_a_bottom_tray_on_a_scaled_monitor() {
        let work = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let icon = RECT {
            left: -55,
            top: 1048,
            right: -35,
            bottom: 1068,
        };
        let popup = place_in_work_area(icon, work, 1.25, SkinId::Inline.width(), POPUP_HEIGHT);
        assert_eq!(popup.right, icon.right);
        assert_eq!(popup.right - popup.left, 360);
        assert_eq!(popup.bottom, 1038);
    }

    #[test]
    fn positions_below_a_top_tray_and_clamps_horizontal_overhang() {
        let work = RECT {
            left: 0,
            top: 40,
            right: 1280,
            bottom: 800,
        };
        let icon = RECT {
            left: 30,
            top: 8,
            right: 50,
            bottom: 28,
        };
        let popup = place_in_work_area(icon, work, 1., SkinId::Inline.width(), POPUP_HEIGHT);
        assert_eq!(popup.left, work.left);
        assert_eq!(popup.top, work.top);
    }

    #[test]
    fn hot_corner_placement_anchors_flush_to_edges() {
        let screen = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let tc = hot_corner_placement(HotPosition::TopCenter, screen, 1.0, 288., 200.);
        assert_eq!(tc.top, 0);
        assert_eq!(tc.left, (1920 - 288) / 2);
        assert_eq!(tc.right - tc.left, 288);

        let ml = hot_corner_placement(HotPosition::MiddleLeft, screen, 1.0, 288., 200.);
        assert_eq!(ml.left, 0);
        assert_eq!(ml.top, (1080 - 200) / 2);

        let br = hot_corner_placement(HotPosition::BottomRight, screen, 1.25, 288., 200.);
        assert_eq!(br.right, 1920);
        assert_eq!(br.bottom, 1080);
        assert_eq!(br.right - br.left, 360);
        assert_eq!(br.bottom - br.top, 250);
    }

    #[test]
    fn client_flush_origin_aligns_bottom_and_right_edges_with_asymmetric_nc_frame() {
        let bounds = RECT {
            left: 100,
            top: 600,
            right: 388,
            bottom: 1080,
        };
        let req_w = bounds.right - bounds.left;
        let req_h = bounds.bottom - bounds.top;
        let (cx0, cy0) = (0, 0);
        let (adj_left, adj_top) = client_flush_origin(bounds, cx0, cy0);
        let client_left = adj_left + cx0;
        let client_top = adj_top + cy0;
        assert_eq!(client_left, bounds.left);
        assert_eq!(client_top, bounds.top);
        assert_eq!(client_left + req_w, bounds.right);
        assert_eq!(client_top + req_h, bounds.bottom);
    }
}
