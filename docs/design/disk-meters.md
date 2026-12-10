---
title: "Configurable multi-mount meters for the Disk card"
date: 2026-12-10
status: accepted
stage: DECIDED
next: "Implement configurable disk mountpoints, non-root fraction math, and progressbar.meter rendering on the built-in Disk card"
tags: [design, dashboard, telemetry]
summary: "Replace the single hardcoded root-disk text rows with configurable mountpoint meters."
vantage:
  status-chip: true
---

# Configurable multi-mount meters for the Disk card

**Status:** 2026-12-10. Nothing built. Evidence verified at `b685c5a`. Settled from the external request and existing Sidescope conventions; designer decisions are marked in the [Decision Ledger](#decision-ledger) and may be overturned by the owner.

> **In short.** Replace the hardcoded root-filesystem text rows on the built-in Disk card with a configurable list of mountpoints, each rendered as a `progressbar.meter` showing percentage used and free space under `df` normal-user space semantics.

**Why it matters.** Workstations with separate storage domains (for example NVMe `/`, SATA `/forge`, and HDD `/data`) cannot watch all of them at a glance when the Disk card only queries `/` and prints plain text rows.

**The shape.** An optional `disks` list in `config.toml` feeds the local telemetry sampler, which queries `statvfs` per mount and emits one `CardMetric` with a meter fraction per mount for the existing GTK meter renderer.

**Cost.** Adds one optional config key and per-mount state retention in the local sampler; replaces the two-row `Used` / `Available` root-disk layout with one meter row per mount.

**Start at [Configuration and validation](#configuration-and-validation)**, then [Sampling, math, and failure handling](#sampling-math-and-failure-handling).

**Needs your ruling:** None.

**Reads with:** [product design](sidebar.md) (shared card and honesty principles), [hardware sensors slice](../plans/sensors.md) (sibling local-telemetry config and failure pattern), [roadmap](../../roadmap.md) (priority routing), and the verbatim request in [item-idea-39ba61c38d.txt](../ideas/item-idea-39ba61c38d.txt).

---

## Goal and non-goals

**Goal:** Let users list one or more mountpoints in `config.toml` for the built-in Disk card, defaulting to `"/"`, and render each mount as a compact usage meter (`progressbar.meter`) showing `% used` and free space using existing theme styling.

**Non-goals:**

- **No threshold colors or alerts.** Meters keep the standard fill across all themes, matching [hardware sensors](../plans/sensors.md) ("No threshold alerts").
- **No automatic mount discovery.** Only explicitly configured mounts (or the default `"/"`) are queried; `/proc/mounts` is not scanned.
- **No disk I/O throughput or history sparklines.** The card reports space usage only.
- **No external commands.** Space queries use `libc::statvfs` directly, never a `df` subprocess.
- **No per-mount separate cards.** All configured mounts render as rows inside the single built-in Disk card.

## Current state

- **Sampler:** [`src/dashboard.rs`](../../src/dashboard.rs) hardcodes `root_disk()` (`libc::statvfs("/")`) inside `Sampler::sample()` and emits two plain text metrics (`Used` and `Available`) with `fraction: None`. `disk_usage(blocks, free, available, block_size)` already computes `used = (blocks - free) * block_size` and `available = available * block_size` with checked arithmetic.
- **Configuration:** [`src/lib.rs`](../../src/lib.rs) parses `config.toml` into `AppConfig` with `#[serde(deny_unknown_fields)]` and validates every section in `parse_config_detailed`.
- **Rendering and styling:** [`src/main.rs`](../../src/main.rs) already renders a GTK `ProgressBar` with CSS class `meter` for any `CardMetric` whose `fraction` is `Some(percent)` (and `elapsed_pct` is `None`). [`src/style.css`](../../src/style.css) and all 21 themes in [`src/theme.rs`](../../src/theme.rs) already style `progressbar.meter trough` and `progressbar.meter progress`. `shows_metric_detail` keeps telemetry `detail` strings in tooltips and the Info popover rather than inline beneath each row.

## Configuration and validation

Add an optional top-level `disks` list to `AppConfig` in `config.toml` (accepting both inline array-of-tables and `[[disks]]` TOML syntax):

```toml
disks = [
  { path = "/", label = "NVMe" },
  { path = "/forge", label = "SATA" },
  { path = "/data", label = "HDD" },
]
```

Each entry is a closed table (`#[serde(deny_unknown_fields)]`) with:

- **`path` (required string):** Absolute filesystem path to query with `statvfs`.
- **`label` (optional string):** Short human-readable label for the row. When omitted, the card displays `path` directly.

### Defaults and degenerate inputs

- **Key omitted (`disks` absent):** Defaults to a single mount `[{ path = "/" }]`, preserving zero-config behavior for existing users.
- **Empty list (`disks = []`):** Intentional empty selection, matching `[sensors] channels = []` in [`src/sensors.rs`](../../src/sensors.rs). The Disk card renders `CardState::Unavailable("No disk mounts selected")` with no metrics and clears cached disk readings.
- **Invalid config fails startup:** `parse_config_detailed` rejects:
  - an empty `path`, a relative `path` (must start with `/`), a `path` containing NUL (`\0`) or any control character, or a non-root `path` with a trailing `/` (such as `"/data/"`, preventing duplicate spelling of `"/data"`);
  - duplicate `path` entries;
  - an explicit `label` that is empty after trimming, longer than 80 characters, or contains control characters.

## Sampling, math, and failure handling

### Pure decision vs. effectful shell

Keep filesystem math, formatting, and card assembly pure (operating on typed per-mount results) and isolate `libc::statvfs` behind a small helper that converts a validated `path` into a `CString` and calls `statvfs`. This allows unit tests to cover every arithmetic, formatting, partial-failure, and stale-retention path without depending on host mounts.

### Space calculation and units

For each mount's `statvfs` result:

- **`used`** and **`available`** keep the existing `disk_usage(f_blocks, f_bfree, f_bavail, f_frsize)` checked arithmetic (`used` matches `df` Used; `available` excludes root-reserved blocks).
- **`non_root_total`** *(coined here — total space usable by normal users, excluding root-reserved blocks; not total raw capacity)* = `used.checked_add(available)`.
- **`percent` (meter fraction `0..=100`):** `0` when `non_root_total == 0`, otherwise `(u128::from(used) * 100 / u128::from(non_root_total)).min(100) as u16`. When `available == 0` and `used > 0`, this reports `100%`, matching `df` `Use%`.
- **Human-readable binary units:** Format disk byte counts as `MiB` below 1 GiB, `GiB` below 1 TiB, and `TiB` at or above 1 TiB (one decimal place) so multi-terabyte volumes stay compact in narrow columns without altering `Memory` card formatting.

### Trigger, ownership, and partial failures

- **Trigger and writer:** Sampled sequentially every `SAMPLE_SECS` (2 s) on the existing local telemetry worker thread inside `dashboard::Sampler` (single writer). No new thread or timer is added.
- **Per-mount retention:** `Sampler` retains the last successful reading per configured mount path.
- **Partial failure (some mounts fail, at least one succeeds or has a prior reading):**
  - Healthy mounts show their current `% used`, free space, and `progressbar.meter`.
  - A failing mount with a prior reading keeps its last reading with `(stale)` in its value, retains its last meter fraction, sets the card state to `CardState::Stale`, and records the failing mount path and error reason in `card.note`.
  - A failing mount with no prior reading shows `value = "Unavailable"`, `fraction = None`, and `detail = "{path}: {reason}"`, and records the failure in `card.note`.
- **Total failure (all configured mounts fail with no prior readings):** Return `Err(...)` so `Sampler::retain` renders `CardState::Unavailable(...)` with the failure summary.
- **Forbidden behavior:** Never silently fall back to `"/"` when an explicit mount fails, never invent a `0%` meter for an unreadable mount, and never invoke shell commands.

## Presentation and visual compatibility

Each mount produces one `CardMetric` rendered by the existing `progressbar.meter` path in [`src/main.rs`](../../src/main.rs) (`fraction: Some(percent)`, `elapsed_pct: None`, `pace: None`):

| Field | Value | Where shown |
| :--- | :--- | :--- |
| `label` | Configured `label`, or `path` when omitted | Left side of the metric header row |
| `value` | `"{percent}% · {free} free"` (or `"{percent}% · {free} free (stale)"` / `"Unavailable"`) | Right side of the metric header row (visible in both Screen-fit and Comfortable densities) |
| `fraction` | `Some(percent)` (or `None` when never read) | GTK `ProgressBar` with CSS class `meter` |
| `detail` | `"{path} · {used} used of {non_root_total} normal-user space (df Available; excludes reserved blocks)"` (or failure detail) | Row tooltip and Info popover |

- **Card subtitle:** `"Root filesystem /"` when using the single default `"/"` mount; `"{path}"` for a single explicit mount; `"{N} configured mounts"` for multiple mounts.
- **Theme and density parity:** Reuses `progressbar.meter` rules in [`src/style.css`](../../src/style.css) and [`src/theme.rs`](../../src/theme.rs) across all 21 themes. Screen-fit and Comfortable layouts measure the card dynamically and scroll cleanly if many mounts exceed viewport height.
- **Demo and docs:** Update `demo_cards()` in [`src/dashboard.rs`](../../src/dashboard.rs) with synthetic multi-mount entries (no host-specific credentials or personal data), and document `disks` in [`config.example.toml`](../../config.example.toml), `sidescope --help` ([`src/cli.rs`](../../src/cli.rs)), and [`docs/guide.md`](../guide.md).

## Alternatives and risks

| Alternative | Disposition | Reason |
| :--- | :--- | :--- |
| One card per configured mount | **Rejected** | Multiplies card chrome in a narrow 640 px column and breaks the single Disk card identity |
| Auto-discover mounts from `/proc/mounts` | **Rejected** | Exposes virtual, bind, and container mounts as noise; explicit config is quiet and predictable |
| Shell out to `df` | **Rejected** | Spawns a process every 2 s and depends on locale/column formatting when `statvfs` is already in-process |
| Add warning/critical fill colors by `%` | **Rejected** | Unrequested threshold policy; keeping standard `progressbar.meter` fill preserves theme parity |

| Risk | Mitigation |
| :--- | :--- |
| Unmounted mountpoint directory still exists on `/` | `statvfs(path)` reports the underlying mounted filesystem (identical to `df <path>`); documented honestly rather than guessing mount-table identity |
| Many configured mounts grow the Disk card past Screen-fit height | Screen-fit measures actual card height and preserves scrolling for genuine overflow; verify with 3-mount synthetic fixture in private Sway |
| Unvalidated path bytes reach `libc::statvfs` | Config validation rejects NUL and control characters before `CString::new`; runtime helper still handles conversion failure without panicking |

## Decision Ledger

| ID | Ruling / Decision | Date | Settled in | Built |
| :--- | :--- | :--- | :--- | :--- |
| D-DM1 | Support configurable `disks = [{ path, label }]` in `config.toml`, defaulting to `"/"` when omitted. *(From external request, `sysadmin`, 2026-12-10; owner may overturn.)* | 2026-12-10 | [Configuration and validation](#configuration-and-validation) | No |
| D-DM2 | Render each mount as a `progressbar.meter` with `fraction = used / non_root_total`, `% used`, and free space using existing theme styling. *(From external request, `sysadmin`, 2026-12-10; owner may overturn.)* | 2026-12-10 | [Presentation and visual compatibility](#presentation-and-visual-compatibility) | No |
| D-DM3 | Make `label` optional (defaulting to `path`), treat `disks = []` as an intentional empty state matching `[sensors] channels = []`, and reject relative, control-char, trailing-slash, or duplicate paths at startup. *(Designer's decision; owner may overturn.)* | 2026-12-10 | [Configuration and validation](#configuration-and-validation) | No |
| D-DM4 | Retain last successful reading per mount on partial `statvfs` failure, marking failed mounts stale or unavailable while healthy mounts stay live. *(Designer's decision; owner may overturn.)* | 2026-12-10 | [Sampling, math, and failure handling](#sampling-math-and-failure-handling) | No |
| D-DM5 | Format disk space in binary units (`MiB` / `GiB` / `TiB`) and omit unrequested threshold alert colors. *(Designer's decision; owner may overturn.)* | 2026-12-10 | [Sampling, math, and failure handling](#sampling-math-and-failure-handling) | No |

---

## Work items

### Add configurable multi-mount meters to the Disk card

Today the built-in Disk card queries only the root filesystem and displays plain text rows for used and available space. On machines with separate storage domains—such as an NVMe root volume, a SATA workspace drive, and a bulk HDD—users cannot monitor each volume at a glance or scan fill levels visually. Adding an optional list of mountpoints to local configuration and rendering each mount with the shared meter bar lets users watch every storage domain inside the existing Disk card while keeping zero-config root monitoring as the default.

- **Outcomes:**
  - Parse and validate an optional list of disk mountpoints (with optional labels) in local configuration, defaulting to the root filesystem when omitted and showing an intentional empty state when explicitly empty.
  - Query each configured mountpoint for normal-user disk usage and human-readable free space, and retain per-mount stale or unavailable state independently on partial failures.
  - Render a themed usage meter bar with percentage used and free space for each mountpoint in both live and demo modes, and document the setting in the example config, CLI help, and user guide.

- **Agent Details:**
  - **Ref:** [disk-meters.md](disk-meters.md#configuration-and-validation), [disk-meters.md](disk-meters.md#sampling-math-and-failure-handling), [disk-meters.md](disk-meters.md#presentation-and-visual-compatibility)
  - **Where:** `src/lib.rs` (`AppConfig`, `parse_config_detailed`), `src/dashboard.rs` (`DiskMountConfig`, `Sampler`, `disk_usage`, byte formatting, `demo_cards`), `src/main.rs` (`start_local_sampling`), `src/cli.rs` (`help_text`), `config.example.toml`, `docs/guide.md`.
  - **Verify:** Unit tests in `src/lib.rs` and `src/dashboard.rs` covering omitted/empty/valid/invalid/duplicate `disks` configs, `non_root_total` percentage math (including zero-size and 100%-full with reserved blocks), binary unit formatting (`MiB`/`GiB`/`TiB`), and per-mount partial failure and stale retention; `just check-ci` and `just test-visual` with direct inspection of generated PNGs.

<!-- tillr: item id="item-disk-multi-mount-meters" paths="src/dashboard.rs,src/lib.rs,src/main.rs,src/cli.rs,config.example.toml,docs/guide.md" from="item-idea-39ba61c38d" prose="2" -->

- **c1:** `AppConfig` parses optional `disks = [{ path, label? }]` with `#[serde(deny_unknown_fields)]`, defaults to `"/"` when omitted, treats `disks = []` as an intentional empty state, and rejects relative, trailing-slash (non-root), NUL/control-char, empty-label, overlong-label, or duplicate paths.
- **c2:** `dashboard::Sampler` queries each configured mount via `statvfs`, computes `fraction = used / (used + available)` (`0` when `used + available == 0`) with checked arithmetic, and formats disk space in binary `MiB`/`GiB`/`TiB` units.
- **c3:** Each healthy mount emits a `CardMetric` with `fraction: Some(percent)` (rendering `progressbar.meter` under existing `src/style.css` and `src/theme.rs` styling), `value` showing `% used` and free space, and `detail` recording the mount path and `df` normal-user space breakdown.
- **c4:** Partial mount failures preserve live readings for healthy mounts, mark previously read failing mounts stale (`CardState::Stale` with failure noted), show never-read failing mounts as `Unavailable` with `fraction: None`, and return `CardState::Unavailable` when all mounts fail with no prior readings.
- **c5:** `src/main.rs` passes configured disk mounts into `dashboard::Sampler`, `demo_cards()` includes synthetic multi-mount entries, and `config.example.toml`, `src/cli.rs` (`--help`), and `docs/guide.md` document `disks`.
- **c6:** Unit tests cover config validation, `non_root_total` math, byte formatting, and partial/total failure retention, and `just check-ci` passes.
