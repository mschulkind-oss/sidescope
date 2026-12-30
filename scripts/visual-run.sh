#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
VISUAL_DIR="$ROOT/scripts/visual"
DEFAULT_SUITES=(smoke scenarios themes density charts lifecycle)
ALL_SUITES=(smoke scenarios themes density charts lifecycle layer-shell)

usage() {
  cat <<'EOF'
Usage: scripts/visual-run.sh [--list] [--with-layer-shell] [suite ...]

Suites:
  smoke        Focus transitions, 1440p/narrow captures, help overlay, keyboard scroll
  scenarios    19 synthetic scenarios (filter: SIDESCOPE_VISUAL_SCENARIOS="...")
  themes       21-theme Comfortable sweep & wrap (filter: SIDESCOPE_VISUAL_THEMES="...")
  density      15 Screen-fit density fixtures (filter: SIDESCOPE_DENSITY_SCENARIOS="...")
  charts       10 chart scenarios, compact dashboard, details & live charts (filter: SIDESCOPE_CHART_SCENARIOS="...")
  lifecycle    GTK root/descendant release across repeated card replacements
  layer-shell  Opt-in gtk4-layer-shell edge panel test (requires --features layer-shell build)

Defaults to: smoke scenarios themes density charts lifecycle (run in parallel).
Set SIDESCOPE_VISUAL_JOBS=N to control concurrency (default: min(5, nproc)).
EOF
}

if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
  usage
  exit 0
fi

if [[ "${1:-}" == "--list" ]]; then
  for s in "${ALL_SUITES[@]}"; do
    echo "$s"
  done
  exit 0
fi

suites=()
with_layer_shell=0
for arg in "$@"; do
  case "$arg" in
    --with-layer-shell)
      with_layer_shell=1
      ;;
    all)
      suites=("${DEFAULT_SUITES[@]}")
      ;;
    smoke|scenarios|themes|density|charts|lifecycle|layer-shell)
      suites+=("$arg")
      ;;
    *)
      echo "Unknown visual suite: $arg" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ ${#suites[@]} -eq 0 ]]; then
  suites=("${DEFAULT_SUITES[@]}")
fi
if [[ "$with_layer_shell" == 1 ]]; then
  suites+=(layer-shell)
fi

if [[ ${#suites[@]} -eq 1 ]]; then
  s="${suites[0]}"
  echo "[visual] running $s..."
  t0=$(date +%s)
  bash "$VISUAL_DIR/$s.sh"
  t1=$(date +%s)
  echo "[visual] $s passed ($((t1 - t0))s)"
  exit 0
fi

nproc_val=$(nproc 2>/dev/null || echo 4)
max_jobs=${SIDESCOPE_VISUAL_JOBS:-$(( nproc_val < 5 ? nproc_val : 5 ))}
if [[ "$max_jobs" -lt 1 ]]; then max_jobs=1; fi

log_dir=$(mktemp -d)
cleanup() {
  rm -rf "$log_dir"
}
trap cleanup EXIT INT TERM

declare -A pids=()
declare -A starts=()
declare -a running=()

wait_one() {
  local pid=$1 suite=$2
  local rc=0
  wait "$pid" || rc=$?
  local t1 elapsed
  t1=$(date +%s)
  elapsed=$((t1 - starts[$suite]))
  if [[ "$rc" -eq 0 ]]; then
    echo "[visual] PASS $suite (${elapsed}s)"
  else
    echo "[visual] FAIL $suite (${elapsed}s, exit $rc)" >&2
    echo "=== Output from failed suite: $suite ===" >&2
    cat "$log_dir/$suite.log" >&2
  fi
  return "$rc"
}

failed=0
for suite in "${suites[@]}"; do
  while [[ ${#running[@]} -ge "$max_jobs" ]]; do
    next_running=()
    reaped=0
    for r in "${running[@]}"; do
      if ! kill -0 "${pids[$r]}" 2>/dev/null; then
        wait_one "${pids[$r]}" "$r" || failed=1
        reaped=1
      else
        next_running+=("$r")
      fi
    done
    running=("${next_running[@]}")
    if [[ "$reaped" -eq 0 ]]; then
      sleep 0.1
    fi
  done

  starts[$suite]=$(date +%s)
  bash "$VISUAL_DIR/$suite.sh" > "$log_dir/$suite.log" 2>&1 &
  pids[$suite]=$!
  running+=("$suite")
  echo "[visual] started $suite (pid ${pids[$suite]})"
done

for r in "${running[@]}"; do
  wait_one "${pids[$r]}" "$r" || failed=1
done

if [[ "$failed" -ne 0 ]]; then
  exit 1
fi
echo "[visual] all ${#suites[@]} suites passed."
