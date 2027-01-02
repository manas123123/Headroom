use std::path::PathBuf;

use crate::auth::cli_probe;

pub fn locate_agy_binary() -> Option<PathBuf> {
    cli_probe::probe_antigravity().and_then(|a| a.source_path)
}
