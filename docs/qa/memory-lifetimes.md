---
title: Discarded GTK widgets must release their state
date: 2026-12-30
status: in-review
stage: BUILT
next: Repair the subprocess timing regression, then install and soak the repaired host binary.
---

# Discarded GTK widgets must release their state

This Heavy-track repair records research, the implementation plan, tasks, and
verification together. Source audit started against `85ca825` on December 30,
2026. No theme, layout, sampling cadence, or history window change is intended.

## Research: presentation retains discarded widgets

The host report described 1.67 GiB of resident plus swapped memory on December
24 and 3.89 GiB on December 30. These are reporter measurements, not local
measurements or a heap profile. The jail cannot reproduce the host GPU backend.
The reporter confirmed twelve logical cores with automatic CPU presentation,
custom charts enabled, and the installed build `0.1.1 (8eca7c2)`. The affected
process had already been closed before this investigation.

Source inspection found two ownership cycles (objects retaining each other so
neither can be freed):

- The [CPU heatmap](../../src/cpu_heatmap.rs) stores a drawing area in its shared
  state. The area owns drawing and input callbacks that retain the same state.
  The [dashboard](../../src/main.rs) replaces graph-containing bodies on local
  sampling updates, so discarded heatmaps can accumulate every two seconds.
- The [custom chart widget](../../src/chart_view/widget.rs) stores the plot and
  controls in shared state. Its drawing and input callbacks retain that state;
  motion and click callbacks also retain their own plot. Chart updates usually
  reuse widgets, but removing or rebuilding a chart leaves these cycles behind.

The [local sampler](../../src/dashboard.rs) bounds histories at 120 slots and
prunes absent CPU identities. [Sensor histories](../../src/sensors.rs) have
bounded slots and automatic identity retirement. [Weather](../../src/weather.rs)
keeps twelve hourly and five daily forecast entries.
[Subprocess capture](../../src/process.rs) bounds output and execution time.
The [chart runtime](../../src/chart_runtime.rs) replaces snapshots and bounds
concurrent commands. No elapsed-time-sized collection was confirmed in these
paths during this audit.

## Plan: break back references, preserve interactions

**Constraints:** discarded widgets and their callbacks must be freed without
requiring shutdown or an explicit cleanup call. Visible widgets must retain
working drawing, keyboard, pointer, tooltip, and Details behavior. Do not change
rendering to reduce memory use.

**Implementation advice:** keep strong ownership down the widget tree and use
weak references for callback references back to widgets or shared state. A weak
reference observes an object without keeping it alive. The chosen state owner
must remain alive for the entire visible widget lifetime.

Reuse the existing headless Sway environment for real GTK lifetime tests.
Observe weak references to discarded descendants, not just the outer container:
the container can be freed while a drawing area still retains itself.

## Tasks

- [x] Audit sampler bounds and GTK ownership paths independently.
- [x] Add permanent widget-lifetime regressions and observe failure before fixes.
- [x] Break heatmap and chart callback ownership cycles.
- [x] Run repeated construction/removal and visible interaction checks.
- [x] Run formatting and the full local quality gate for one coherent repair.

## Implementation and QA

> [!WARNING]
> The post-commit `just done` check failed in an existing subprocess test. The
> earlier full quality-gate pass does not erase this failure. The memory repair
> and targeted visual/lifetime tests passed; final gate acceptance is blocked
> on the separate test defect documented below.

The heatmap state now holds a weak drawing-area reference. Its callbacks can
retain state without retaining their own area. Custom chart callbacks hold weak
shared-state references; the root card remains the strong state owner. Pointer
callbacks obtain their plot from the controller rather than capturing it.

The permanent [lifetime regression](../../tests/gtk_lifecycle.rs) constructs and
discards 112 heatmaps/charts, covering twelve and thirty-two cores, both chart
styles and both widths. Sixteen widgets are mounted and receive pointer,
keyboard, and popover events; the rest exercise unmounted construction like
layout measurement. Weak references to roots and all descendants must expire.

The test-first command was:

```bash
env -u LD_LIBRARY_PATH just test-visual lifecycle
```

Before production changes, it failed with retained `cpu-heatmap`, `chart-plot`,
`chart-details`, and popover descendants (`0 passed; 1 failed`). After the fixes,
the same command passed (`1 passed; 0 failed`). The display-dependent test is
explicitly ignored by plain Cargo tests and runs in the default visual suite,
including CI. The [suite runner](../../scripts/visual-run.sh) also exposes it as
`lifecycle` for targeted verification.

The complete local quality gate passed before the repair. Independent source
review found no blockers or major defects after the repair. The integrated
lifetime and targeted visual suites passed together:

```bash
env -u LD_LIBRARY_PATH \
  SIDESCOPE_VISUAL_SCENARIOS=compact-cpu-32 \
  SIDESCOPE_CHART_SCENARIOS='charts-full charts-compact' \
  just test-visual lifecycle scenarios charts
```

Directly inspected synthetic captures (generated and ignored):

- `screenshots/stripe-scenario-compact-cpu-32-wide.png`: the heatmap remains
  visible, with its core caption and color steps.
- `screenshots/stripe-charts-full-wide-bottom.png`: chart labels and colored
  series remain visible in the full style.
- `screenshots/stripe-charts-compact-wide-bottom.png`: the compact headline,
  series, legend, and Details menu remain visible.

The integrated visual log is `screenshots/lifecycle-evidence/final-visual.log`.
The pre-commit nonvisual quality run passed:

```bash
env -u LD_LIBRARY_PATH just format
env -u LD_LIBRARY_PATH just check-ci
uvx vantage-check docs/qa/memory-lifetimes.md CHANGELOG.md
git diff --check
```

That run passed formatting, Clippy, 584 Rust tests, and all shell regressions.
Its one ignored test is the display-dependent lifecycle regression that passed
separately in the visual suite. Documentation checks also passed.
The library-path override avoids the jail's mixed system/Nix library loader;
it is not part of the application fix.

The planning index ran successfully and reported no open questions, but no
repository stage mappings are declared, so its ready/graduation lists are not
available. The [existing host-verification work](../../roadmap.md#dashboard-integration)
already covers the remaining prolonged soak; this repair does not change its
relative ordering.

## Backlog: subprocess success test can time out

After committing the memory repair, this required final command failed:

```bash
env -u LD_LIBRARY_PATH just done
```

The library test
`process::tests::successful_child_exit_stops_pipe_holding_descendant_and_keeps_output`
failed at the result assertion with `Err("Data source timed out")`; its group
finished with `113 passed; 1 failed`. Cargo stopped there, so the remaining
post-commit suites and the final clean-tree assertion did not run. An explicit
Git status check showed a clean tree before recording this failure.

The [existing test](../../src/process.rs) gives its successful shell fixture a
100 ms execution deadline, even though it allows 800 ms overall elapsed time.
It passed in the earlier complete run and failed post-commit. Neither this test
nor subprocess execution changed in the memory repair. This is a separate,
reproduced timing defect, not a green final verdict or proof of an application
regression. Scheduler delay versus process-observation ordering has not been
distinguished. No unchanged rerun was used to dismiss it.

**Next repair:** reproduce under controlled scheduling pressure, distinguish
fixture-startup time from process cleanup behavior, and add a deterministic
regression before changing either the test's timing contract or the runner.
Do not loosen the deadline without establishing which behavior it tests.
The captured output is `screenshots/lifecycle-evidence/just-done.log` (ignored).

## Limits and follow-up

The host process must be restarted with the repaired binary before its existing
retained memory can be reclaimed. A local finalization test establishes object
release, not the complete cause of a multi-day host memory increase.

Window-lifetime cleanup remains outside this recurring-refresh repair. The
main window's density and help callbacks retain ancestors, and render/chart
caches are keyed by stack identity without destruction-linked eviction. These
paths need a repeated window-construction/destruction regression; they do not
establish elapsed-time growth in one stable window.

Chart runtime control messages also use an unbounded channel. Ordinary UI
refreshes do not establish growth from this transport; deliberate producer
flooding needs separate evidence before changing its scheduling contract.
