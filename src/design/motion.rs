use std::time::Duration;

#[cfg(windows)]
pub fn system_prefers_reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    let mut animations_enabled = 0i32;
    let success = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animations_enabled as *mut i32).cast(),
            0,
        )
    };
    success != 0 && animations_enabled == 0
}

#[cfg(not(windows))]
pub fn system_prefers_reduced_motion() -> bool {
    false
}

#[allow(dead_code)]
pub fn dur_ms(ms: u64, reduced_motion: bool) -> Duration {
    Duration::from_millis(if reduced_motion { 1 } else { ms })
}

#[allow(dead_code)]
pub const MS_PAGE_ENTER: u64 = 200;
#[allow(dead_code)]
pub const MS_NOTCH_OPEN: u64 = 320;
#[allow(dead_code)]
pub const MS_NOTCH_CLOSE: u64 = 200;
#[allow(dead_code)]
pub const MS_POPUP_OPEN: u64 = 220;
#[allow(dead_code)]
pub const MS_ACCORDION: u64 = 240;
#[allow(dead_code)]
pub const MS_HEATMAP_MORPH: u64 = 240;
