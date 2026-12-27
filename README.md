# Headroom

Headroom is a native Rust/GPUI Windows tray app with a separate design preview. Both modes use mocked Codex and Gemini quotas.

## Build and run on Windows

Use stable Rust with the Windows MSVC target, Cargo, and rustfmt. Install Visual Studio C++ Build Tools with the Windows SDK. The app uses Rust edition 2024 and pins `gpui` to 0.2.2. `Cargo.lock` records the dependency versions for reproducible builds.

From a Developer PowerShell / x64 Native Tools shell in the Headroom directory, start tray mode with this command.

```powershell
cargo run --locked
```

In **Open Headroom → Desktop**, enable **Hot Corner** and choose its corner, display, and dwell time. A second-display selection uses the first connected non-primary display.

Look for the Headroom logo in the notification area or under **Show hidden icons**. Hover over the icon to open the quota popup. Right-click and choose **Open Headroom** for the Usage page, or **Settings** for the Providers page. Double-click also opens Settings. Popup skin and provider selections are shared for the running session. Closing the main window leaves the tray running. Choose **Quit** from the tray menu to exit.

Open the Phase 1 simulated desktop and its fixtures with this command.

```powershell
cargo run --locked -- --preview
```

Run the source and fixture checks with these commands.

```powershell
cargo fmt --check
cargo check --locked
cargo test --locked
```

For a later performance review, compare the release executable (`cargo build --release`) against the debug executable. No performance claims are made before measurement.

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
| Reduced motion | Headroom starts with the Windows animation preference. Settings → Appearance → Reduced motion lets you override it for the current preview. |

The only review controls outside the simulated app surfaces are the navigation and scenario controls. The default 320 logical-pixel reference is scaled once by 90% to 288 logical pixels; Windows DPI scaling remains GPUI's responsibility. The mark is drawn with the master SVG's ratios using native shapes. Reference HTML and SVG/PNG files stay in their supplied directories and are not loaded as runtime UI.

## Code map

- `src/main.rs` — application and native window entry point.
- `src/tray.rs` — Windows notification icon, native context menu, and quota popup placement.
- `src/model.rs` — deterministic fixtures, provider selection, quota/history distinctions, and state-only tests.
- `src/theme.rs` — shared visual tokens, scaled sizing, mark and basic layout primitives.
- `src/meters.rs` — native readout indicators, all graphic meters, and history chart.
- `src/ui.rs` — preview pages, controls, popup routing, source-specific hover, one-shot simulated connection checks, and animation.

## Review gate

The HTML and native layout measurements cover all 12 skins. Use the preview to complete the visual and interaction review before sign-off.

The Windows smoke checks exercised all 12 skins, four readouts, and 18 fixtures at 125% scaling, in 1080 × 770 and 800 × 600 logical-pixel windows. They also exercised keyboard dismissal and focus restoration, tray and popup menus, Hot Corner dwell and dismissal, quota-to-History navigation, simulated sign-in and retry, and sample history clearing.

- [ ] Standard and scaled Windows display settings; all screens and gallery cards free of clipping.
- [ ] Provider combinations, order, no-provider state, genuine zero vs unavailable, active 100% vs unused 5h, and reported zero vs absent reset credits.
- [ ] Four Rings/Numbers/Ticks/Cells, compact `+N` overflow, routing to same popup, hover tooltip, right click, Escape, keyboard activation, click outside and focus restoration.
- [ ] Hot Corner off initially, each corner, dwell, pointer transition into popup, dismissal, reduced motion, and source switching.
- [ ] Setup return to the correct provider; retry success and failure.
- [ ] All popup layouts, exact current quota, countdown, 4×25 bottom-up fill, history gaps/reset markers and confirmed clear history.
- [ ] Idle CPU and frame requests settle after finite animations; no recurring polling.
- [ ] Check icon-only accessibility behavior with Windows accessibility tools.
- [ ] `cargo fmt --check`, `cargo check`, `cargo test` and manual native smoke test.

Skin preference file import/export is outside this preview. Pixel-level visual comparison, Windows assistive-technology checks, and profiling remain open.

The real tray milestone uses the same mock fixtures. The full Headroom window, Windows Hot Corner, and live quota data are separate milestones.
