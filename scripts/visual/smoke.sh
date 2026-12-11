#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "$SCRIPT_DIR/lib.sh"

visual_setup_paths
visual_require_dbus "$@"
visual_init_session 2560x1440

if [[ "${SIDESCOPE_VISUAL_LIVE_STUB:-0}" == 1 ]]; then
  install_live_stubs
fi
if [[ -n "${SIDESCOPE_VISUAL_CONFIG:-}" ]]; then
  mkdir -p "$XDG_CONFIG_HOME/sidescope"
  cp "$SIDESCOPE_VISUAL_CONFIG" "$XDG_CONFIG_HOME/sidescope/config.toml"
fi
if [[ "${SIDESCOPE_VISUAL_AGY:-0}" == 1 ]]; then
  mkdir -p "$XDG_CONFIG_HOME/sidescope"
  printf 'enabled = ["anthropic", "openai", "openrouter", "deepseek", "antigravity"]\n' \
    > "$XDG_CONFIG_HOME/sidescope/config.toml"
  jq '.providers.antigravity.ok = true
      | .providers.antigravity.stale = false
      | .providers.antigravity.error = null
      | .providers.antigravity.resets_at = "2026-10-03T18:00:00Z"
      | .providers.antigravity.metrics = [
          {"label": "Gemini · 5-hour", "used_pct": 62},
          {"label": "Gemini · Weekly", "used_pct": 18}
        ]' \
    "$ROOT/tests/fixtures/usage.json" > "$RUNTIME/agy-usage.json"
  SIDESCOPE_VISUAL_REPORT="$RUNTIME/agy-usage.json"
fi

LAST_LOG="$RUNTIME/app.log"
if [[ "${SIDESCOPE_VISUAL_LIVE_STUB:-0}" == 1 ]]; then
  "$BIN" --live > "$LAST_LOG" 2>&1 &
  app_pid=$!
else
  "$BIN" --report "${SIDESCOPE_VISUAL_REPORT:-$ROOT/tests/fixtures/usage.json}" > "$LAST_LOG" 2>&1 &
  app_pid=$!
fi

wait_for_window
require_keyboard

assert_focus_transition() {
  local prefix=$1 width=$2 x y height sample_x header_y footer_y point
  read -r x y height < <(swaymsg -t get_tree | jq -r '.. | objects | select(.name? == "Sidescope") | [.rect.x, .rect.y, .rect.height] | @tsv' | head -1)
  sample_x=$((x + 8))
  header_y=$((y + 40))
  footer_y=$((y + height - 20))
  capture_focus_state() {
    local state=$1
    grim -g "$x,$y ${width}x${height}" "$prefix-$state.png"
    for point in header footer; do
      local sample_y=$header_y
      [[ $point == footer ]] && sample_y=$footer_y
      grim -t ppm -g "$sample_x,$sample_y 1x1" "$RUNTIME/$point-$state.ppm"
    done
  }
  capture_focus_state unfocused
  swaymsg '[title="Sidescope"] focus' >/dev/null
  for _ in {1..30}; do
    sleep 0.05
    if swaymsg -t get_tree | jq -e '[.. | objects | select(.name? == "Sidescope" and .focused? == true)] | length == 1' >/dev/null; then
      capture_focus_state focused
      if ! cmp -s "$RUNTIME/header-unfocused.ppm" "$RUNTIME/header-focused.ppm" \
        && ! cmp -s "$RUNTIME/footer-unfocused.ppm" "$RUNTIME/footer-focused.ppm"; then
        break
      fi
    fi
  done
  if ! swaymsg -t get_tree | jq -e '[.. | objects | select(.name? == "Sidescope" and .focused? == true)] | length == 1' >/dev/null; then
    echo 'Sway did not focus Sidescope' >&2; exit 1
  fi
  swaymsg '[title="Browser placeholder"] focus' >/dev/null
  for _ in {1..30}; do
    sleep 0.05
    capture_focus_state blurred
    if cmp -s "$RUNTIME/header-unfocused.ppm" "$RUNTIME/header-blurred.ppm" \
      && cmp -s "$RUNTIME/footer-unfocused.ppm" "$RUNTIME/footer-blurred.ppm"; then
      break
    fi
  done
  for point in header footer; do
    if cmp -s "$RUNTIME/$point-unfocused.ppm" "$RUNTIME/$point-focused.ppm"; then
      echo "${width}px $point did not change when Sway focused the stripe" >&2; tail -20 "$LAST_LOG" >&2; exit 1
    fi
    if ! cmp -s "$RUNTIME/$point-unfocused.ppm" "$RUNTIME/$point-blurred.ppm"; then
      echo "${width}px $point did not return to unfocused after Sway blurred the stripe" >&2; exit 1
    fi
  done
  printf 'Focus transition at %spx: %s-{unfocused,focused,blurred}.png\n' "$width" "$prefix"
}

swaymsg '[title="Sidescope"] focus' >/dev/null
swaymsg 'resize set width 640 px' >/dev/null
swaymsg '[title="Browser placeholder"] focus' >/dev/null
wait_for_width 640 4
sleep 0.8

WIDTH=$(swaymsg -t get_tree | jq -r '.. | objects | select(.name? == "Sidescope") | .rect.width' | head -1)
assert_focus_transition "${CAPTURE%.png}-wide" 640
grim -o HEADLESS-1 "$CAPTURE"
COLUMN="${CAPTURE%.png}-column.png"
grim -g '1920,0 640x1440' "$COLUMN"
printf '1440p screenshot: %s (stripe: %s, actual width: %s)\n' "$CAPTURE" "$COLUMN" "$WIDTH"
file "$CAPTURE" "$COLUMN"

if [[ "${SIDESCOPE_VISUAL_LIVE_STUB:-0}" == 1 ]]; then
  swaymsg '[title="Sidescope"] focus' >/dev/null
  sleep 0.2
  wtype -d 100 'abcr'
  sleep 0.15
  CHECKING="${CAPTURE%.png}-checking.png"
  grim -g '1920,0 640x1440' "$CHECKING"
  sleep 1.3
  CHECKED="${CAPTURE%.png}-checked.png"
  grim -g '1920,0 640x1440' "$CHECKED"
  if cmp -s "$CHECKING" "$CHECKED"; then
    echo 'Live-mode check status did not change after a refresh request' >&2
    exit 1
  fi
  printf 'Refresh states: %s, %s\n' "$CHECKING" "$CHECKED"
fi

swaymsg '[title="Sidescope"] focus' >/dev/null
wtype -d 80 'abc' -k Page_Down
sleep 0.3
grim -g '1920,0 640x1440' "${CAPTURE%.png}-dashboard-middle.png"
wtype -d 80 -k Page_Down -k Page_Down -k Page_Down -k Page_Down
sleep 0.3
grim -g '1920,0 640x1440' "${CAPTURE%.png}-dashboard-bottom.png"
wtype -d 80 -k Page_Up -k Page_Up -k Page_Up -k Page_Up -k Page_Up
sleep 0.3

swaymsg '[title="Sidescope"] focus' >/dev/null
sleep 0.2
grim -t ppm -g '2240,720 1x1' "$RUNTIME/focused-center.ppm"
for attempt in 1 2 3; do
  wtype -d 100 'abc?'
  for _ in {1..15}; do
    sleep 0.1
    grim -t ppm -g '2240,720 1x1' "$RUNTIME/help-center.ppm"
    if ! cmp -s "$RUNTIME/focused-center.ppm" "$RUNTIME/help-center.ppm"; then
      break 2
    fi
  done
done
HELP="${CAPTURE%.png}-help.png"
grim -g '1920,0 640x1440' "$HELP"
if cmp -s "$RUNTIME/focused-center.ppm" "$RUNTIME/help-center.ppm"; then
  echo 'Keyboard shortcut overlay did not appear' >&2
  tail -20 "$LAST_LOG" >&2
  exit 1
fi
wtype -d 100 'abc' -k Escape
for _ in {1..20}; do
  sleep 0.05
  grim -t ppm -g '2240,720 1x1' "$RUNTIME/dismissed-center.ppm"
  if cmp -s "$RUNTIME/focused-center.ppm" "$RUNTIME/dismissed-center.ppm"; then
    break
  fi
done
if ! cmp -s "$RUNTIME/focused-center.ppm" "$RUNTIME/dismissed-center.ppm"; then
  echo 'Escape did not dismiss the shortcut overlay' >&2
  exit 1
fi
printf 'Keyboard shortcut overlay: %s\n' "$HELP"
file "$HELP"

swaymsg 'output HEADLESS-1 mode 1280x900' >/dev/null
swaymsg '[title="Sidescope"] focus' >/dev/null
swaymsg 'resize set width 378 px' >/dev/null
swaymsg '[title="Browser placeholder"] focus' >/dev/null
wait_for_output_height 900
wait_for_width 378 2
sleep 0.6
assert_focus_transition "${CAPTURE%.png}-narrow-focus" 378
NARROW="${CAPTURE%.png}-narrow.png"
grim -o HEADLESS-1 "$NARROW"
printf 'Narrow screenshot: %s\n' "$NARROW"
file "$NARROW"

if [[ -z "${SIDESCOPE_VISUAL_CONFIG:-}" || "${SIDESCOPE_VISUAL_AGY:-0}" == 1 ]]; then
  swaymsg '[title="Sidescope"] focus' >/dev/null
  sleep 0.2
  NARROW_X=$(swaymsg -t get_tree | jq -r '.. | objects | select(.name? == "Sidescope") | .rect.x' | head -1)
  grim -g "$NARROW_X,0 378x900" "$RUNTIME/narrow-focused.png"
  wtype -d 100 'abcj'
  sleep 0.3
  SCROLLED="${CAPTURE%.png}-scrolled.png"
  grim -g "$NARROW_X,0 378x900" "$SCROLLED"
  if cmp -s "$RUNTIME/narrow-focused.png" "$SCROLLED"; then
    echo 'J did not scroll the narrow provider view' >&2
    exit 1
  fi
  printf 'Keyboard-scrolled narrow screenshot: %s\n' "$SCROLLED"
  file "$SCROLLED"
  if [[ "${SIDESCOPE_VISUAL_AGY:-0}" == 1 ]]; then
    wtype -d 100 'jjjjjj'
    sleep 0.3
    BOTTOM="${CAPTURE%.png}-agy-bottom.png"
    grim -g "$NARROW_X,0 378x900" "$BOTTOM"
    if cmp -s "$SCROLLED" "$BOTTOM"; then
      echo 'Agy card was not reachable by narrow keyboard scrolling' >&2
      exit 1
    fi
    printf 'Agy card at narrow scroll bottom: %s\n' "$BOTTOM"
    file "$BOTTOM"
  fi
fi

if [[ -r "/proc/$app_pid/smaps_rollup" ]]; then
  awk '/^Pss:/{print "App PSS snapshot: " $2 " kB"}' "/proc/$app_pid/smaps_rollup"
fi

NARROW_X=$(swaymsg -t get_tree | jq -r '.. | objects | select(.name? == "Sidescope") | .rect.x' | head -1)
swaymsg '[title="Sidescope"] focus' >/dev/null
wtype -d 80 -k Page_Down -k Page_Down -k Page_Down
sleep 0.3
grim -g "$NARROW_X,0 378x900" "${CAPTURE%.png}-narrow-dashboard-middle.png"
wtype -d 80 -k Page_Down -k Page_Down -k Page_Down -k Page_Down -k Page_Down -k Page_Down
sleep 0.3
grim -g "$NARROW_X,0 378x900" "${CAPTURE%.png}-narrow-dashboard-bottom.png"
cp "$LAST_LOG" "${CAPTURE%.png}-geometry.log"
assert_no_gtk_warnings "$LAST_LOG"
