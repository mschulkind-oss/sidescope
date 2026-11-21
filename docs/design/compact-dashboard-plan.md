---
title: "Compact dashboard plan seed"
date: 2026-11-21
status: draft
tags: [plan, dashboard, charts, cpu, clock]
summary: "Settled decisions, invariants and required proofs from the compact dashboard design, as the starting material for the implementation plan."
---

# Compact dashboard plan seed

This seed holds only what the [design](compact-dashboard.md) settled. The design takes precedence wherever this seed is shorter or differs. It is not a completed plan: surveying the tree, naming files and sizing tasks belong to the plan. Requirements are in the [request](../requests/compact-dashboard.md); current-code facts are in the [research](../research/compact-dashboard.md).

## Baseline

- Start from `d9a9d59`. The quota-label repair (`a581e1e`) and the open-interval repair (`d9a9d59`) are done; their regressions stay green and are part of final review.
- Not built: every item below, including the 12-hour clock.
- Not in scope: previous-day comparison (design section 9), the unconfirmed stale mark, any producer, wire, source or mapping change, and configuration reload.

## Settled decisions

| Id | Decision |
| :--- | :--- |
| D1 | `clock = "12h" \| "24h"`, default `12h`; one pure `ClockStyle` passed as presentation options; existing public signatures stay and render the default |
| D2 | 12-hour forms: unpadded hour, `12 AM` midnight, `12 PM` noon, fraction before the meridiem, offset and date kept, literal `AM`/`PM`, no locale formatting |
| D3 | Clock applies to chart axes, readouts, ranges, Info, Details, CLI `display` and text, footer, weather; never to producer prose, argv or machine timestamps |
| D4 | `cpu.cores = "auto" \| "grid" \| "heatmap" \| "hidden"`, default `auto`: grid up to eight cores, heatmap above |
| D5 | Heatmap: typed per-core latest reading, balanced rows of cells at least 16 px, unsampled distinct from 0%, one focusable widget with a caption readout, full accessible description |
| D6 | `layout`: ordered typed section ids (`providers`, a provider id, built-in card ids, `charts`); absent means legacy order; unlisted means hidden; empty, unknown and duplicate are errors; an empty listed section is valid |
| D7 | Order and hiding never change what is collected or run |
| D8 | The chart section stays one named widget, repositioned not recreated; cards before and after it pack as separate density-plan groups |
| D9 | `chart_cards[].style = "full" \| "compact"`, default `full`, per card only; `plot_height` 48 to 400, default 120, not for ranked bars |
| D10 | Compact face: title, large value with one typed mark, one icon control, plot, optional one-line legend; caption, footnote and mark key move to Info; readout drawn in the plot margin |
| D11 | Marks: none (exact), `so far`, `≥`, trailing `*`, `—` for no value; estimate stays in Info; stale badge, banners and messages stay on the face |
| D12 | One `MenuButton` opening one popover with Details and Info pages; plot Return or space opens Details |
| D13 | Grouping commas in the exact string; `USD` as a `$` prefix from a closed unit table; other units keep the suffix; ticks gain the symbol |
| D14 | Ranked rows `$500  36%`; a mark only on rows that are truly not complete; explained once in Info |
| D15 | Plot style is a pure input to `draw_plot`; compact is 12 pt with measured margins; time ticks thin by measured width in both styles |
| D16 | `accumulate = true`: time-series, interval-total metric, summary `sum`; prefix sums with quality and bound live in facts beside untouched cells |
| D17 | Cumulative points at interval ends; open interval at collected-through or now; unknowns show a gap marker and a dashed known-subtotal line; overflow stops the line with a visible message |
| D18 | Previous-day comparison is a follow-up; no `compare` key exists |

## Invariants

- No arithmetic in the renderer; `f64` only for geometry and the decimal-places threshold.
- A missing, unsampled or null value never displays as zero.
- Every face state keeps its full wording in Info and the accessible name; the window and the CLI share `present_card`.
- Machine timestamps, argv and source requests are byte-identical under both clock styles.
- No global or environment state for presentation options.
- Focus, selection and open popovers survive data, theme and density updates.
- Existing tests and historical failure records are preserved; each new bug found gets a witnessed failing regression first.

## Dependency order

1. Presentation options and clock, since every later text surface uses them.
2. Money and count formatting.
3. Configuration keys and validation for `cpu`, `layout` and the card keys.
4. CPU modes.
5. Ordered sections.
6. Compact card face and plot style.
7. Cumulative facts, line and Details column.

Steps 4, 5 and 7 are independent of each other once 3 lands.

## Required proofs

| Area | Proof |
| :--- | :--- |
| Clock | Noon, midnight, seconds, fractions, zone offset, repeated and skipped daylight-saving hour, both styles; default-signature output is 12-hour; report machine fields unchanged |
| Fit | Axis, header and ranked rows at 640 and 378 px in both clock styles, by measurement and by opened captures |
| Config | Each key's default, each rejection with its key path, a legacy file unchanged |
| CPU | 8, 9 and 32 cores; one and two heatmap rows; unsampled cell; keyboard readout; density budgets |
| Layout | Charts first, charts among built-ins, hidden section still collecting, provider id with `providers`, focus and open Details across an update |
| Compact | Every state row of design section 6.2 in the model and the CLI `display` block |
| Formatting | Grouping at 999, 1,000 and 24 integer digits; negative; below threshold; non-USD unit |
| Cumulative | Endpoint equals summary exactly; missing, partial, leading-unknown, hole, open interval, overflow; gauge rejected |

Permanent fixtures and captures use invented data only.

## Gate evidence

- Capture complete stdout, stderr and the exit code of every gate run in the durable evidence directory; never truncate a failing run.
- An earlier `just done` run exited 101 and its diagnostic was lost; a later run passed. That failure is unexplained. Final QA records it as such and diagnoses any recurrence.
- Fast scoped tests during work; the full applicable gate once before landing, including the visual suite with captures opened and judged.

## To confirm while planning

Assumptions A1 to A6 in design section 11. A finding that contradicts one changes mechanics in the plan; a finding that would change decided behavior returns to the design.
