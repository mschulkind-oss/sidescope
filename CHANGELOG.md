# Changelog

What changed in each release of Sidescope, newest first.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

**Compact dashboard layout with CPU heatmap and ordered sections.** Sidescope now organizes its cards into ordered sections with a compact layout, a CPU core heatmap, a 12-hour clock footer, and updated weather presentation.

**Configurable multi-mount Disk headroom card.** The Disk card now displays used, total, and percentage progress bars with low-headroom warnings across one or more configured mount points.

**Configurable card order and visibility.** You can now choose which cards appear and in what order, with a clear empty state when all cards are hidden.

**Opt-in Wayland layer-shell edge panel mode.** When built with the `layer-shell` feature, Sidescope can dock as an edge panel via `gtk4-layer-shell`, automatically falling back to tiled window mode when the compositor or environment does not support layer-shell.

### Changed

**Read AI quota data from `tokenbadger` with Antigravity family grouping.** AI usage cards now consume `tokenbadger quota export --json` and group Antigravity quotas by model family with refresh countdowns.

## [0.1.1] - 2026-11-19

### Added

**Default to live mode with `doctor` and self-documenting help.** Running `sidescope` without flags now launches in live mode instead of requiring sample flags, and `sidescope doctor` checks Wayland, GTK4, and external data dependencies with actionable hints.

**User guide and crates.io trusted publishing.** Added a rewritten `README.md` with a user guide and configured automated crates.io publishing via OIDC trusted publishing on release.

## [0.1.0] - 2026-11-19

### Added

**Initial Sidescope Wayland status column prototype.** Native Rust and GTK4 status column displaying AI usage, system telemetry, and weather, with Nix, Cargo, `uvx`, and Homebrew packaging.
