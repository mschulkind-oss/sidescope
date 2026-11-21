---
title: "Compact dashboard tasks"
date: 2026-11-21
status: accepted
stage: BUILT
next: "Final stage: one full gate, just done and just test-visual with full logs, then mark the QA record verified"
depends-on:
  - ../design/compact-dashboard-plan.md
tags: [tasks, dashboard, charts]
summary: "Checklist for building the compact dashboard; fences, red tests, gates and commit messages are in the plan."
---

# Compact dashboard tasks

Each task is one commit with its red test first. Details, fences and gates are in the [plan](../design/compact-dashboard-plan.md); behavior is in the [design](../design/compact-dashboard.md). The two bug repairs (`a581e1e`, `d9a9d59`) are done; their regressions are acceptance coverage.

## Shared foundation (serial, one worker)

- [x] F1: `clock`, `cpu`, `layout`, card keys, validation, schema and key matrix, `ClockStyle` formatter, `PresentOptions`, CLI wiring, weather helper, mechanical struct-literal updates.
- [x] F2: pure `layout`, `cpu_cores` and grouped money interfaces; rewrite `USD`-suffix assertions.
- [x] F3: cumulative facts, overflow index, report rows and intent keys.

## Dashboard and CPU lane (after F3, parallel with the chart lane)

- [x] D1: heatmap, grid and hidden CPU views; typed `Card.cores`; keyboard and caption.
- [x] D2: ordered sections, chart band placement, density groups, 12-hour footer and weather.

## Chart presentation lane (after F3, parallel with the dashboard lane)

- [x] C1: compact face, one control, marks, ranked-row marks.
- [x] C2: plot style, measured margins, tick thinning at 640 and 378 px.
- [x] C3: cumulative line, gap marks, Details column, overflow message.

## Integration and verification (serial, after both lanes)

- [x] Synthetic compact scenarios added to `scripts/visual-charts.sh` (no-warning assertion); 640/378 px captures by the review probe.
- [x] The visual suite also runs the display-backed compact widget test, the explicit-layout order and lone-card width checks, and 32-core heatmap rows at 640 and 378 px (one and two), with 9-core, grid and hidden cases.
- [x] Docs: README, guide, example config, reference pages, QA record, roadmap.
- [ ] Full gate once, `just done` and `just test-visual`, full logs and exit codes kept; record the unexplained earlier exit 101.

## Not built

- [x] Previous-day comparison (design section 9): optional follow-up; `compare` stays rejected.
- [x] The Claude stale mark beside a recent fetch time: unconfirmed; a reproduction gets its own failing regression first.
