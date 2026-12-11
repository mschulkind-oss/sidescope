#!/usr/bin/env bash
# Shared headless Sway, private D-Bus, and event-driven polling helpers for
# sidescope visual test suites.

visual_setup_paths() {
  ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
  CAPTURE=${SIDESCOPE_VISUAL_OUT:-$ROOT/screenshots/stripe.png}
  mkdir -p "$(dirname "$CAPTURE")"
  export SIDESCOPE_VISUAL_GEOMETRY=1

  if [[ -z "${BIN:-}" ]]; then
    if [[ -n "${CARGO_TARGET_DIR:-}" && -x "$CARGO_TARGET_DIR/debug/sidescope" ]]; then
      BIN="$CARGO_TARGET_DIR/debug/sidescope"
    elif [[ -n "${IN_NIX_SHELL:-}" && -x "$ROOT/target/nix/debug/sidescope" ]]; then
      BIN="$ROOT/target/nix/debug/sidescope"
    elif [[ -x "$ROOT/target/host/debug/sidescope" ]]; then
      BIN="$ROOT/target/host/debug/sidescope"
    else
      BIN="$ROOT/target/debug/sidescope"
    fi
  fi
  if [[ ! -x "$BIN" ]]; then
    echo "sidescope binary not found at $BIN" >&2
    exit 1
  fi

  # Nix stores GTK schemas outside the normal XDG data search path.
  local gtk_prefix schemas
  gtk_prefix=$(pkg-config --variable=prefix gtk4 2>/dev/null || true)
  if [[ -n "$gtk_prefix" ]]; then
    for schemas in "$gtk_prefix"/share/gsettings-schemas/*/glib-2.0/schemas; do
      if [[ -f "$schemas/gschemas.compiled" ]]; then
        export GSETTINGS_SCHEMA_DIR="$schemas"
        break
      fi
    done
  fi
  export GTK_A11Y=${GTK_A11Y:-none}
  export NO_AT_BRIDGE=${NO_AT_BRIDGE:-1}
}

visual_require_dbus() {
  if [[ "${SIDESCOPE_VISUAL_IN_DBUS:-0}" != 1 ]]; then
    local bus_config
    bus_config=$(mktemp)
    cat > "$bus_config" <<'BUS'
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow user="*"/>
    <allow own="*"/>
    <allow send_destination="*"/>
    <allow receive_sender="*"/>
  </policy>
</busconfig>
BUS
    dbus-run-session --config-file="$bus_config" -- env SIDESCOPE_VISUAL_IN_DBUS=1 bash "$0" "$@" || rc=$?
    rm -f "$bus_config"
    exit "${rc:-0}"
  fi
}

visual_cleanup() {
  local rc=$?
  set +e
  if [[ "$rc" -ne 0 ]]; then
    if [[ -n "${LAST_LOG:-}" && -s "${LAST_LOG:-}" ]]; then
      echo "=== Failed visual log ($LAST_LOG) ===" >&2
      tail -n 60 "$LAST_LOG" >&2
    elif [[ -n "${RUNTIME:-}" && -s "$RUNTIME/app.log" ]]; then
      echo "=== Failed visual log ($RUNTIME/app.log) ===" >&2
      tail -n 60 "$RUNTIME/app.log" >&2
    fi
  fi
  for pid_var in app_pid kb_pid browser_pid sway_pid; do
    local pid="${!pid_var:-}"
    if [[ -n "$pid" ]]; then
      kill "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
  done
  if [[ -n "${RUNTIME:-}" && -d "${RUNTIME:-}" ]]; then
    rm -rf "$RUNTIME"
  fi
  return "$rc"
}

visual_init_session() {
  local sway_res="${1:-2560x1440}"
  RUNTIME=$(mktemp -d)
  export XDG_RUNTIME_DIR="$RUNTIME"
  export XDG_CONFIG_HOME="$RUNTIME/config"
  export XDG_CACHE_HOME="$RUNTIME/cache"
  export XDG_STATE_HOME="$RUNTIME/state"
  mkdir -p "$XDG_CONFIG_HOME/sidescope" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$RUNTIME/bin"
  export PATH="$RUNTIME/bin:$PATH"

  app_pid=""
  kb_pid=""
  browser_pid=""
  sway_pid=""
  LAST_LOG="$RUNTIME/app.log"
  trap visual_cleanup EXIT INT TERM

  unset WAYLAND_DISPLAY SWAYSOCK
  export XDG_CURRENT_DESKTOP=sway
  chmod 700 "$RUNTIME"

  cat > "$RUNTIME/sway.conf" <<EOF
output HEADLESS-1 mode $sway_res
output HEADLESS-1 bg #101720 solid_color
focus_follows_mouse no
EOF

  WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$RUNTIME/sway.conf" > "$RUNTIME/sway.log" 2>&1 &
  sway_pid=$!

  local i sock
  for i in $(seq 1 100); do
    for sock in "$RUNTIME"/wayland-*; do
      if [[ -S "$sock" ]]; then
        WAYLAND_DISPLAY=$(basename "$sock")
        export WAYLAND_DISPLAY
        break 2
      fi
    done
    if ! kill -0 "$sway_pid" 2>/dev/null; then
      cat "$RUNTIME/sway.log" >&2
      return 1
    fi
    sleep 0.05
  done
  if [[ -z "${WAYLAND_DISPLAY:-}" ]]; then
    echo "Wayland socket did not appear" >&2
    cat "$RUNTIME/sway.log" >&2
    return 1
  fi

  for i in $(seq 1 100); do
    for sock in "$RUNTIME"/sway-ipc.*.sock; do
      if [[ -S "$sock" ]]; then
        SWAYSOCK="$sock"
        export SWAYSOCK
        break 2
      fi
    done
    sleep 0.05
  done
  if [[ -z "${SWAYSOCK:-}" ]]; then
    echo "Sway IPC socket did not appear" >&2
    cat "$RUNTIME/sway.log" >&2
    return 1
  fi

  # Persistent virtual keyboard holder so GTK receives active toplevel state.
  wtype -s 3600000 -k Shift_L > "$RUNTIME/keyboard.log" 2>&1 &
  kb_pid=$!
  for i in $(seq 1 20); do
    if ! kill -0 "$kb_pid" 2>/dev/null; then
      echo "Virtual keyboard holder exited unexpectedly" >&2
      cat "$RUNTIME/keyboard.log" >&2
      return 1
    fi
    if [[ $(swaymsg -t get_inputs | jq '[.[] | select(.type == "keyboard")] | length' 2>/dev/null || echo 0) -ge 1 ]]; then
      break
    fi
    sleep 0.05
  done

  # Placeholder tiled window so Sway can resize Sidescope to 640px / 378px.
  "$BIN" --browser > "$RUNTIME/browser.log" 2>&1 &
  browser_pid=$!
  for i in $(seq 1 100); do
    if swaymsg -t get_tree | jq -e '[.. | objects | select(.name? == "Browser placeholder")] | length == 1' >/dev/null 2>&1; then
      break
    fi
    sleep 0.05
  done
}

require_keyboard() {
  if [[ -z "${kb_pid:-}" ]] || ! kill -0 "$kb_pid" 2>/dev/null; then
    echo "Virtual keyboard holder lost before input step" >&2
    return 1
  fi
}

stop_app() {
  if [[ -n "${app_pid:-}" ]]; then
    kill "$app_pid" 2>/dev/null || true
    wait "$app_pid" 2>/dev/null || true
    app_pid=""
  fi
}

wait_for_window() {
  local max_iters="${1:-200}"
  local i
  for i in $(seq 1 "$max_iters"); do
    if swaymsg -t get_tree | jq -e '[.. | objects | select(.name? == "Sidescope")] | length == 1' >/dev/null 2>&1; then
      return 0
    fi
    if [[ -n "${app_pid:-}" ]] && ! kill -0 "$app_pid" 2>/dev/null; then
      cat "${LAST_LOG:-$RUNTIME/app.log}" >&2
      return 1
    fi
    sleep 0.05
  done
  echo "Timed out waiting for Sidescope window" >&2
  cat "${LAST_LOG:-$RUNTIME/app.log}" >&2
  return 1
}

wait_for_log() {
  local pattern="$1"
  local log_file="${2:-${LAST_LOG:-$RUNTIME/app.log}}"
  local max_iters="${3:-120}"
  local i
  for i in $(seq 1 "$max_iters"); do
    if [[ -f "$log_file" ]] && grep -Eq "$pattern" "$log_file"; then
      return 0
    fi
    if [[ -n "${app_pid:-}" ]] && ! kill -0 "$app_pid" 2>/dev/null; then
      cat "$log_file" >&2
      return 1
    fi
    sleep 0.05
  done
  echo "Timed out waiting for log pattern: $pattern" >&2
  if [[ -f "$log_file" ]]; then
    cat "$log_file" >&2
  fi
  return 1
}

wait_for_width() {
  local expected="$1"
  local tol="${2:-0}"
  local max_iters="${3:-80}"
  local i w
  for i in $(seq 1 "$max_iters"); do
    w=$(swaymsg -t get_tree | jq -r '.. | objects | select(.name? == "Sidescope") | .rect.width' | head -1)
    if [[ -n "$w" && "$w" != "null" ]]; then
      if (( w >= expected - tol && w <= expected + tol )); then
        return 0
      fi
    fi
    sleep 0.05
  done
  echo "Timed out waiting for Sidescope width=$expected (last=${w:-none})" >&2
  return 1
}

wait_for_output_height() {
  local expected="$1"
  local max_iters="${2:-80}"
  local i h
  for i in $(seq 1 "$max_iters"); do
    h=$(swaymsg -t get_outputs | jq -r '.[0].current_mode.height // empty' | head -1)
    if [[ "$h" == "$expected" ]]; then
      return 0
    fi
    sleep 0.05
  done
  echo "Timed out waiting for output height=$expected (last=${h:-none})" >&2
  return 1
}

get_sidescope_rect() {
  swaymsg -t get_tree | jq -r '.. | objects | select(.name? == "Sidescope") | [.rect.x,.rect.y,.rect.width,.rect.height] | @tsv' | head -1
}

assert_no_gtk_warnings() {
  local log_file="${1:-${LAST_LOG:-$RUNTIME/app.log}}"
  if grep -Ei 'BreakpointBin.*(minimum|size)|panicked|CRITICAL|Gtk-WARNING|Adwaita-WARNING' "$log_file"; then
    echo "GTK/runtime warning in $log_file" >&2
    return 1
  fi
}

install_live_stubs() {
  printf '#!/bin/sh\nsleep 1\ncat "%s"\n' "$ROOT/tests/fixtures/tokenbadger-quota.json" > "$RUNTIME/bin/tokenbadger"
  chmod +x "$RUNTIME/bin/tokenbadger"
  printf '#!/bin/sh\necho "unsupported stub call: $*" >&2\nexit 1\n' > "$RUNTIME/bin/curl"
  chmod +x "$RUNTIME/bin/curl"
}
