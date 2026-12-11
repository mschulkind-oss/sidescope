#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "$SCRIPT_DIR/lib.sh"

visual_setup_paths
visual_require_dbus "$@"
visual_init_session 2560x1440

SCENARIOS=${SIDESCOPE_VISUAL_SCENARIOS:-"clear long-condition theme-picker theme-live live-details one two full rolling missing busy-cpu fahrenheit stale unconfigured empty-cards high-cores strip-missing strip-fahrenheit strip-live-details"}

for scenario in $SCENARIOS; do
  stop_app
  swaymsg 'output HEADLESS-1 mode 2560x1440' >/dev/null
  wait_for_output_height 1440
  log="$RUNTIME/scenario-$scenario.log"
  LAST_LOG="$log"
  if [[ "$scenario" == strip-* ]]; then
    printf 'enabled = []\ntheme = "terminal"\n' > "$XDG_CONFIG_HOME/sidescope/config.toml"
  else
    printf 'enabled = []\n' > "$XDG_CONFIG_HOME/sidescope/config.toml"
  fi

  SIDESCOPE_VISUAL_SCENARIO="$scenario" "$BIN" --report "$ROOT/tests/fixtures/usage.json" > "$log" 2>&1 &
  app_pid=$!
  wait_for_window
  require_keyboard
  swaymsg '[title="Sidescope"] focus' >/dev/null
  swaymsg 'resize set width 640 px' >/dev/null
  wait_for_width 640 2
  sleep 0.15

  read -r x y width height < <(get_sidescope_rect)
  [[ "$width" == 640 ]] || { echo "Scenario $scenario not 640px (got $width)" >&2; exit 1; }
  prefix="${CAPTURE%.png}-scenario-$scenario"
  grim -g "$x,$y ${width}x${height}" "$prefix-wide.png"

  if [[ "$scenario" == long-condition ]]; then
    wait_for_log 'CONDITION_GEOMETRY' "$log"
    grep -q 'CONDITION_GEOMETRY' "$log"
  fi
  if [[ "$scenario" == theme-picker ]]; then
    wait_for_log 'THEME_CONTROLS previous_next=true selector_wheel=true scrollable_picker=true' "$log" 60
    grep -q 'THEME_CONTROLS previous_next=true selector_wheel=true scrollable_picker=true' "$log"
    grim -g "$x,$y ${width}x${height}" "$prefix-open.png"
    wtype -k Escape
  fi
  if [[ "$scenario" == theme-live ]]; then
    wait_for_log 'THEME_LIVE_UPDATE tick=3' "$log" 160
    cp "$log" "$prefix-geometry.log"
    grep -q 'THEME_LIVE_UPDATE tick=3 selected=blueprint local_and_report_preserved=true' "$log"
    grim -g "$x,$y ${width}x${height}" "$prefix-after-updates.png"
  fi
  if [[ "$scenario" == live-details || "$scenario" == strip-live-details ]]; then
    wait_for_log 'LIVE_DETAILS_UPDATE tick=3 visible=true focus_preserved=true' "$log" 180
    cp "$log" "$prefix-geometry.log"
    grim -g "$x,$y ${width}x${height}" "$prefix-after-updates.png"
    wtype -k Escape
    wait_for_log 'LIVE_DETAILS visible=false updates=3' "$log" 60
    wtype -k space
    wait_for_log 'LIVE_DETAILS visible=true updates=3' "$log" 60
    grim -g "$x,$y ${width}x${height}" "$prefix-keyboard-reopened.png"
  fi
  if [[ "$scenario" == one ]]; then
    wait_for_log 'STACK_ORDER' "$log" 60
    sleep 0.5
    for attempt in 1 2 3; do
      wtype -d 100 'abc' -k Tab -M shift -k Tab -m shift -k space
      if wait_for_log 'HOURLY_DETAILS visible=true' "$log" 30; then
        break
      fi
    done
    grep -q 'HOURLY_DETAILS visible=true' "$log"
    grim -g "$x,$y ${width}x${height}" "$prefix-hourly-details.png"
    wtype -k Escape
  fi
  if [[ "$scenario" == high-cores ]]; then
    wtype -d 40 -k Page_Down -k Page_Down -k Page_Down
    sleep 0.2
    grim -g "$x,$y ${width}x${height}" "$prefix-wide-bottom.png"
  fi
  if [[ "$scenario" == clear || "$scenario" == long-condition || "$scenario" == stale || "$scenario" == missing || "$scenario" == fahrenheit || "$scenario" == empty-cards || "$scenario" == high-cores || "$scenario" == strip-* ]]; then
    swaymsg 'output HEADLESS-1 mode 1280x900' >/dev/null
    swaymsg 'resize set width 378 px' >/dev/null
    wait_for_output_height 900
    wait_for_width 378 2
    sleep 0.15
    read -r x y width height < <(get_sidescope_rect)
    [[ "$width" == 378 ]] || { echo "Scenario $scenario not 378px" >&2; exit 1; }
    grim -g "$x,$y ${width}x${height}" "$prefix-narrow.png"
    wtype -d 40 -k Page_Down -k Page_Down -k Page_Down -k Page_Down -k Page_Down -k Page_Down
    sleep 0.2
    grim -g "$x,$y ${width}x${height}" "$prefix-narrow-bottom.png"
  fi

  cp "$log" "$prefix-geometry.log"
  if ! kill -0 "$app_pid" 2>/dev/null; then
    echo "Visual scenario crashed: $scenario" >&2; cat "$log" >&2; exit 1
  fi
  assert_no_gtk_warnings "$log"
  printf 'Synthetic visual scenario: %s\n' "$prefix"
done

if [[ -f "${CAPTURE%.png}-scenario-one-wide.png" && -f "${CAPTURE%.png}-scenario-two-wide.png" ]]; then
  if cmp -s "${CAPTURE%.png}-scenario-one-wide.png" "${CAPTURE%.png}-scenario-two-wide.png"; then
    echo 'Warm-up snapshots must differ' >&2; exit 1
  fi
fi
