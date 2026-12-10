---
title: "Built-in dashboard: orientation"
status: accepted
stage: CURRENT
verified: 2026-12-10
verified_commit: 360bb59
covers:
  - src/lib.rs
  - src/dashboard.rs
  - src/weather.rs
  - src/plot.rs
  - src/process.rs
  - src/theme.rs
  - src/density.rs
  - src/main.rs
tags: [reference, dashboard, telemetry, weather, themes]
summary: "What Sidescope's built-in dashboard shows, the invariants that shape it, how data flows from local and remote sources into themed responsive cards, and which page answers which question."
---

# Built-in dashboard: orientation

**Status:** Verified 2026-12-10 against `360bb59`. MEASURED: Rust unit/CLI suites and private headless Sway visual and geometry suites on synthetic fixtures across all 21 themes and both densities. UNMEASURED: live authenticated `ai-usagebar` accounts, owner-configured Open-Meteo requests, host serif/monospace fonts, high-DPI/large-font scaling, screen-reader output, and prolonged live-source soaks. See [what is not established](#what-is-not-established).

Sidescope's built-in dashboard renders three independent card groups inside one ordinary Wayland window: AI usage quotas and balances read from `ai-usagebar`, zero-config Linux local telemetry (CPU and per-logical-core histories, memory and swap, network throughput, root disk capacity, and `hwmon` sensors), and opt-in Open-Meteo weather and modeled air quality. Each source refreshes on its own cadence off the GTK main thread, retains its last good reading as stale on failure, and renders through a shared responsive card host styled by a closed registry of curated themes.

## Vocabulary

- **Card** — one visual panel in the dashboard (`Card` in `sidescope`) representing a single AI provider, local telemetry subsystem, or remote weather/air source. Not a command-driven chart card, which lives in a separate opt-in section ([command charts](../command-charts/README.md)).
- **Report-driven inventory** — the rule that the installed `ai-usagebar usage --json` output defines which AI provider cards exist, in report order; an optional `enabled` list in `config.toml` narrows that set and renders any named but unreported provider as unavailable.
- **Fixed-slot history** — a bounded in-memory ring of nominal two-second sample slots (`History` in `dashboard`) aligned to the right edge of every local graph. Warm-up leaves unused space on the left rather than stretching early points across the full width, and failed reads insert explicit missing slots rather than zeros.
- **Curated theme** — one entry in the closed theme registry (`THEMES` in `theme`) combining surface/ink palette, typography, card geometry, Cairo plot styling, and a `LayoutStyle` for Comfortable density. Not user-supplied CSS.
- **Density** — an independent layout mode (`Density` in `density`), either `ScreenFit` (measured height-optimized packing with a full-width CPU card) or `Comfortable` (each theme's curated component layout). Genuine overflow scrolls in either mode.

## Principles and invariants

- **P1. No credentials, no silent location.** Sidescope reads no API keys or account files itself; AI cards consume normalized JSON from `ai-usagebar` with inherited environment, and `curl` always passes `--disable` first so ambient `.curlrc` files are ignored. Weather and air quality make zero network requests until `[weather]` is explicitly configured with coordinates, place, and units; location is never inferred via IP or GPS.
- **P2. Missing is not zero, and history is never invented.** Failed local reads, reset or hotplugged counters, and null forecast entries break lines or display `—` rather than fabricating zero. Balance-only providers never receive synthetic daily spend history derived from balance changes, and OpenRouter's consumed-credit comparison prose is never misread as remaining balance.
- **P3. Independent sources, bounded work, honest staleness.** Local sampling, AI report subprocesses, and remote weather fetches run off the GTK main thread under finite time and output limits in isolated process groups. A failure in one source marks only that source stale while retaining its last successful card; unchanged remote and provider subtrees stay rooted across local ticks so open `Details` and `Info` popovers and keyboard focus survive.
- **P4. Honest layout and session-only controls.** Theme and density switching are session-only and never write `config.toml`. `Original` preserves its exact base stylesheet verbatim; Screen-fit packs cards by real GTK measurements without hiding cards, dropping budgets, or suppressing overflow scrollbars.

## How data becomes cards

```mermaid
flowchart LR
    Usage["ai-usagebar usage --json"] --> Lib["Report normalizer (lib)"]
    Proc["Linux /proc & statvfs"] --> Local["Local sampler (dashboard)"]
    Meteo["Open-Meteo HTTPS (curl --disable)"] --> Weather["Weather & air parsers (weather)"]
    Lib --> Merge["DashboardData (main)"]
    Local --> Merge
    Weather --> Merge
    Merge --> Reconcile["Incremental card reconciler (main)"]
    Plot["Slot & style math (plot)"] --> Reconcile
    Theme["Closed theme registry (theme)"] --> Reconcile
    Density["Height planner (density)"] --> Reconcile
    Reconcile --> GTK["Responsive GTK4 masonry / narrow stack"]
```

Three boundaries keep the dashboard testable without a display:

1. Parsing, delta math, history bounds, weather validation, plot coordinates, and layout planning live in pure Rust modules (`lib`, `dashboard`, `weather`, `plot`, `theme`, `density`) that never construct GTK widgets.
2. Subprocess execution is isolated behind `process` (`output` and `json_url`), which enforces process-group termination, timeouts, and output bounds off the main thread.
3. The GTK host (`main`) reconciles `DashboardData` against `RENDER_CACHE`, replacing only changed card bodies when viewport dimensions, theme, density, and card ID topology are unchanged.

## Which page answers which question

| Question | Page |
| :--- | :--- |
| How are AI reports, Linux local telemetry, Open-Meteo weather/air, and subprocess bounds parsed and retained? | [Sources and local telemetry](sources-and-telemetry.md) |
| How do 120-slot graphs, dense CPU style guards, compact weather views, responsive packing, and incremental updates work? | [Plots and responsive layout](plots-and-layout.md) |
| What is in the 21-theme registry, how do curated layouts and runtime controls behave, and what does `config.toml` validate? | [Themes and runtime controls](themes-and-controls.md) |

## What the dashboard is not

- Not a credential manager, API client for AI vendors, or persistent metrics database. Local histories live only in session memory.
- Not a live air-quality sensor reader (PurpleAir is not implemented; Open-Meteo / CAMS air quality is modeled and labeled as such).
- Not an email client, settings editor, or compiled plugin host. Custom data sources use the opt-in [command-driven chart subsystem](../command-charts/README.md).
- Not a layer-shell edge panel in the current build; Sidescope opens one ordinary tiled Wayland window (optional opt-in layer-shell mode is designed in [product design](../../design/sidebar.md#extensibility-and-window-placement) and unbuilt).

## What is not established

- **Host-live accounts and weather.** No authenticated `ai-usagebar` account capture, five-minute live polling soak, or owner-location Open-Meteo request was performed in this environment; all remote parsing and visual checks use synthetic fixtures.
- **Host typography, scaling, and accessibility.** Private headless Sway runs with DejaVu Sans at default scale and test-bus accessibility disabled; host serif/monospace fonts, high-DPI/large-font geometry, physical pointer wheel scrolling on the selector, and spoken screen-reader output remain unverified.
- **Target-host resource soak.** Very high core counts are not virtualized (64-core geometry and scrolling are verified synthetically); prolonged multi-hour host CPU/memory usage remains unmeasured.

Open host verification is tracked in [dashboard tasks](../../tasks/dashboard.md), [dashboard QA](../../qa/dashboard.md#not-established--configuration-required), and the [roadmap](../../../roadmap.md).

## Related documents

- [Command-driven charts](../command-charts/README.md) — opt-in generic chart subsystem sharing `process`.
- [Dashboard QA](../../qa/dashboard.md) and [dashboard tasks](../../tasks/dashboard.md) — synthetic test observations, visual measurements, and remaining host checks.
- [User guide](../../guide.md) and [example configuration](../../../config.example.toml) — end-user setup and TOML reference.
- [Product design](../../design/sidebar.md) — accepted product architecture and settled rulings (including remaining unbuilt slices for email, optional opt-in layer-shell edge panel mode, and runtime card ordering).
