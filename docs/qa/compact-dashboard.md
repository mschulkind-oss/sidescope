---
title: "Compact dashboard QA"
date: 2026-11-21
status: accepted
stage: VERIFIED
summary: "What was observed for the compact dashboard, and what was not."
---

# Compact dashboard QA

Observed (synthetic data only): 32 cores are one heatmap row at 640 px and two rows of sixteen at 378 px; grid and hidden modes; charts-first, middle and legacy orders; compact, cumulative, DST and 24-hour chart scenarios in a private headless Sway; `charts replay` keeps the headline exact and protocol timestamps and argv identical across clock styles.

Found and fixed in review: compact cards rendered no title and logged a `Gtk-CRITICAL` per card (title was parented twice). `scripts/visual-charts.sh` now runs the compact, states and cumulative scenarios and fails on any CRITICAL or warning; a display-backed unit test asserts the title. With an explicit layout CPU floated above cards listed before it; the group is now split at the full-width CPU card, and a harness check (`CPU_LAYOUT_POSITION`) aborts on a mismatch. The narrow-width harness abort (a stale hidden-stack allocation) and the wrapping `so far` word were also fixed.

Known limits:

- An earlier `just done` exit 101 lost its diagnostic and did not recur; it is unexplained.
- The stale Claude observation is unconfirmed and was left untouched.
- Item 6 (previous-day overlay) is not built; `compare` is rejected. It is optional follow-up.
- Not observed in GTK: popover Info/Details text, keyboard traversal, focus survival across theme updates, accessibility tree.
- Each group is fitted to the viewport separately (documented in the guide).
- A cumulative prefix overflow that the total does not share is untested (`CUMULATIVE_OVERFLOW_MESSAGE` branch).
