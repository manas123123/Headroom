# Contributing to Headroom

Thanks for helping make Headroom better! Headroom is designed to be modular and easy to extend without touching core logic.

## Ways to Contribute

### 1. Add a Theme (No Rust Required)
Drop a single `.toml` file in [`themes/`](themes/) (or test locally in `%APPDATA%\Headroom\themes\`):

```toml
id = "my_theme"
name = "My Theme"
author = "Your Name"
polarity = "dark" # or "light"
bg = "#0b0b0c"
card = "#141418"
accent = "#60cdff"
text = "#f4f4f6"
alert = "#ef4444"
```

### 2. Add a Popup Skin (No Rust Required)
Drop a single `.toml` file in [`skins/`](skins/) (or test locally in `%APPDATA%\Headroom\skins\`):

```toml
id = "my_skin"
name = "My Skin"
desc = "Short description"
category = "minimal" # minimal | data | compact
width = 320.0
stacked = false
visualizer = "bars" # bars | dots | grid | lines | columns | numerals | numerals_compact | hatched | balance
```

### 3. Add a Provider Adapter
Create an isolated folder at `src/providers/<name>/` with `mod.rs`, `auth.rs`, and `client.rs` implementing `ProviderAdapter`, add unit tests using anonymized JSON fixtures, and register it once in `src/providers/adapter.rs`.

## Before Opening a PR
Run:
```bash
cargo check --locked
cargo clippy --locked --all-targets
cargo test --locked
```
