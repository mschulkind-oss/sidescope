# Changelog

What changed in each release of Sidescope, newest first.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

**Release discarded CPU heatmaps and custom chart widgets.** CPU refreshes no
longer retain old heatmaps, and removed chart cards release their drawing and
input callbacks instead of keeping themselves alive.

## [0.2.1] - 2026-12-13

### Fixed

**Complete full distribution across Homebrew and crates.io.** `0.2.1` re-runs the full release pipeline with `HOMEBREW_TAP_TOKEN` provisioned so the Homebrew tap formula and crates.io package publish alongside the GitHub release and PyPI wheel, carrying all `0.2.0` features unchanged.

## [0.2.0] - 2026-12-13

Sidescope 0.2.0 adds command-driven chart cards with headless CLI tooling, a compact dashboard layout with a CPU core heatmap, multi-mount Disk headroom meters, configurable card ordering, opt-in Wayland layer-shell docking, and `tokenbadger` AI quota tracking.

### Added

**Command-driven chart cards and headless CLI tools.** Configure custom telemetry or quota series backed by bounded shell commands, with cumulative lines, ranked bars, and sampled gauges, plus `schema`, `check`, `replay`, and one-shot `run` verbs and an authoring cookbook in [docs/chart-cookbook.md](docs/chart-cookbook.md).

**Compact dashboard layout with CPU heatmap and ordered sections.** Sidescope now organizes its cards into ordered sections with a compact layout, a CPU core heatmap, a 12-hour clock footer, and updated weather presentation.

**Configurable multi-mount Disk headroom card.** The Disk card now displays used, total, and percentage progress bars with low-headroom warnings across one or more configured mount points.

**Configurable card order and visibility.** You can now choose which cards appear and in what order, with a clear empty state when all cards are hidden.

**Opt-in Wayland layer-shell edge panel mode.** When built with the `layer-shell` feature, Sidescope can dock as an edge panel via `gtk4-layer-shell`, automatically falling back to tiled window mode when the compositor or environment does not support layer-shell.

### Changed

**Read AI quota data from `tokenbadger` with Antigravity family grouping.** AI usage cards now consume `tokenbadger quota export --json` and group Antigravity quotas by model family with refresh countdowns.

**Exact-commit pre-tag release gate.** Releases now run through a versionless `just release` workflow that proves CI on the exact commit before creating the tag and publishing artifacts.

## [0.1.1] - 2026-11-19

### Added

**Default to live mode with `doctor` and self-documenting help.** Running `sidescope` without flags now launches in live mode instead of requiring sample flags, and `sidescope doctor` checks Wayland, GTK4, and external data dependencies with actionable hints.

**User guide and crates.io trusted publishing.** Added a rewritten [README.md](README.md) with a user guide and configured automated crates.io publishing via OIDC trusted publishing on release.

## [0.1.0] - 2026-11-19

### Added

**Initial Sidescope Wayland status column prototype.** Native Rust and GTK4 status column displaying AI usage, system telemetry, and weather, with Nix, Cargo, `uvx`, and Homebrew packaging.
