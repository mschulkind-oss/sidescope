---
title: "Built-in dashboard: plots and responsive layout"
status: accepted
stage: CURRENT
verified: 2026-12-10
verified_commit: 360bb59
covers:
  - src/plot.rs
  - src/density.rs
  - src/main.rs
tags: [reference, dashboard, plots, layout, gtk4]
summary: "How fixed-slot history geometry, dense CPU style guards, compact weather rendering, responsive masonry and Screen-fit packing, and incremental card reconciliation work."
---

# Built-in dashboard: plots and responsive layout

**Status:** Verified 2026-12-10 against `360bb59`. MEASURED: Rust geometry/style tests and private headless Sway visual assertions at 640 px and 378 px across all themes and densities. UNMEASURED: high-DPI/large-font host geometry and spoken screen-reader output. Orientation: [README](README.md).

All local history plots, weather forecasts, and responsive card layouts share pure geometry functions (`plot`, `density`, `pack_columns`) so Cairo drawing and unit tests use identical coordinates. The GTK host reconciles updates in place so two-second local ticks never disturb open weather `Details` or source `Info` popovers.

## Fixed-slot history geometry

`plot` computes coordinates for every local time-series trace:

- **Right-aligned fixed slots (`history_x`, `history_points`).** Every local graph maps samples onto a fixed right-aligned grid of `HISTORY_LIMIT` slots rather than stretching `0..len` across the plot width. A single sample sits at the right edge; each subsequent sample shifts older points left by one fixed slot until the ring rolls.
- **Missing slots break lines.** `history_points` and `ranged_history_points` map `None` samples to `None` coordinates. Cairo drawing breaks the path across missing slots and draws a visible point for an isolated sample; it never interpolates across gaps or fabricates zero.
- **Y domains.** CPU, RAM, and swap traces use fixed percentage domains (`0..100`). Network receive and transmit traces auto-scale to the maximum rate in their current window and state the active ceiling in the graph label (`auto Y 0–…`). Signed sensor temperature traces use `temperature_autorange` (outward-rounded 5 °C steps with a minimum 10 °C span) and `ranged_history_points`.

## Dense CPU style guard

`effective_style` in `plot` protects dense full-history traces from theme decorations that would obscure raw narrow spikes:

- When `compact` is true (all CPU traces) or sample spacing drops below the decoration threshold, `effective_style` disables point markers, dashes, and area fills, caps stroke width, and reduces grid density and opacity.
- Only visual decoration changes; sampled values, peaks, gaps, percentage bounds, and fixed X coordinates are never smoothed or downsampled. Sparse plots (such as the 12-hour weather curve) keep each theme's full marker, dash, and fill expression.
- `CpuLayout` in `theme` pairs with `core_label_parts` and `core_cell` to render logical cores either inline (`Compact`) or with header labels above wider plots (`Roomy`) in two-column grids under Comfortable density.

## Compact weather presentation

Weather cards replace generic metric lists with a bounded typed view (`WeatherDisplay`) rendered in `main`:

- **Current row.** Shows a local Cairo weather glyph (`Glyph` — drawn natively rather than relying on optional desktop icon themes), temperature, and a non-wrapping current condition label that expands into available width, end-ellipsizes only when constrained, and preserves the full condition text in tooltips and `Details`.
- **Hourly forecast.** Depending on the active theme's `WeatherLayout`, renders either a 12-slot temperature curve (`forecast_points`, preserving time positions when temperatures are `None`) with non-wrapping start/center/end axis labels in a `CenterBox`, or a 12-condition icon strip. Both provide a keyboard-reachable native `Details` popover listing all twelve hourly times, temperatures, and conditions as text (`WeatherDisplay::hourly_description`).
- **Five-day forecast.** Renders five compact range rows or range tiles (`daily_range`). Missing or inverted daily bounds display `—` without fabricating a bar; equal low/high bounds place a centered marker.

## Responsive masonry and Screen-fit packing

`main` hosts two scroll views (`wide_scroll` and `narrow_scroll`) inside an `adw::BreakpointBin` with an explicit minimum size request (since `BreakpointBin` cannot derive a minimum from responsive children):

- **Breakpoint fallback.** Above the narrow breakpoint, cards pack into two independent vertical columns; at or below the breakpoint (or if two columns cannot hold the widest non-CPU card without measuring below its minimum width), cards fall back to a single vertical column in source order.
- **Comfortable packing (`pack_columns` in `sidescope`).** Places each card into the shorter of two columns using measured heights, breaking ties to the left column for deterministic layout across redraws.
- **Screen-fit packing (`density::plan`, `choose_core_plan`, `fit_cards_layout`).** Spans the CPU card across both wide columns and packs remaining cards into two columns by measured GTK height at actual card width. Evaluates exactly two CPU core-grid candidates (broader three-cell rows vs denser four-cell rows), choosing three cells whenever the full plan fits the available viewport height and four cells otherwise. Genuine overflow (short windows, high core counts, long errors) always retains normal vertical scrolling; no card or provider budget is ever hidden or clipped to force a fit.

## Incremental card reconciliation

`render_dashboard` caches the last rendered `(ACTIVE_THEME, ACTIVE_DENSITY, width, height)` key and ordered card ID list in `RENDER_CACHE`:

- **In-place updates.** When the key and card ID topology are unchanged, `render_dashboard` skips every card whose `Card` value equals the cached snapshot and replaces only the child contents (`replace_contents`) of changed `card-<id>` containers. Unchanged remote weather and provider cards stay rooted, so open `Details` and `Info` popovers and keyboard focus survive two-second local ticks and report updates.
- **Decoupled error banner.** Provider report failures reconcile through a separate banner widget outside the card-layout invalidation key, so failure, changed error text, and recovery never detach card hosts or close open popovers.
- **Intentional full rebuilds.** Changes to theme, density, viewport dimensions (polled after allocation settles), or card ID topology trigger a full layout rebuild.

## What this layer is not

- Not a virtualized grid for hundreds of cores (64 cores are verified scrollable, not virtualized).
- Not an adaptive font shrinker; supporting text keeps a readable floor and overflows honestly to scrollbars.

## What a designer can change here

Adjust plot spacing thresholds, breakpoint widths, or column gaps in `Current values` owners. Any change to `render_dashboard` invalidation keys must preserve the `live-details` and `fit-report-details` invariants (popovers and focus surviving local ticks and report failure/recovery).

## Current values

Verified at `360bb59`.

| Value | Setting | Defined in |
| :--- | :--- | :--- |
| Forecast curve slots / daily rows | 12 hours / 5 days | `forecast_points` in `plot`, `forecast_card` in `weather` |
| Dense decoration spacing threshold | `< 6.0 px` between samples | `effective_style` in `plot` |
| Dense plot caps (compact / non-compact) | width ≤ 1.1 / 1.5 px; grid 2 / ≤ 3 rows, width ≤ 0.5 / 0.7 px, alpha ≤ 0.12 / 0.16 | `effective_style` in `plot` |
| Temperature auto-range step / min span | 5 °C (`5000` m°C) / 10 °C (`10_000` m°C) | `temperature_autorange` in `plot` |
| `BreakpointBin` minimum size / narrow threshold | 320×200 px / `max-width: 500px` | `main` |
| Wide-stack fallback measurement width | ≥ 512 px | `render_dashboard` in `main` |
| Window resize settlement poll | 250 ms | `main` |
| Column gaps (Comfortable / Screen-fit) | 12 px (`pack_columns`) / 8 px (`density::plan`), 4 px Screen-fit card gap | `pack_columns` in `lib`, `plan` in `density`, `cards_layout` in `main` |
| Screen-fit CPU core-column candidates | 3 or 4 wide; 2 narrow | `choose_core_plan` in `density`, `fit_cards_layout` in `main` |
| `CpuLayout::Compact` (core / row max / spacing) | 24 px / 32 px / 2 px | `CpuLayout` in `theme` |
| `CpuLayout::Roomy` (core / row max / spacing) | 28 px / 48 px / 6 px | `CpuLayout` in `theme` |
| Pace tick width / outline width | 4.0 px / 7.0 px | `PACE_TICK_WIDTH`, `PACE_TICK_OUTLINE_WIDTH` in `main` |

## Where the code lives

- `plot` (`src/plot.rs`) — `history_x`, `history_points`, `ranged_history_points`, `temperature_autorange`, `forecast_points`, `daily_range`, `effective_style`, `core_label_parts`, `core_cell`.
- `density` (`src/density.rs`) — `Density`, `FitPlan`, `plan`, `choose_core_plan`.
- `main` (`src/main.rs`) — `render_dashboard`, `apply_local_sample`, `fit_cards_layout`, `cards_layout`, `card_view`, `BreakpointBin` setup.
