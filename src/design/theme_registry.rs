#![allow(dead_code)]

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use serde::Deserialize;

use crate::domain::{PopupTheme, ThemeId};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ThemeSpec {
    pub id: String,
    pub name: String,
    #[serde(default = "default_author")]
    pub author: String,
    pub polarity: String,
    pub bg: String,
    pub card: String,
    pub accent: String,
    pub text: String,
    pub alert: String,
}

fn default_author() -> String {
    "Community".to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedTheme {
    pub id: String,
    pub name: String,
    pub author: String,
    pub is_light: bool,
    pub palette: PopupTheme,
}

pub struct ThemeRegistry {
    pub themes: Vec<LoadedTheme>,
    pub warnings: Vec<String>,
}

const BUILTIN_THEMES: [(&str, &str); 12] = [
    ("mono", include_str!("../../themes/mono.toml")),
    ("obs", include_str!("../../themes/obs.toml")),
    ("spruce", include_str!("../../themes/spruce.toml")),
    ("swiss", include_str!("../../themes/swiss.toml")),
    ("espresso", include_str!("../../themes/espresso.toml")),
    ("nord", include_str!("../../themes/nord.toml")),
    ("braun", include_str!("../../themes/braun.toml")),
    ("paper", include_str!("../../themes/paper.toml")),
    ("sage", include_str!("../../themes/sage.toml")),
    ("sky", include_str!("../../themes/sky.toml")),
    ("sand", include_str!("../../themes/sand.toml")),
    ("blush", include_str!("../../themes/blush.toml")),
];

pub fn user_themes_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Headroom").join("themes")
}

pub fn parse_hex_rgb(raw: &str) -> Result<u32, String> {
    let s = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("invalid hex color '{raw}' (expected #rrggbb)"));
    }
    u32::from_str_radix(s, 16).map_err(|e| e.to_string())
}

pub fn parse_theme_toml(source: &str) -> Result<LoadedTheme, String> {
    let spec: ThemeSpec = toml::from_str(source).map_err(|e| e.to_string())?;
    let is_light = match spec.polarity.trim().to_ascii_lowercase().as_str() {
        "light" => true,
        "dark" => false,
        other => return Err(format!("invalid polarity '{other}' (expected dark/light)")),
    };
    Ok(LoadedTheme {
        id: spec.id,
        name: spec.name,
        author: spec.author,
        is_light,
        palette: PopupTheme {
            bg: parse_hex_rgb(&spec.bg)?,
            card: parse_hex_rgb(&spec.card)?,
            accent: parse_hex_rgb(&spec.accent)?,
            text: parse_hex_rgb(&spec.text)?,
            alert: parse_hex_rgb(&spec.alert)?,
        },
    })
}

impl ThemeRegistry {
    pub fn load_builtin() -> Self {
        let mut themes = Vec::with_capacity(BUILTIN_THEMES.len());
        let mut warnings = Vec::new();
        for (id, src) in BUILTIN_THEMES {
            match parse_theme_toml(src) {
                Ok(t) => themes.push(t),
                Err(err) => warnings.push(format!("built-in theme '{id}': {err}")),
            }
        }
        Self { themes, warnings }
    }

    pub fn load_with_dir(dir: &Path) -> Self {
        let mut reg = Self::load_builtin();
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("toml") {
                    continue;
                }
                match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| parse_theme_toml(&s)) {
                    Ok(theme) => {
                        if let Some(existing) = reg.themes.iter_mut().find(|t| t.id == theme.id) {
                            *existing = theme;
                        } else {
                            reg.themes.push(theme);
                        }
                    }
                    Err(err) => reg.warnings.push(format!("{}: {err}", path.display())),
                }
            }
        }
        reg
    }

    pub fn load_default() -> Self {
        Self::load_with_dir(&user_themes_dir())
    }

    pub fn get(&self, id: &str) -> Option<&LoadedTheme> {
        self.themes.iter().find(|t| t.id == id)
    }
}

pub fn builtin_theme_registry() -> &'static ThemeRegistry {
    static REG: OnceLock<ThemeRegistry> = OnceLock::new();
    REG.get_or_init(ThemeRegistry::load_builtin)
}

pub fn theme_id_key(id: ThemeId) -> &'static str {
    match id {
        ThemeId::Mono => "mono",
        ThemeId::Obs => "obs",
        ThemeId::Spruce => "spruce",
        ThemeId::Swiss => "swiss",
        ThemeId::Espresso => "espresso",
        ThemeId::Nord => "nord",
        ThemeId::Braun => "braun",
        ThemeId::Paper => "paper",
        ThemeId::Sage => "sage",
        ThemeId::Sky => "sky",
        ThemeId::Sand => "sand",
        ThemeId::Blush => "blush",
        ThemeId::Custom => "custom",
    }
}

pub fn builtin_popup_theme(id: ThemeId) -> PopupTheme {
    builtin_theme_registry()
        .get(theme_id_key(id))
        .map(|t| t.palette)
        .unwrap_or(PopupTheme {
            bg: 0x0b0b0c,
            card: 0x121212,
            accent: 0xf4f4f6,
            text: 0xf4f4f6,
            alert: 0xef4444,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_themes_parse_cleanly() {
        let reg = ThemeRegistry::load_builtin();
        assert!(reg.warnings.is_empty(), "warnings: {:?}", reg.warnings);
        assert_eq!(reg.themes.len(), 12);
        let obs = reg.get("obs").unwrap();
        assert_eq!(obs.palette.accent, 0x7c9cff);
        assert!(!obs.is_light);
        let paper = reg.get("paper").unwrap();
        assert!(paper.is_light);
    }

    #[test]
    fn invalid_theme_toml_returns_err() {
        assert!(parse_theme_toml("not valid toml [[[").is_err());
        assert!(
            parse_theme_toml(
                r##"
id = "bad"
name = "Bad"
polarity = "neon"
bg = "#000000"
card = "#111111"
accent = "#ffffff"
text = "#ffffff"
alert = "#ff0000"
"##
            )
            .is_err()
        );
        assert!(parse_hex_rgb("xyz").is_err());
    }
}
