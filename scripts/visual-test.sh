#!/usr/bin/env bash
# Backward-compatible entry point for the split headless Wayland visual suites.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

if [[ "${SIDESCOPE_VISUAL_DENSITY_ONLY:-0}" == 1 ]]; then
  exec bash "$ROOT/scripts/visual-run.sh" density
fi
if [[ "${SIDESCOPE_VISUAL_CHARTS_ONLY:-0}" == 1 ]]; then
  exec bash "$ROOT/scripts/visual-run.sh" charts
fi
if [[ "${SIDESCOPE_VISUAL_LIVE_STUB:-0}" == 1 || "${SIDESCOPE_VISUAL_AGY:-0}" == 1 || -n "${SIDESCOPE_VISUAL_CONFIG:-}" ]]; then
  exec bash "$ROOT/scripts/visual-run.sh" smoke
fi

exec bash "$ROOT/scripts/visual-run.sh" "$@"
