---
title: "A workspace dashboard built as a native Wayland application"
date: 2026-12-10
status: in-review
stage: DESIGN
next: "Plan remaining mail, optional opt-in layer-shell edge panel, and settings slices"
tags: [design, wayland]
summary: "Product architecture, experience contract, and settled design rulings for the native Wayland dashboard."
vantage:
  status-chip: true
design-audit:
  content-sha256: "0335d93672654f7a61c40be2d411e4bfb03506b0ee8474247eae426dd0e3811a"
  open-oqs: []
---

# A workspace dashboard built as a native Wayland application

**Status:** 2026-12-10 (verified against `b685c5a`). Core slices—system telemetry, hardware sensors, seven AI providers, explicit-location weather and modeled air quality, 21 curated themes, Screen-fit density, and opt-in [command-driven charts](../reference/command-charts/README.md)—are built and verified in headless Sway ([dashboard QA](../qa/dashboard.md)); email, runtime card ordering, host-desktop benchmarks, and the two owner rulings below remain open.

> **In short.** Build one purpose-made, visually polished application for the spare column beside a tiled browser. Design its card system, data boundaries, and full experience together so implementation proceeds in slices without replacing an interim product.

**Why it matters.** A compact AI-usage indicator belongs in the top bar; detailed quotas, telemetry, weather, mail, and custom charts need room and should appear only on the chosen workspace.

**The shape.** A native GTK4/libadwaita window owns layout, cards, and interaction; independent data adapters supply typed card states without controlling the window.

**Cost.** Owning a native application, data integrations, and visual polish costs more than scripting an existing panel. In return, layout, error handling, and interaction stay coherent rather than constrained by a bar framework.

**Start at [Experience](#experience)** for the intended product, then [Architecture](#architecture) for how components divide responsibility.

**Owner rulings:** [OQ-SS2](#OQ-SS2) (settled: B, explicitly opt-in), [OQ-SS3](#OQ-SS3) (settled: A).

**Reads with:** [landscape research](../research/wayland-sidebar.md) (compositor and toolkit evidence), [widget ideas](../ideas/widgets.md) (candidate cards), [command-driven charts](../reference/command-charts/README.md) (shipped local-command chart reference), [roadmap](../../roadmap.md) (sequencing and handoff).

---

## Goal and scope

Sidescope is a **custom desktop application**, not an Eww configuration or a skin for Waybar. The target is **one quarter of a 16:9 display**: 640 px beside a 1920 px browser on the owner's 2560×1440 Sway desktop. A narrower 378 px window is a stress case, not the layout target. The app draws legible cards, including graphs and imagery when they add information, and works as an ordinary Wayland application wherever the compositor supports tiling; Sway is the first environment verified, not a runtime API requirement.

A complete product needs:

- Adjustable card order and visibility across built-in and opt-in families.
- A readable column at 640 px with graceful single-column narrowing at 378 px.
- Shared refresh, timestamp, freshness, error, and privacy behavior across all cards.
- Built-in system telemetry and hardware sensors, detailed AI usage, explicit-location weather and air quality, an opt-in email summary when a viable source is chosen, and a safe extension path for custom local data.

**Designing these together does not mean claiming every provider is verified on a live host.** Supporting a remote provider follows source investigation and terms review, not guesswork.

### Non-goals

- **Not a top-bar replacement:** an existing Waybar quota module stays independent; Sidescope does not take ownership of the top bar.
- **Not an email client:** if email ships, it is an opt-in glance card, not a message viewer or inbox.
- **Not a runtime config editor:** theme and density browsing are session-only; the application never rewrites `config.toml` behind the user's back.
- **Not a plugin runtime or command sandbox:** no third-party code or scripting interpreter runs in the UI process, and user-configured chart commands run with the application's own authority.

### Principles

- **P1. Detail where it fits.** Show the primary value at a glance, then supporting context within the available width; no sideways scrolling or tiny top-bar-sized text.
- **P2. One coherent surface.** Card margins, typography, imagery, information density, interaction, and failure states follow the same visual system. Cards vary in content without looking like unrelated mini-apps.
- **P3. Honest data.** Source, last-success time, and freshness state are visible when relevant. Estimated quotas and modeled air quality are labeled as such; a failed refresh never turns cached information into a current value.
- **P4. Quiet by default.** Independent refresh schedules, no animation or polling without purpose, and no embedded browser engine unless a measured requirement justifies one.
- **P5. Private by default.** No credentials in config, logs, or card output. No automatic IP/GPS geolocation. Sensitive previews are opt-in; a glance at the desktop must not disclose message content.
- **P6. Portable core.** Rendering, configuration, and data retrieval do not depend on Sway IPC or an edge-panel protocol.

## Experience

The app launches into a usable column on the chosen workspace. The compositor decides its position and width, as it does for other tiled windows; on Sway the user tiles it to the left of the browser. The app never resizes or rearranges other windows. A Sway recipe may make launching into that workspace convenient, but the application functions without it. Multiple outputs, restarting on the same workspace, fullscreen behavior, and narrow-width limits require a target-desktop validation pass rather than a blanket portability promise.

### Layout, density, and visual system

- **Two densities, one surface:** the default [Screen-fit density](../plans/screen-fit.md) (`Density::ScreenFit` in `src/density.rs`) spans CPU across both columns, packs smaller cards into independent columns to fit the viewport height when possible, and keeps supporting context in accessible **Info**/**Details** popovers without shrinking all type or hiding real overflow; provider rows keep their reset window visible in the legend under the bar. The alternative **Comfortable** density uses masonry—independent vertical columns where each card joins the shorter column—above 500 px (`density::plan` in `src/density.rs`) and a single column in source order when narrower; genuine overflow scrolls vertically.
- **Curated themes and focus:** 21 curated themes (`src/theme.rs`) are browsable at runtime independently of density without writing to `config.toml`. The window uses a bright header/footer frame when the compositor focuses the column and returns to a quieter frame on blur without obscuring cards or adding a textual focus-status badge.
- **Explicit time spans:** every local history graph (CPU, memory/swap, network, hardware sensor temperatures) names its visible span in the card header (120 two-second slots, **4 min**, `SAMPLE_SECS` and `HISTORY_LIMIT` in `src/dashboard.rs`), with slot arithmetic in **Info** and plot tooltips; the weather curve keeps its explicit **12 hours** label.
- **Configuration, empty state, and accessibility:** non-secret preferences live in `config.toml`; invalid keys or values fail startup rather than silently falling back. Today `config.toml` narrows/orders AI cards (`enabled`), selects or hides hardware sensors (`sensors.channels = []`), enables explicit-location weather, and defines opt-in command charts. Full user-configurable card order and visibility—including an intentional empty state with configuration guidance when zero cards are enabled—remains part of the complete product contract. The interface targets a stable top-to-bottom reading order, readable contrast, keyboard navigation, meaningful labels for graphs and images, visible focus treatment, and reduced-motion behavior; host-font scaling and a screen-reader audit remain to be completed.

### Quota pacing and Antigravity pools

A quota card with both usage and elapsed-window percentages shows a marked time position on its usage bar and a labeled point difference. Over pace means a larger share of quota used than time elapsed; under pace means the reverse. The labels convey direction even without color.

The time position describes the reset window and the clock, so a card whose report states the window keeps the mark even when its reading is stale; the point difference compares that reading with the window, so a balance card, a missing time fraction, or a stale reading cannot acquire a pace verdict. If a provider supplies both an absolute reset timestamp and an exact window length, the fraction is calculated at report-check time; it is omitted when either field is absent or contradictory, and a stale reading's own `N% elapsed` prose goes out of date with the reading rather than being recomputed on its behalf.

For Antigravity, Gemini and Claude/GPT OSS are separate budgets: hide the Claude/GPT OSS pool by default and expose both of its windows through a non-secret local preference (`show_agy_gpt_oss`). Use the same `5-hour` and `Weekly` terms across quota providers, retaining pool names where two budgets would otherwise collide.

### Card states and refresh behavior

Each card shows a primary value or message, supporting detail appropriate to its data, source attribution where useful, and a last-updated indicator for live data. Loading keeps the card's footprint stable. Offline, authentication failure, permission denial, rate limit, source parse failure, and no-data states must be distinguishable where the adapter can identify them.

The last successful result remains visible with a **stale** label; a failed refresh must not silently overwrite it. If no prior success exists, show an explanatory empty or error view. Manual refresh is available without turning repeated clicks or keypresses into parallel requests, and local 2-second telemetry ticks retain unchanged remote card subtrees and open **Details**/**Info** popovers.

### Content families

| Card family | Intended information | Boundary |
| --- | --- | --- |
| System telemetry & sensors | Built-in Linux CPU and per-core traces, memory/swap, network throughput, root disk capacity, and read-only `hwmon` temperatures and fan RPM | Zero config; session-only bounded histories; no privilege escalation, driver setup, or fan/power control writes |
| AI usage | One tile per agent the local `ai-usagebar` report enables, in report order and under the agent's own name, showing provider/account label, balance or quota, reset horizon when available, timestamp, and source confidence | Follow the [seven-source investigation](../research/ai-usage-sources.md); never invent a percentage from a monetary balance or incomplete data. Muse Code reports the same Session and Weekly windows as other plans; a report carrying only custom-provider rows reads those rather than inventing a window |
| Weather & air quality | Entered location, current conditions, 12-hour and 5-day outlook, appropriate imagery, and modeled US AQI/PM2.5 | Off until explicit coordinates are configured; no IP/GPS location tracking; label air quality as modeled; respect provider terms and units |
| Email | Opt-in unread summary and account label, with explicit auth/refresh state | Disclosure level gated on [OQ-SS3](#OQ-SS3); credential store and least-privilege access required before shipping |
| Local / custom | Opt-in [command-driven charts](../reference/command-charts/README.md) (time series, time bars, ranked bars) and potential future local status cards sharing the card vocabulary | Explicit per-source config and timeouts; no arbitrary code or interpreter in the UI process; configured commands are not sandboxed and run with the app's authority |

The [ideas document](../ideas/widgets.md) ranks candidate effort, not whether these content families deserve a place in the design.

## Architecture

**Application stack:** Rust with GTK4 and libadwaita (`Cargo.toml`, `src/main.rs`) for layout, text, Cairo drawing, styling, and accessibility. GTK CSS is not web CSS. A single process with asynchronous background data work and the GTK event loop is the runtime shape; do not add an always-running helper daemon or an embedded web runtime without an observed need. This stack is validated in headless Sway, **not a claim of measured host memory superiority** until host benchmarks are recorded.

| Component | Owns | Does not own |
| --- | --- | --- |
| Window and card host | Responsive column, card order, visibility, focus, session-only theme/density state, shared state presentation | Provider authentication, quota parsing, or config writes |
| Card view | Accessible rendering of a typed result, including timestamp, freshness, and error treatment | Network requests or credential persistence |
| Data adapter | One source's settings validation, retrieval, normalization, and error classification | GTK objects, window geometry, or global card order |
| Refresh coordinator | Per-source scheduling, one in-flight request per source, manual-refresh coalescing, isolated process-group timeouts, cancellation on shutdown | Inventing provider limits or silently retrying authentication failures |
| Settings and secret storage | Non-secret local choices in `config.toml`; credentials in a platform credential store where a future adapter needs them | Publishing credentials in logs, fixtures, or exportable UI state |

### State ownership and refresh cadences

A normalized card result carries the data needed by its view, source identity, collection time, and a freshness/error state. Each adapter is the sole writer of its fetched data; the coordinator decides when to invoke it; the host owns layout, ordering, and enabled state. An adapter failure changes only its own cards.

Current built-in cadences are explicit and bounded:

- **Local telemetry & `hwmon` sensors:** 2 s polling into bounded 120-slot (4 min) in-memory histories (`SAMPLE_SECS`, `HISTORY_LIMIT`, and `HISTORY_WINDOW_SECS` in `src/dashboard.rs`).
- **AI usage (`ai-usagebar`):** 300 s (5 min) whole-report polling (`REFRESH_INTERVAL_SECS` in `src/main.rs`) plus coalesced manual refresh (`R`) and a bounded subprocess timeout, relying on `ai-usagebar`'s own caching; this is not a per-provider refresh policy or proof that 5 minutes suits every direct vendor API.
- **Weather & modeled air quality (Open-Meteo):** 1800 s (30 min) polling (`REFRESH_SECS` in `src/weather.rs`), inactive until explicit coordinates are configured.
- **Command-driven charts:** per-source `refresh_seconds` (minimum 5 s) and `timeout_seconds` (1–60 s) in isolated process groups ([command runtime](../reference/command-charts/command-runtime.md)).

For any future direct remote adapter (including email), a provider-specific rate limit overrides any generic refresh preference. Before a new adapter ships, it must define bounded default intervals with units, backoff, and cache invalidation; preferences must not permit hammering a service below its allowed interval.

### Extensibility and window placement

Built-in adapters sit behind internal interfaces. **Future custom widgets are a product requirement**, while a stable third-party plugin ABI, arbitrary code execution in the UI process, and an embedded scripting language remain out of scope. The first local command/JSON extension contract is now shipped for charts only, with explicit configuration, timeouts, and no plugin ABI: see [command-driven charts](../reference/command-charts/README.md). Evaluate whether non-chart custom cards need a broader contract only after real usage shows what the chart contract cannot serve.

Ordinary tiled-window mode is the **intended product**, not a placeholder for a panel. [Layer shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) could request reserved edge space but creates a different surface class and varies by compositor. It is not on the build path unless the owner explicitly chooses that interaction model in [OQ-SS2](#OQ-SS2).

## Alternatives and trade-offs

| Alternative | Disposition | Reason |
| --- | --- | --- |
| [Eww](https://elkowar.github.io/eww/configuration.html) or [AGS](https://aylur.github.io/ags/guide/quick-start.html) | **Useful references, not the product** | They can prototype a sidebar, but the goal is an owned application with a coherent visual and data model |
| Another native toolkit such as [Slint](https://github.com/slint-ui/slint) | **Fallback if GTK fails a concrete requirement** | Test bindings, accessibility, rendering, and memory; do not rewrite the product design merely to change toolkit |
| Browser/Electron | **Reject as a starting stack** | A permanently visible information column does not require an embedded browser; benchmark before stating numeric savings |
| Layer-shell-only panel | **Reject as the default** | Edge reservation is compositor-dependent and loses ordinary workspace-scoped tiling behavior |
| Public plugin ABI on day one | **Defer the ABI, not extensibility** | A stable contract without real integrations freezes guesses about security and data shapes; command-driven charts cover the first real extension need |

## Risks and evidence gates

| Risk | Design response / proof needed |
| --- | --- |
| No reliable AI quota API | Follow the [seven-source investigation](../research/ai-usage-sources.md); support only sources whose accuracy, permission, and freshness can be explained |
| Account access leaks | Keep credentials out of settings, logs, and fixtures; threat-review storage, logs, and screenshots before enabling email |
| Native toolkit is heavier than expected | Measure startup, idle, and refresh CPU plus process-tree proportional set size on the target host; publish methodology rather than asserting a memory target |
| Narrow column becomes cluttered | Review full-height captures with all enabled content families (including email once designed), long labels, large type, empty/error states, and overflow |
| "Generic Wayland" is overstated | Verify on the owner's Sway desktop first and another compositor before naming it supported; keep compositor-specific placement instructions separate |
| Future custom cards break UI consistency | Keep data source and card presentation separate; expand beyond [command-driven charts](../reference/command-charts/README.md) only against concrete unmet needs |

## What is deliberately unresolved

The seven AI platforms, layout dimensions, 21 curated themes, Screen-fit density, local telemetry/sensors, explicit-location weather/air, and the command-driven chart contract are now established in the tree. What remains open before the full product design is accepted and planned:

- **Owner rulings:** window placement model ([OQ-SS2](#OQ-SS2)) and email disclosure boundary ([OQ-SS3](#OQ-SS3)).
- **Live host & source verification:** real-account AI provider stability and refresh terms on the owner's machine, Open-Meteo non-commercial terms before distribution, and an email provider investigation.
- **Remaining unbuilt slices:** email card design and implementation, runtime card-order/visibility management (and zero-card empty state), host-desktop resource measurements, and a host-font/screen-reader accessibility audit.

The [roadmap](../../roadmap.md) routes these items; the [prototype sketch](../plans/prototype.md) documents only the initial AI-only slice, while [dashboard](../plans/dashboard.md), [screen-fit](../plans/screen-fit.md), and [sensors](../plans/sensors.md) record the subsequent built slices.

## Open Questions

1. **OQ-SS2: Should Sidescope stay an ordinary tiled window or add layer-shell edge reservation?**

   On Sway, an ordinary tiled window sits on one workspace beside the browser (640 px beside 1920 px) with optional `assign` and `border none` rules and needs no compositor IPC. A layer-shell surface reserves an edge across the whole output, defaults to no keyboard focus, and requires compositor-specific IPC to hide on other workspaces or fullscreen windows.

   - **A — Ordinary tiled Wayland window only.** Works on any tiling Wayland compositor with zero Sway IPC and stays scoped to the chosen workspace; the user tiles it once or adds optional Sway rules.
   - **B — Add optional layer-shell edge panel mode.** Reserves a screen edge automatically on wlroots compositors, at the cost of compositor-specific workspace tracking, focus handling, and a separate non-layer fallback for GNOME.

   <!-- vantage: oq id=OQ-SS2 leaning="A (Ordinary tiled Wayland window only) — fits a one-workspace browser column without compositor-specific IPC or edge-reservation drift." -->

   _Leaning:_ A (Ordinary tiled Wayland window only) — fits a one-workspace browser column without compositor-specific IPC or edge-reservation drift.

   **Answer:**
   > **B (Add optional layer-shell edge panel mode — explicitly opt-in only).** Stay an ordinary tiled Wayland window by default; layer-shell edge reservation is enabled only when explicitly opted in by the user.

2. **OQ-SS3: How much email information should be visible at a glance?**

   Sidescope sits in an always-visible desktop column beside the browser, where screenshots or passers-by can see the screen. An email card can show only the account label and unread count, or it can include sender and subject previews at the cost of higher privacy exposure and tighter column layout.

   - **A — Account label and unread count only.** Keeps message content off the always-visible column by default and fits cleanly at 640 px and 378 px; opening mail stays in the mail client.
   - **B — Include sender and subject previews.** Makes the column more actionable at a glance, but exposes private message metadata on screen and requires truncation and privacy controls.

   <!-- vantage: oq id=OQ-SS3 leaning="A (Account label and unread count only) — preserves default privacy on an always-visible desktop column and keeps the card compact." -->

   _Leaning:_ A (Account label and unread count only) — preserves default privacy on an always-visible desktop column and keeps the card compact.

   **Answer:**
   > **A (Account label and unread count only).** Keeps message content off the always-visible column by default and keeps the card compact.
