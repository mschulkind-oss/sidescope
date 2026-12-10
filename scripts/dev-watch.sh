#!/usr/bin/env bash
# Rebuild a live window after a full second without source edits.
set -euo pipefail
# The jail blocks `find` (recursive-search guard); its shim both drowns the
# watcher in warnings and hides src changes, so walk src with globstar.
shopt -s globstar nullglob
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
TARGET=${CARGO_TARGET_DIR:-"$ROOT/target"}
app_pid=
watcher_pids=()
watch_tmp=
cleanup() {
  local pid
  for pid in "${watcher_pids[@]}"; do
    kill "$pid" 2>/dev/null || :
  done
  for pid in "${watcher_pids[@]}"; do
    wait "$pid" 2>/dev/null || :
  done
  watcher_pids=()
  if [[ -n "$watch_tmp" ]]; then
    rm -rf "$watch_tmp"
    watch_tmp=
  fi
  if [[ -n "$app_pid" ]]; then
    kill "$app_pid" 2>/dev/null || :
    wait "$app_pid" 2>/dev/null || :
    app_pid=
  fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

snapshot() {
  local path
  local -a files=()
  for path in src/**/* Cargo.toml Cargo.lock build.rs; do
    if [[ -f "$path" ]]; then files+=("$path"); fi
  done
  if (( ${#files[@]} == 0 )); then return; fi
  stat -c '%n %y %s' -- "${files[@]}" | LC_ALL=C sort
}

rebuild() {
  echo 'Building Sidescope…'
  if ! cargo build; then
    echo 'Build failed; keeping the previous window open until the next edit.' >&2
    return
  fi
  if [[ -n "$app_pid" ]]; then
    kill "$app_pid" 2>/dev/null || :
    wait "$app_pid" 2>/dev/null || :
    app_pid=
  fi
  "$TARGET/debug/sidescope" --live & app_pid=$!
  echo 'Live window restarted. Watching src/, Cargo.toml, Cargo.lock and build.rs (1s cooldown).'
}

watch_inotify() {
  watch_tmp=$(mktemp -d)
  local fifo="$watch_tmp/events.fifo"
  mkfifo "$fifo"
  # Hold the FIFO open read/write so writer restarts or partial closes never
  # cause spurious EOFs in the main loop.
  exec 4<>"$fifo"

  inotifywait -m -r -q \
    -e modify,close_write,moved_to,moved_from,create,delete \
    --format '%w%f' src >&4 &
  watcher_pids+=($!)

  (
    root_watch_pid=
    trap '[[ -n "$root_watch_pid" ]] && kill "$root_watch_pid" 2>/dev/null || :' EXIT TERM INT
    exec 5< <(
      inotifywait -m -q \
        -e modify,close_write,moved_to,moved_from,create,delete \
        --format '%w%f' .
    )
    root_watch_pid=$!
    while IFS= read -r path <&5; do
      case "$path" in
        Cargo.toml|./Cargo.toml|Cargo.lock|./Cargo.lock|build.rs|./build.rs)
          printf '%s\n' "$path" >&4
          ;;
      esac
    done
  ) &
  watcher_pids+=($!)

  while IFS= read -r _ <&4; do
    while IFS= read -r -t 1 _ <&4; do :; done
    rebuild
  done
}

watch_poll() {
  local last current now deadline=0
  last=$(snapshot)
  while :; do
    sleep 1
    current=$(snapshot)
    now=$(date +%s%3N)
    if [[ "$current" != "$last" ]]; then
      last=$current
      deadline=$((now + 1000))
    fi
    if (( deadline > 0 && now >= deadline )); then
      deadline=0
      rebuild
    fi
  done
}

rebuild
if [[ -z "${SIDESCOPE_DEV_WATCH_POLL:-}" ]] && command -v inotifywait >/dev/null 2>&1; then
  watch_inotify
else
  watch_poll
fi
