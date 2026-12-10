---
title: "Sidescope roadmap"
date: 2026-09-26
status: in-review
tags: [roadmap]
summary: "Finish the product design, then implement the custom Wayland application."
vantage:
  status-chip: true
---

# Roadmap

The built-in native dashboard is documented in the [dashboard reference](docs/reference/dashboard/README.md) with remaining [host verification](docs/qa/dashboard.md); broader product decisions remain in the linked design.

This is a routing table, not a feature catalog or a progress log. Details live in the linked documents. Order: settle the product experience and risky integration boundaries, then produce a build handoff, then implement the approved design. Remove completed work rather than recording history here.

## Dashboard integration

1. [Verify the native dashboard on the host](docs/tasks/dashboard.md) — the shipped [built-in dashboard](docs/reference/dashboard/README.md) (AI quotas/balances, Linux telemetry, Open-Meteo weather/air, 21 curated themes, and Screen-fit density) is verified on synthetic fixtures and private headless Sway only; live accounts, owner-location weather, host fonts/scaling, accessibility, and prolonged soaks remain in the [QA record](docs/qa/dashboard.md#not-established--configuration-required).
2. [Configurable multi-mount Disk meters](docs/design/disk-meters.md) — extend the built-in Disk card with configurable mountpoints and usage meter bars while keeping `/` as the zero-config default.

## Command-driven charts

1. [Verify command charts on the host](docs/tasks/command-charts.md) — the shipped charts, the headless [authoring tools](docs/reference/command-charts/authoring-tools.md) and the two quota wrappers are verified with synthetic commands and fixtures only; the real collector and producer, desktop, screen reader and unexplained visual failure remain in the [QA record](docs/qa/command-charts.md#not-verified).

## Compact dashboard

1. [Verify the compact dashboard on the host](docs/tasks/compact-dashboard.md) — built and verified on invented data only; the real desktop, accounts and screen reader remain, with the optional unbuilt backlog, in the [QA record](docs/qa/compact-dashboard.md) and the [reference](docs/reference/compact-dashboard.md).

## ▶️ Actionable

| # | Next agent action | Doc | Stops at |
| --- | --- | --- | --- |
| **1** | Verify real provider availability and refresh/credential terms for OpenRouter, DeepSeek, Claude, Codex, z.ai, Agy and Muse Code, whose reported shape differs between ai-usagebar releases; recheck [weather/air terms](docs/research/dashboard.md) before distribution and investigate mail separately | [AI source research](docs/research/ai-usage-sources.md) · [design](docs/design/sidebar.md#architecture) | Record viable sources or explicitly revise unsupported promises |
| **2** | Plan and implement remaining email (account label and unread count only), optional opt-in layer-shell edge panel mode, and runtime card-order/settings slices with tests | [Design](docs/design/sidebar.md) · [decision ledger](docs/design/sidebar.md#decision-ledger) · [readiness checklist](docs/OPEN_SOURCE_CHECKLIST.md) | `just check-ci` passes, target Sway experience is verified, and owner reviews history before publication |

## 💬 Needs you

| Question | Blocks | Until then |
| --- | --- | --- |
| [OQ-SS4: which name should the repository, crate and app ID ship under?](docs/NAME_CANDIDATES.md#OQ-SS4) | Settled | Renamed to **Sidescope** (`sidescope`, `org.mschulkind.Sidescope`) on 2026-11-18 |

No open rulings remain in the [product design](docs/design/sidebar.md#decision-ledger); [OQ-SS2](docs/design/sidebar.md#decision-ledger) (optional opt-in layer-shell edge panel mode) and [OQ-SS3](docs/design/sidebar.md#decision-ledger) (account label and unread count only) are settled.

## 🔒 Waiting

| Blocked on | Clears when |
| --- | --- |
| Host-native library/build and real Sway desktop unavailable inside this jail | Owner runs `just doctor`, `just build`, then `just dev` on their workstation and reports any output; see [QA limits](docs/qa/prototype.md#not-established) |

## 🧊 Icebox

| Candidate | Revisit when |
| --- | --- |
| Compiled third-party widget plugins | Revisit only if the [command-driven chart contract](docs/reference/command-charts/README.md) cannot serve a concrete source or interaction |

## What this file does not cover

Exploratory content lives in [widget ideas](docs/ideas/widgets.md); the provisional name and its availability evidence live in [name candidates](docs/NAME_CANDIDATES.md); publication prerequisites live in the [readiness checklist](docs/OPEN_SOURCE_CHECKLIST.md). Committed work gets a row when there is a next action; questions get a row when they gate that action; both leave when resolved.
