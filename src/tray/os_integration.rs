#![allow(dead_code)]

use std::process::Command;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APP_VALUE: &str = "Headroom";
const RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/manas123123/Headroom/releases/latest";

/// Adds or removes Headroom from Windows sign-in startup (`--tray` starts quietly in tray).
pub fn set_launch_at_signin(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let val = format!("\"{}\" --tray", exe.display());
        let out = Command::new("reg")
            .args([
                "add", RUN_KEY, "/v", APP_VALUE, "/t", "REG_SZ", "/d", &val, "/f",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
    } else {
        let _ = Command::new("reg")
            .args(["delete", RUN_KEY, "/v", APP_VALUE, "/f"])
            .output();
    }
    Ok(())
}

/// Checks GitHub Releases for a newer version than `current_version` (e.g. `"0.1.0"`).
pub fn check_latest_github_release(current_version: &str) -> Result<Option<String>, String> {
    let resp = ureq::get(RELEASES_LATEST_URL)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "Headroom-Desktop")
        .call()
        .map_err(|e| e.to_string())?;
    let body = resp.into_string().map_err(|e| e.to_string())?;
    let val: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let Some(tag) = val.get("tag_name").and_then(|v| v.as_str()) else {
        return Ok(None);
    };
    if is_newer_semver(current_version, tag) {
        Ok(Some(tag.to_string()))
    } else {
        Ok(None)
    }
}

pub fn is_newer_semver(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut it = s
            .trim()
            .trim_start_matches(['v', 'V'])
            .split(['-', '+'])
            .next()
            .unwrap_or("")
            .split('.');
        let maj = it.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let min = it.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let pat = it.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        (maj, min, pat)
    };
    parse(candidate) > parse(current)
}

/// Parses hotkey strings like `"Ctrl+Shift+H"` into `(win32_modifiers, virtual_key)`.
pub fn parse_hotkey(spec: &str) -> Option<(u32, u32)> {
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;

    let mut mods = 0u32;
    let mut vk: Option<u32> = None;
    for raw in spec.split('+').map(|p| p.trim()) {
        match raw.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            k if k.len() == 1 => {
                let ch = k.as_bytes()[0].to_ascii_uppercase();
                if ch.is_ascii_alphanumeric() {
                    vk = Some(u32::from(ch));
                }
            }
            _ => return None,
        }
    }
    Some((mods, vk?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags_correctly() {
        assert!(is_newer_semver("0.1.0", "v0.2.0"));
        assert!(is_newer_semver("0.1.0", "v1.0.0"));
        assert!(!is_newer_semver("0.1.0", "v0.1.0"));
        assert!(!is_newer_semver("1.0.0", "v0.9.9"));
    }

    #[test]
    fn parses_global_hotkey_strings() {
        assert_eq!(parse_hotkey("Ctrl+Shift+H"), Some((0x0002 | 0x0004, b'H' as u32)));
        assert_eq!(parse_hotkey("Alt+9"), Some((0x0001, b'9' as u32)));
        assert!(parse_hotkey("Ctrl+Unknown").is_none());
    }
}
