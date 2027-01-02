#![allow(dead_code)]

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use serde::Deserialize;

use crate::domain::{SkinFilter, SkinId};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SkinVisualizer {
    Bars,
    Dots,
    Grid,
    Lines,
    Columns,
    Numerals,
    NumeralsCompact,
    Hatched,
    Balance,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SkinSpec {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub category: String,
    pub width: f32,
    pub stacked: bool,
    pub visualizer: SkinVisualizer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadedSkin {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub category: SkinFilter,
    pub width: f32,
    pub stacked: bool,
    pub visualizer: SkinVisualizer,
}

pub struct SkinRegistry {
    pub skins: Vec<LoadedSkin>,
    pub warnings: Vec<String>,
}

const BUILTIN_SKINS: [(&str, &str); 12] = [
    ("inline", include_str!("../../skins/inline.toml")),
    ("dots", include_str!("../../skins/dots.toml")),
    ("numerals", include_str!("../../skins/numerals.toml")),
    (
        "numerals_compact",
        include_str!("../../skins/numerals_compact.toml"),
    ),
    ("grid", include_str!("../../skins/grid.toml")),
    ("lines", include_str!("../../skins/lines.toml")),
    ("columns", include_str!("../../skins/columns.toml")),
    ("hatched", include_str!("../../skins/hatched.toml")),
    ("balance", include_str!("../../skins/balance.toml")),
    (
        "compact_rows",
        include_str!("../../skins/compact_rows.toml"),
    ),
    (
        "quota_columns",
        include_str!("../../skins/quota_columns.toml"),
    ),
    (
        "provider_columns",
        include_str!("../../skins/provider_columns.toml"),
    ),
];

pub fn user_skins_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Headroom").join("skins")
}

pub fn parse_skin_toml(source: &str) -> Result<LoadedSkin, String> {
    let spec: SkinSpec = toml::from_str(source).map_err(|e| e.to_string())?;
    let category = match spec.category.trim().to_ascii_lowercase().as_str() {
        "minimal" => SkinFilter::Minimal,
        "data" => SkinFilter::Data,
        "compact" => SkinFilter::Compact,
        other => {
            return Err(format!(
                "invalid category '{other}' (expected minimal/data/compact)"
            ));
        }
    };
    if !(120.0..=640.0).contains(&spec.width) {
        return Err(format!("width {} out of range (120..=640)", spec.width));
    }
    Ok(LoadedSkin {
        id: spec.id,
        name: spec.name,
        desc: spec.desc,
        category,
        width: spec.width,
        stacked: spec.stacked,
        visualizer: spec.visualizer,
    })
}

impl SkinRegistry {
    pub fn load_builtin() -> Self {
        let mut skins = Vec::with_capacity(BUILTIN_SKINS.len());
        let mut warnings = Vec::new();
        for (id, src) in BUILTIN_SKINS {
            match parse_skin_toml(src) {
                Ok(s) => skins.push(s),
                Err(err) => warnings.push(format!("built-in skin '{id}': {err}")),
            }
        }
        Self { skins, warnings }
    }

    pub fn load_with_dir(dir: &Path) -> Self {
        let mut reg = Self::load_builtin();
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("toml") {
                    continue;
                }
                match std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|s| parse_skin_toml(&s))
                {
                    Ok(skin) => {
                        if let Some(existing) = reg.skins.iter_mut().find(|s| s.id == skin.id) {
                            *existing = skin;
                        } else {
                            reg.skins.push(skin);
                        }
                    }
                    Err(err) => reg.warnings.push(format!("{}: {err}", path.display())),
                }
            }
        }
        reg
    }

    pub fn load_default() -> Self {
        Self::load_with_dir(&user_skins_dir())
    }

    pub fn get(&self, id: &str) -> Option<&LoadedSkin> {
        self.skins.iter().find(|s| s.id == id)
    }
}

pub fn builtin_skin_registry() -> &'static SkinRegistry {
    static REG: OnceLock<SkinRegistry> = OnceLock::new();
    REG.get_or_init(SkinRegistry::load_builtin)
}

pub fn skin_id_key(id: SkinId) -> &'static str {
    match id {
        SkinId::Inline => "inline",
        SkinId::Dots => "dots",
        SkinId::Numerals => "numerals",
        SkinId::NumeralsCompact => "numerals_compact",
        SkinId::Grid => "grid",
        SkinId::Lines => "lines",
        SkinId::Columns => "columns",
        SkinId::Hatched => "hatched",
        SkinId::Balance => "balance",
        SkinId::CompactRows => "compact_rows",
        SkinId::QuotaColumns => "quota_columns",
        SkinId::ProviderColumns => "provider_columns",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_skins_parse_cleanly() {
        let reg = SkinRegistry::load_builtin();
        assert!(reg.warnings.is_empty(), "warnings: {:?}", reg.warnings);
        assert_eq!(reg.skins.len(), 12);
        let inline = reg.get("inline").unwrap();
        assert_eq!(inline.width, 288.0);
        assert!(inline.stacked);
        assert_eq!(inline.visualizer, SkinVisualizer::Bars);
    }

    #[test]
    fn invalid_skin_toml_returns_err() {
        assert!(parse_skin_toml("bad toml [[[").is_err());
        assert!(
            parse_skin_toml(
                r#"
id = "tiny"
name = "Tiny"
desc = "Bad width"
category = "minimal"
width = 40.0
stacked = true
visualizer = "bars"
"#
            )
            .is_err()
        );
    }
}
