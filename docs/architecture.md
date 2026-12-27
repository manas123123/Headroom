# Headroom — Modular Rust + GPUI Architecture

Headroom is structured around **strict unidirectional data flow**, a **zero-GPUI core** (`domain/`, `analytics/`, `providers/`, `state/`), and **four plug-and-play registries** so new providers, popup skins, taskbar readouts, and Insights cards can be added by dropping in one file and registering one line.

---

## 1. Layered Architecture

```mermaid
flowchart TD
    subgraph Platform["Platform Host (Windows Win32)"]
        TRAY["platform/windows/tray.rs"]
        HOT["platform/windows/hot_corner.rs"]
        CHROME["platform/windows/window_chrome.rs"]
        TOAST["platform/windows/notifications.rs"]
    end

    subgraph Surfaces["UI & Native Surfaces (GPUI 0.2.2)"]
        SHELL["ui/shell.rs (Titlebar + Sidebar)"]
        PAGES["ui/pages/* (Overview, Insights, Providers, Studio, Settings)"]
        COMPS["ui/components/* (Button, Toggle, Segmented, Dropdown, Slider, Accordion)"]
        POPUP["surfaces/popup (Frame, Fillets, 12 Skins)"]
        READOUT["surfaces/readout (Container, 9 Styles)"]
    end

    subgraph Design["Design & Motion"]
        TOKENS["design/tokens.rs (Fluent Dark / Light)"]
        THEMES["design/themes.rs (12 Themes + Custom)"]
        ASSETS["design/assets.rs (Bundled Provider Logos)"]
        MOTION["design/motion.rs (Curves, FLIP, Reverse-Close)"]
    end

    subgraph State["State & Dispatch"]
        APP["app.rs (Shared AppModel + Dispatcher)"]
        ACTION["state/actions.rs (Typed Action Enum)"]
        REDUCER["state/reducer.rs (Pure reduce Fn)"]
        STATE["state/mod.rs (AppState Single Source)"]
    end

    subgraph Core["Pure Domain & Analytics (Zero GPUI)"]
        DOMAIN["domain/* (Quota, Provider, History, Config)"]
        ANALYTICS["analytics/* (BurnDown, Outcomes, DailyBurn, Heatmap, Routing, Resets)"]
    end

    subgraph Providers["Plug-and-Play Providers"]
        TRAIT["providers/mod.rs (ProviderPlugin Trait)"]
        REG["providers/registry.rs"]
        MOCK["providers/mock.rs (Deterministic Scenarios)"]
        PLUGINS["providers/plugins/* (Codex, Antigravity, Gemini, Claude, Cursor, ...)"]
    end

    TRAY --> APP
    HOT --> APP
    SHELL --> PAGES
    PAGES --> COMPS
    PAGES --> POPUP
    PAGES --> READOUT
    POPUP --> CHROME
    READOUT --> CHROME

    SHELL --> Design
    PAGES --> Design
    COMPS --> Design
    POPUP --> Design
    READOUT --> Design

    PAGES --> APP
    POPUP --> APP
    READOUT --> APP

    APP --> ACTION
    ACTION --> REDUCER
    REDUCER --> STATE
    REDUCER --> TOAST

    STATE --> DOMAIN
    STATE --> ANALYTICS
    ANALYTICS --> DOMAIN

    REDUCER --> REG
    REG --> TRAIT
    REG --> MOCK
    REG --> PLUGINS
    PLUGINS --> DOMAIN
```

---

## 2. Unidirectional Data Flow

```mermaid
sequenceDiagram
    actor User
    participant Input as "UI / Tray / Hot Corner"
    participant App as "app.rs (AppModel)"
    participant Reducer as "state/reducer.rs"
    participant State as "AppState"
    participant Core as "providers + analytics"
    participant Views as "All GPUI Windows & Win32 Toast"

    User->>Input: Click, drag, toggle, dwell, or timer tick
    Input->>App: dispatch(Action)
    App->>Reducer: reduce(&mut AppState, Action)
    Reducer->>Core: Query plugin registry / recompute analytics
    Core-->>Reducer: Snapshots, pace metrics, chart series
    Reducer-->>State: Apply immutable state update + emit SideEffects
    State-->>Views: Notify & re-render affected surfaces
    Reducer-->>Views: Trigger toast / notch morph / window chrome effects
```

---

## 3. Plug-and-Play Extension Points

| Extension Point | Registry File | Drop-in Folder | What Updates Automatically |
| --- | --- | --- | --- |
| **Providers** | `src/providers/registry.rs` | `src/providers/plugins/<name>.rs` | Overview, Insights (filters, colors, charts), Providers (search, drag-reorder, Guide link), Studio (all skins & readouts), Tray Popup (pager), Hot Corner |
| **Popup Skins** | `src/surfaces/popup/skins/mod.rs` | `src/surfaces/popup/skins/<name>.rs` | Studio Skins grid, Overview live preview, Tray Popup, Hot Corner Notch |
| **Taskbar Readouts** | `src/surfaces/readout/styles/mod.rs` | `src/surfaces/readout/styles/<name>.rs` | Studio Readout grid, Overview live pill, Always-on Taskbar Readout window |
| **Insights Cards** | `src/ui/pages/insights/cards/mod.rs` | `src/ui/pages/insights/cards/<name>.rs` | Insights `Cards` toggle picker, responsive 2-column reflow grid |

---

## 4. Recursive Module Tree (`src/`)

```text
src/
├── main.rs                      # CLI args (--preview), launches App + Platform host
├── app.rs                       # Shared AppModel (GPUI Global/Entity) + Action dispatcher
├── domain/                      # Pure data types (zero GPUI, zero Win32)
│   ├── quota.rs                 # QuotaWindow, QuotaSnapshot, PaceMetrics, ResetInfo
│   ├── provider.rs              # ProviderId, ProviderMeta, ConnectionState, AuthSource
│   ├── history.rs               # HistorySample, CompletedWindow, DailyBurnPoint
│   └── config.rs                # HotCornerConfig, AlertConfig, DisplayConfig, StudioConfig
├── state/                       # Procedural state management
│   ├── mod.rs                   # AppState (single source of truth)
│   ├── actions.rs               # Typed Action enum
│   ├── reducer.rs               # Pure reduce(&mut AppState, Action) -> Vec<SideEffect>
│   └── persistence.rs           # (Later) local JSON config + SQLite history store
├── providers/                   # Plug-and-play provider engine
│   ├── mod.rs                   # ProviderPlugin trait + FetchContext
│   ├── registry.rs              # Central list of registered providers
│   ├── mock.rs                  # Deterministic mock scenarios
│   └── plugins/                 # 1 file per provider (openai_codex.rs first real backend)
├── analytics/                   # Pure procedural Insights math (zero GPUI)
│   ├── burndown.rs              # Ideal pace line, velocity, wall projection, bursts
│   ├── outcomes.rs              # Completed window classification
│   ├── daily_burn.rs            # Uncapped >100% stacked daily burn + prev-week compare
│   ├── heatmap.rs               # Weekly (7x12) & real-calendar Monthly (Mon-Sun) grids
│   ├── routing.rs               # 2D Headroom vs Velocity quadrant coordinates
│   └── resets.rs                # Shared upcoming reset timeline + % pace math
├── design/                      # Design system tokens & motion engine
│   ├── tokens.rs                # Fluent Dark/Light shell palettes, spacing, radii, type
│   ├── themes.rs                # 12 curated Popup/Readout themes + Custom 5-color builder
│   ├── assets.rs                # Bundled provider logos (include_bytes!)
│   └── motion.rs                # Curves, ReducedMotion guard, FLIP & reverse-close helpers
├── ui/                          # Native GPUI views
│   ├── shell.rs                 # Frameless Win11 titlebar, caption btns, sidebar
│   ├── components/              # Reusable Fluent primitives (1 file per widget)
│   └── pages/                   # 1 folder per tab (overview, insights/cards, providers, studio, settings)
├── surfaces/                    # Floating & taskbar UI shared with previews
│   ├── popup/                   # Frame, fillets.rs (18x18 concave), skins/ (12 skins)
│   └── readout/                 # Container + overflow badge, styles/ (9 styles)
└── platform/
    └── windows/                 # tray.rs, hot_corner.rs, window_chrome.rs, notifications.rs
```

---

## 5. Phased Implementation Plan

1. **Phase A — Foundation:** `domain/`, `state/`, `providers/` (mocked), `design/` tokens + bundled logos, `ui/components/`.
2. **Phase B — Shared Surfaces:** `surfaces/popup/` (12 skins + concave fillets + pager) and `surfaces/readout/` (9 styles).
3. **Phase C — App Shell & Core Pages:** `ui/shell.rs` + `overview/`, `providers/`, `studio/`, `settings/`.
4. **Phase D — Analytics & Insights:** `analytics/` (unit-tested) + `ui/pages/insights/` (6 cards + Weekly/Monthly calendar heatmap).
5. **Phase E — Native Windows Integration:** wire `platform/windows/` to shared `AppState` (tray, 8-pos hot corner, morphing transparent notch, taskbar readout).
6. **Phase F — First Live Backend:** implement `fetch_live` in `providers/plugins/openai_codex.rs`.
