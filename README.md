# Headroom — Phase 1 native preview

This is a Rust/GPUI UI-only implementation of the supplied Headroom reference bundle. The only actual provider choices are Codex and Gemini; the extra-provider scenario is explicitly sample-only. Nothing reads account data, the filesystem for usage history, the OS taskbar, sign-in state, or provider credentials. No server, webview, JavaScript UI, or persistent database is used.

## Build and run on Windows

Prerequisites: current stable Rust using the MSVC target, Cargo and rustfmt; Visual Studio C++ Build Tools and a Windows SDK. The app pins `gpui` to 0.2.2 and uses a single Cargo package. The initial dependency resolution and build require network access to Cargo registries. The Rust edition is 2024.

From a Developer PowerShell / x64 Native Tools shell in the Headroom directory:

```powershell
rustc --version
cargo --version
cargo fmt
cargo generate-lockfile
cargo fmt --check
cargo check
cargo test
cargo run
```

For a later performance review, compare the release executable (`cargo build --release`) against the debug executable. No performance claims are made before measurement.

**Current implementation status: uncompiled source.** The agent environment reported neither Rust, Cargo nor rustfmt on PATH; network DNS lookups for the Rust download host and Crates.io failed. Visual Studio 2019 Build Tools and Windows SDK directories were detected, but compiler compatibility was not validated. The environment also denied `git init -b main` while Git identity was already configured. No `Cargo.lock`, Git repository/commits, binary, or native screenshots could be produced. Build/API errors and visual differences may remain. After prerequisites are available, run the build and every acceptance check before calling this phase done.

## Preview routes

| Review area | How to reach it |
|---|---|
| Default popup | The Desktop starts with Inline Countdowns visible, anchored above the simulated bottom-left taskbar. |
| Taskbar, tray and context actions | Click either trigger, click the wallpaper to dismiss, or right-click a trigger. Quit stops simulated surfaces; Relaunch preview restores them. |
| State fixtures | Desktop → Sample scenario; choose provider combinations, zero/full/unused/unavailable, connection status, credits, history, or extra mock providers. |
| Hot Corner | Desktop → Enable Hot Corner, or Settings → Placement. Hover (350 ms default) or click the preview target. All four corners and 200/350/600 ms dwell options are available. |
| Provider setup | Provider setup, or the provider's setup/retry action in Settings or the popup. Installation, sign-in and return are simulations. |
| History | Select History or click a provider/quota row in the popup. Pick a provider, quota window, and range. |
| Readout and skin | Settings → Appearance; Four Rings is the default readout, Inline Countdowns is the default popup. |
| All card studies | Skin gallery contains all 12 layouts, using the same current fixture. Select a skin and open it on Desktop. |
| Privacy | Settings → History & privacy. Toggle the proposed recording preference, adjust sample retention and confirm clearing the in-memory history. |
| Reduced motion | Settings → Appearance → Reduced motion. |

The only review controls outside the simulated app surfaces are the navigation and scenario controls. The default 320 logical-pixel reference is scaled once by 90% to 288 logical pixels; Windows DPI scaling remains GPUI's responsibility. The mark is drawn with the master SVG's ratios using native shapes. Reference HTML and SVG/PNG files stay in their supplied directories and are not loaded as runtime UI.

## Code map

- `src/main.rs` — application and native window entry point.
- `src/model.rs` — deterministic fixtures, provider selection, quota/history distinctions, and state-only tests.
- `src/theme.rs` — shared visual tokens, scaled sizing, mark and basic layout primitives.
- `src/meters.rs` — native readout indicators, all graphic meters, and history chart.
- `src/ui.rs` — preview pages, controls, popup routing, source-specific hover, one-shot simulated connection checks, and animation.

## Review gate

After compiling, visually compare the default and Dot Matrices against `references/headroom-app-ui.html` and `references/headroom-designs.html`. Verify the following before signing off:

- [ ] Standard and scaled Windows display settings; all screens and gallery cards free of clipping.
- [ ] Provider combinations, order, no-provider state, genuine zero vs unavailable, active 100% vs unused 5h, and reported zero vs absent reset credits.
- [ ] Four Rings/Numbers/Ticks/Cells, compact `+N` overflow, routing to same popup, hover tooltip, right click, Escape, keyboard activation, click outside and focus restoration.
- [ ] Hot Corner off initially, each corner, dwell, pointer transition into popup, dismissal, reduced motion, and source switching.
- [ ] Setup return to the correct provider; retry success and failure.
- [ ] All popup layouts, exact current quota, countdown, 4×25 bottom-up fill, history gaps/reset markers and confirmed clear history.
- [ ] Idle CPU and frame requests settle after finite animations; no recurring polling.
- [ ] Check icon-only accessibility behavior with Windows accessibility tools.
- [ ] `cargo fmt --check`, `cargo check`, `cargo test` and manual native smoke test.

The optional skin preference file import/export is not ported. Simulated hover-close currently uses a grace period and immediate removal; click/Escape dismissal uses exit animation. The chart reveal is a restrained fade rather than the reference's staggered bar-height animation. Native accessibility exposure, actual visual parity, OS reduced-motion discovery and profiling are pending build and review.

## Local Git checkpoint

Only once `.git` writes are permitted, initialize the repository in this existing folder (no remote):

```powershell
git init -b main
git add .gitignore Cargo.toml Cargo.lock README.md src assets references
git commit -m "Build Headroom native UI preview"
git status --short --branch
git remote -v
```

Stop at Phase 1 until explicit UI approval. Do not add real authentication, OS changes, taskbar integration, background polling, packaging, telemetry, databases, publishing, or backend code while resolving build and visual issues.
