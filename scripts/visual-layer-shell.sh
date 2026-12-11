#!/usr/bin/env bash
# Run inside `./scripts/native-env.sh`; verifies opt-in gtk4-layer-shell mode under headless Sway.
set -euo pipefail

# GTK needs a private session bus; never attach tests to the user's desktop bus.
if [[ "${SIDESCOPE_PRIVATE_BUS:-0}" != 1 ]]; then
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
  trap 'rm -f "$bus_config"' EXIT
  dbus-run-session --config-file="$bus_config" -- env SIDESCOPE_PRIVATE_BUS=1 bash "$0" "$@"
  exit $?
fi

# Nix stores GTK schemas outside the normal XDG data search path.
gtk_prefix=$(pkg-config --variable=prefix gtk4)
for schemas in "$gtk_prefix"/share/gsettings-schemas/*/glib-2.0/schemas; do
  if [[ -f "$schemas/gschemas.compiled" ]]; then export GSETTINGS_SCHEMA_DIR="$schemas"; break; fi
done

ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN="${CARGO_TARGET_DIR:-$ROOT/target}/debug/sidescope"
CAPTURE=${1:-"$ROOT/screenshots/layer-shell-left.png"}
mkdir -p "$(dirname "$CAPTURE")"

RUNTIME=$(mktemp -d)
chmod 700 "$RUNTIME"
export XDG_RUNTIME_DIR="$RUNTIME"
export XDG_CONFIG_HOME="$RUNTIME/config"
mkdir -p "$XDG_CONFIG_HOME/sidescope"
cat > "$XDG_CONFIG_HOME/sidescope/config.toml" <<'TOML'
[window]
mode = "layer-shell"
edge = "left"
width = 640
exclusive_zone = true
TOML

export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_LIBINPUT_NO_DEVICES=1
export WLR_RENDERER=pixman LIBGL_ALWAYS_SOFTWARE=1 GDK_BACKEND=wayland
export GTK_A11Y=none
export XDG_CURRENT_DESKTOP=sway
unset WAYLAND_DISPLAY SWAYSOCK

sway_pid= browser_pid= app_pid=
cleanup() {
  local status=$?
  if (( status != 0 )) && [[ -f "$RUNTIME/app.log" ]]; then
    cp "$RUNTIME/app.log" "${CAPTURE%.png}-failed.log"
    tail -60 "$RUNTIME/app.log" >&2
  fi
  for pid in "$app_pid" "$browser_pid" "$sway_pid"; do
    if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || :; wait "$pid" 2>/dev/null || :; fi
  done
  rm -rf "$RUNTIME"
}
trap cleanup EXIT

printf 'output HEADLESS-1 mode 2560x1440\noutput HEADLESS-1 bg #101720 solid_color\nfocus_follows_mouse no\n' > "$RUNTIME/sway.conf"
sway -c "$RUNTIME/sway.conf" > "$RUNTIME/sway.log" 2>&1 & sway_pid=$!

for _ in {1..100}; do
  for sock in "$RUNTIME"/wayland-*; do
    if [[ -S "$sock" ]]; then WAYLAND_DISPLAY=$(basename "$sock"); export WAYLAND_DISPLAY; break 2; fi
  done
  if ! kill -0 "$sway_pid" 2>/dev/null; then break; fi
  sleep 0.1
done
if [[ -z "${WAYLAND_DISPLAY:-}" ]]; then echo 'Sway failed to start:' >&2; tail -40 "$RUNTIME/sway.log" >&2; exit 1; fi

for _ in {1..100}; do
  for sock in "$RUNTIME"/sway-ipc.*.sock; do
    if [[ -S "$sock" ]]; then SWAYSOCK=$sock; export SWAYSOCK; break 2; fi
  done
  sleep 0.1
done
: "${SWAYSOCK:?Sway IPC missing}"

swaymsg 'output HEADLESS-1 mode 2560x1440' >/dev/null
"$BIN" --browser > "$RUNTIME/browser.log" 2>&1 & browser_pid=$!
"$BIN" --report "$ROOT/tests/fixtures/usage.json" > "$RUNTIME/app.log" 2>&1 & app_pid=$!

for _ in {1..100}; do
  if ! kill -0 "$app_pid" 2>/dev/null; then echo 'Sidescope exited unexpectedly:' >&2; tail -60 "$RUNTIME/app.log" >&2; exit 1; fi
  if ! kill -0 "$browser_pid" 2>/dev/null; then echo 'Browser placeholder exited unexpectedly:' >&2; tail -60 "$RUNTIME/browser.log" >&2; exit 1; fi
  if swaymsg -t get_tree | jq -e '[.. | objects | select(.name? == "Browser placeholder" and .rect.x == 640)] | length == 1' >/dev/null; then
    break
  fi
  sleep 0.1
done
sleep 0.5

if ! swaymsg -t get_tree | jq -e '[.. | objects | select(.name? == "Sidescope")] | length == 0' >/dev/null; then
  echo 'Expected no tiled Sidescope node in Sway tree under layer-shell mode:' >&2
  swaymsg -t get_tree >&2
  exit 1
fi

browser_x=$(swaymsg -t get_tree | jq -r '.. | objects | select(.name? == "Browser placeholder") | .rect.x' | head -1)
if [[ "$browser_x" != "640" ]]; then
  echo "Expected Browser placeholder rect.x == 640 (shifted by exclusive zone), got: ${browser_x:-missing}" >&2
  swaymsg -t get_tree >&2
  exit 1
fi

if grep -Ei 'panicked|CRITICAL|Gtk-WARNING|Adwaita-WARNING' "$RUNTIME/app.log"; then
  echo 'GTK/Adwaita warning or panic in layer-shell log' >&2
  exit 1
fi

grim -o HEADLESS-1 "$CAPTURE"
file "$CAPTURE"
printf 'Layer-shell visual test passed: %s (Browser placeholder x=%s)\n' "$CAPTURE" "$browser_x"
