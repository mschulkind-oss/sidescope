---
title: "Compact dashboard tasks"
date: 2026-11-21
status: in-review
stage: BUILT
next: "Owner checks the compact dashboard on a real desktop; optional backlog below stays unbuilt until asked"
tags: [tasks, dashboard, charts]
summary: "What remains after the compact dashboard was built, verified on invented data and graduated to a reference."
---

# Compact dashboard tasks

The compact dashboard is built, reviewed, repaired and documented in the [reference](../reference/compact-dashboard.md). Evidence, every red run and every unverified limit are in the [QA record](../qa/compact-dashboard.md). The request is [recorded here](../requests/compact-dashboard.md).

## Remaining verification (needs the owner's host)

- [ ] Look at the compact dashboard at 640 and 378 px on a real Sway desktop with real accounts; the jail only has invented data.
- [ ] Listen to the accessibility tree with a screen reader; none was run.
- [ ] Reproduce the stale Claude mark beside a recent fetch time, if it recurs; it is unconfirmed and untouched, and a reproduction gets a failing regression first.

## Optional backlog (unbuilt)

- [ ] Previous-day comparison: `compare` stays rejected; the rules a later design must follow are in the [reference](../reference/compact-dashboard.md#negative-space).
- [ ] m4: a test for the cumulative prefix-overflow branch that the total does not share (`CUMULATIVE_OVERFLOW_MESSAGE`).
- [ ] m5: investigate the per-part Screen-fit budget per group.
- [ ] Observe popover Info/Details text, keyboard traversal and focus across theme updates in GTK.
