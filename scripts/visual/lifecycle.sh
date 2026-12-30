#!/usr/bin/env bash
# Ownership tests use the same real headless compositor as the capture suites.
set -euo pipefail
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "$SCRIPT_DIR/lib.sh"
visual_setup_paths
# Keep Unix socket paths short even in deeply nested agent worktrees.
export TMPDIR="${YOLO_DURABLE_DIR:-$ROOT/target}/lifecycle-runtime"
mkdir -p "$TMPDIR"
visual_require_dbus "$@"
visual_init_session 1280x900
cd "$ROOT"
cargo test --test gtk_lifecycle -- --ignored --test-threads=1 --nocapture
