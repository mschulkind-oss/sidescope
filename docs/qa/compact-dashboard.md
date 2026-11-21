---
title: "Compact dashboard QA"
date: 2026-11-21
status: accepted
stage: BUILT
summary: "What was observed for the compact dashboard, and what was not."
---

# Compact dashboard QA

Observed (synthetic data only): 32 cores are one heatmap row at 640 px and two rows of sixteen at 378 px; grid and hidden modes; charts-first, middle and legacy orders; compact, cumulative, DST and 24-hour chart scenarios in a private headless Sway; `charts replay` keeps the headline exact and protocol timestamps and argv identical across clock styles.

Found and fixed in review: compact cards rendered no title and logged a `Gtk-CRITICAL` per card (title was parented twice). `scripts/visual-charts.sh` now runs the compact, states and cumulative scenarios and fails on any CRITICAL or warning; a display-backed unit test asserts the title. With an explicit layout CPU floated above cards listed before it; the group is now split at the full-width CPU card, and a harness check (`CPU_LAYOUT_POSITION`) aborts on a mismatch. The narrow-width harness abort (a stale hidden-stack allocation) and the wrapping `so far` word were also fixed.

A later review found the layout-order step of the visual suite red (its config hid every provider, so the expected card never appeared) and a lone Screen-fit card beside the split CPU card at half width. Both were reproduced as failures first and fixed; the suite now also runs the display-backed compact widget test and the 32-core heatmap rows at 640 and 378 px.

Final verification. Baseline `9de4506` plus the closure commit (the harness keyboard fix, the geometry settling guard, the `Period total` title, the synthetic example and the graduated [reference](../reference/compact-dashboard.md)); the closure commit is the head the final gates ran on. Capture and geometry: `scripts/visual-charts.sh` writes `screenshots/compact-dashboard-wide.png` (640x1410) and `-narrow.png` (378x1410) from the synthetic `charts-compact-dashboard` scenario (three compact cards, 32-core heatmap, generic providers) and asserts in GTK that the first card ends inside the window, nothing is clipped or ellipsized, and each time plot is at least half its card (0.54 observed). The PNGs were read directly after the final run. The window is 25 px shorter than the output because of the panel. The demo's third-card title `Period total` is honest because the scenario reuses five-day demo data; a real two-day range is available through `calendar_days = 2`.

Visual-suite history, none erased by later greens:

- The first run was red on the harness's own height assumption (fixed). An old failure, `final-visual-red1`, was the 640x1385 versus 1410 geometry check, not Details.
- Two later full runs were red at the Details close step and one full run was green after resends. Diagnosis (private headless Sway, 6 trials per cell): the harness attached its only seat keyboard with `wtype -d 60000 'abc'`, which exits after exactly 180 s, and the full suite reaches Details about 367 s in. With no device on the seat a one-shot `wtype -k Escape` closed Details in 1 of 6 trials (the compositor sends the press before GTK binds `wl_keyboard`; only the release arrives); with a device already attached the same Escape closed Details 6 of 6 (a held non-typing device, alive at 185.5 s, and the original harness device both). The earlier 4/6 for the warm case was a probe artifact (`tail | grep -q` under `pipefail` and SIGPIPE); the corrected result is 6/6.
- A plot-level Escape handler that had been added for this was unreachable by real input (GTK's popover owns the keys while Details is open) and was removed as unsupported. No widget Escape defect was shown to exist; none is claimed fixed.
- The fix is in the harness: a non-typing virtual keyboard held for an hour (cleanup ends it), `require_keyboard` at the start of the density and chart suites and before the Details keys, and a single send of each key with a named failure and no resend. The older 180 s expiry and the 1-in-6 one-shot Escape are the measured red for the old command; the permanent guard is `require_keyboard` plus the single-send acknowledgement. Evidence is in the ignored `keyboard-investigation` directory of the build record.
- The first full run after that fix was red in a different place: `test_compact_dashboard_geometry` panicked on a transient layout during the resize (`demo-spend is clipped horizontally: x=-11 width=22 window=360`). It now measures only after the window size has held for a full tick; this guard reduces but does not prove the absence of a race, because child allocations could still be unsettled at one size. The two following full runs (`just test-visual`) exited 0.
- Other earlier reds are as recorded above (Details, layout order, lone card, heatmap rows) and each has a regression.

Gates at the final head: `just check-ci` exit 0 (565 tests passed, 0 failed) and `just test-visual` exit 0, with full logs kept. `just done` is run after the closure commit and requires a clean tree.

Known limits:

- An earlier `just done` exit 101 lost its diagnostic and did not recur; it is unexplained.
- The stale Claude observation is unconfirmed and was left untouched.
- Item 6 (previous-day overlay) is not built; `compare` is rejected. It is optional follow-up.
- Not observed in GTK: popover Info/Details text, keyboard traversal, focus survival across theme updates, accessibility tree, speech output; no real desktop or account was used.
- The Screen-fit height budget is applied per part against the whole viewport, not per group (documented in the guide); per-group fit is backlog m5 and is not investigated here.
- m4: a cumulative prefix overflow that the total does not share is untested (`CUMULATIVE_OVERFLOW_MESSAGE` branch); the headline overflow refusal preempts it.
- The unexplained first lost `just done` exit 101 stays unexplained; one earlier pre-commit `just done` failure was dirty-tree (explained). A disabled-provider fixture caused the earlier layout-order red.
