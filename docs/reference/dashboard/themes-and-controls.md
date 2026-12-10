---
title: "Built-in dashboard: themes and runtime controls"
status: accepted
stage: CURRENT
verified: 2026-12-10
verified_commit: 360bb59
covers:
  - src/theme.rs
  - src/style.css
  - src/density.css
  - src/lib.rs
  - src/main.rs
tags: [reference, dashboard, themes, controls, config]
summary: "How the closed 21-theme registry, Original CSS preservation, curated theme layouts, session-only runtime controls, and startup configuration validation work."
---

# Built-in dashboard: themes and runtime controls

**Status:** Verified 2026-12-10 against `360bb59`. MEASURED: Rust registry/config/shortcut tests and private headless Sway captures across all 21 themes at 640 px and 378 px. UNMEASURED: host serif/monospace fonts (only DejaVu Sans is installed in the Nix test environment) and physical pointer wheel scrolling on the selector. Orientation: [README](README.md).

Visual presentation is governed by a closed, compile-time registry of curated art directions (`THEMES` in `theme`) paired with an independent runtime `Density` toggle (`density`). Configuration selects predefined IDs before GTK initializes; runtime browsing changes session state only and never modifies `config.toml`.

## Closed theme registry and Original preservation

`THEMES` defines 21 curated themes, each with a lowercase ASCII slug (`id`), human display `name`, short `direction`, surface/ink/semantic palette, typography tokens, border/radius/padding/shadow geometry, Cairo `PlotStyle`, and `LayoutStyle`:

- **Original verbatim preservation.** `ORIGINAL` sits at index `0` (choice 1 of 21). `theme::css` returns `src/style.css` byte-for-byte for `original`, retaining its exact Cairo line width, grid, marker, and range values without appending override rules.
- **Alternative theme tokens.** Every non-original theme builds its stylesheet from `src/style.css` plus token-only overrides covering window/header/footer/focus surfaces, card and featured backgrounds, provider/local/remote eyebrow accents, semantic good/warning/neutral states, progress bars, buttons (including `.shortcut-close`), and popovers.
- **Six independent plot inks.** `PlotStyle::series` assigns six separate `Series` colors (`Cpu`, `Ram`, `Swap`, `Rx`, `Tx`, `Weather`) so themes can differentiate telemetry traces independently while `effective_style` in `plot` still protects dense traces from marker/dash/fill clutter (see [plots and responsive layout](plots-and-layout.md#dense-cpu-style-guard)).

## Curated component layouts

Under `Density::Comfortable`, each theme's `LayoutStyle` (`Theme.layout`) selects a cohesive component arrangement across four axes rather than exposing an independent `layout` configuration key (which `AppConfig` rejects via `#[serde(deny_unknown_fields)]`):

| Layout group | Themes | CPU | Weather | RAM / network | Card spacing |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Original | `original` | Compact | Curve and daily rows | Stacked | 0 px |
| Instrument | `terminal`, `blueprint`, `retro`, `solar`, `ember`, `cobalt`, `arcade` | Compact | 12-condition strip and 5 daily tiles | Inline | 2 px |
| Quiet | `cloud`, `minimal`, `nord`, `mint` | Roomy | 12-condition strip and 5 daily tiles | Inline | 2 px |
| Paper / Editorial | `paper` (Roomy), `editorial` (Compact) | Varies | Curve and daily rows | Stacked | 0 px |
| Display | `contrast`, `rose`, `ocean`, `orchid`, `forest`, `sand`, `noir` | Roomy | Curve and daily rows | Stacked | 4 px |

Under `Density::ScreenFit`, height-optimized packing (`density::plan`) overrides per-theme component geometry while keeping every theme's palette, typography, borders, and Cairo inks intact.

## Session-only runtime controls

The footer stays outside the scroll area and hosts the mode/revision row, live report check status, theme selector (`theme_selector`), and density toggle (`density-toggle`):

- **Theme browsing.** Users cycle themes without restarting via footer Previous/Next buttons (`‹` / `›`), keyboard brackets (`[` and `]`), a wheel controller attached **only** to the footer selector (never the dashboard scroll area), or a bounded scrollable `MenuButton` picker displaying `Name · index/21` and numbered theme entries with direction tooltips.
- **Native popup key ownership.** The capture-phase key controller (`EventControllerKey`) yields (`glib::Propagation::Proceed`) whenever the theme picker popover is visible or Ctrl/Alt/Super modifiers are held, so native popup navigation owns its keys while open and ordinary dashboard scrolling is untouched.
- **Other shortcuts.** `D` toggles `Density` (`ScreenFit` / `Comfortable`); `r` triggers a live refresh (disabled in demo mode or while a report refresh is already in flight); `?` toggles the shortcut overlay (focusing its Close button) and `Esc` closes it; scroll keys navigate the active wide or narrow scroll view.
- **Session-only state.** `ACTIVE_THEME` and `ACTIVE_DENSITY` live in thread-local cells and survive both local two-second ticks and whole-report updates. Browsing never writes `config.toml`; switching themes intentionally rebuilds card geometry (which may close open card popovers).

## Configuration validation

`parse_config_detailed` and `load_config_at` in `sidescope` read `$XDG_CONFIG_HOME/sidescope/config.toml` (falling back to `~/.config/sidescope/config.toml`) before GTK opens a window:

- Missing `config.toml` yields `AppConfig::default()` (`Density::ScreenFit`, `ORIGINAL` theme, automatic report-driven AI providers, unconfigured weather, default `hwmon` sensors, no chart sources).
- Unknown top-level or table keys fail startup (`#[serde(deny_unknown_fields)]`).
- `theme` must match an ID in `THEMES` (checked by `theme::index`); arbitrary CSS or unknown IDs are rejected.
- `density` accepts only `"screen-fit"` (default) or `"comfortable"`.
- `enabled` rejects empty or duplicate provider IDs; any non-empty unknown provider ID is accepted so the installed `ai-usagebar` remains the authority and unreported selections render as unavailable.
- `show_agy_gpt_oss` defaults to `false` and controls visibility of Antigravity's `Claude & GPT OSS` pool.

## What this layer is not

- Not a user CSS loader, theme plugin system, or persistent preferences editor.
- Not a formal WCAG contrast audit or bundled font pack (generic `Sans`, `Serif`, and `Monospace` names resolve through the host font configuration).

## What a designer can change here

Add or tune a curated theme in `THEMES` (`src/theme.rs`) by supplying all surface, ink, six-series, typography, plot, and `LayoutStyle` fields; registry tests enforce unique ASCII slug IDs, bounded tokens, stylistic distinctness, and `ORIGINAL` preservation. Never expose raw CSS or an independent `layout` config key without a design change.

## Current values

Verified at `360bb59`.

| Value | Setting | Defined in |
| :--- | :--- | :--- |
| Curated theme count | 21 (`original` at index 0) | `THEMES`, `ORIGINAL` in `theme` |
| Independent plot series inks | 6 (`Cpu`, `Ram`, `Swap`, `Rx`, `Tx`, `Weather`) | `Series`, `PlotStyle::series` in `theme` |
| Curated `LayoutStyle::card_spacing` range | 0 to 4 px | `LayoutStyle` in `theme` |
| Default `Density` | `ScreenFit` (`"screen-fit"`) | `Density` in `density`, `ACTIVE_DENSITY` in `main` |
| Theme picker scroll bounds | min width 260 px, max height 320 px | `theme_selector` in `main` |
| Config file path | `$XDG_CONFIG_HOME/sidescope/config.toml` (or `~/.config/sidescope/config.toml`) | `config_path` in `lib` |

## Where the code lives

- `theme` (`src/theme.rs`) — `Theme`, `PlotStyle`, `Series`, `LayoutStyle`, `CpuLayout`, `WeatherLayout`, `TelemetryLayout`, `ORIGINAL`, `THEMES`, `index`, `cycle`, `css`.
- `src/style.css`, `src/density.css` — base Original stylesheet and Screen-fit density stylesheet.
- `sidescope` (`src/lib.rs`) — `AppConfig`, `ConfigIssue`, `parse_config_detailed`, `load_config_at`, `config_path`.
- `main` (`src/main.rs`) — `theme_selector`, `select_theme`, `shortcut_action`, `ACTIVE_THEME`, `ACTIVE_DENSITY`.
