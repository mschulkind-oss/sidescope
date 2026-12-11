#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "$SCRIPT_DIR/lib.sh"

visual_setup_paths
visual_require_dbus "$@"
visual_init_session 2560x1440

THEMES=${SIDESCOPE_VISUAL_THEMES:-"original paper terminal blueprint editorial contrast retro cloud minimal nord solar rose ocean ember orchid forest cobalt sand mint noir arcade"}
ALL_THEMES="original paper terminal blueprint editorial contrast retro cloud minimal nord solar rose ocean ember orchid forest cobalt sand mint noir arcade"

printf 'enabled = []\ndensity = "comfortable"\n' > "$XDG_CONFIG_HOME/sidescope/config.toml"
log="$RUNTIME/themes.log"
LAST_LOG="$log"
SIDESCOPE_VISUAL_SCENARIO=busy-cpu "$BIN" --report "$ROOT/tests/fixtures/usage.json" > "$log" 2>&1 &
app_pid=$!
wait_for_window
require_keyboard

swaymsg '[title="Sidescope"] focus' >/dev/null
swaymsg 'resize set width 640 px' >/dev/null
wait_for_width 640 2
sleep 0.2
read -r x y width height < <(get_sidescope_rect)
[[ "$width" == 640 ]] || { echo "Theme suite not 640px" >&2; exit 1; }

if [[ "$THEMES" == "$ALL_THEMES" ]]; then
  for theme in $ALL_THEMES; do
    grim -g "$x,$y ${width}x${height}" "${CAPTURE%.png}-theme-$theme-wide.png"
    swaymsg 'output HEADLESS-1 mode 1280x900' >/dev/null
    swaymsg 'resize set width 378 px' >/dev/null
    wait_for_output_height 900
    wait_for_width 378 2
    read -r nx ny nw nh < <(get_sidescope_rect)
    [[ "$nw" == 378 ]] || { echo "Theme $theme not 378px" >&2; exit 1; }
    grim -g "$nx,$ny ${nw}x${nh}" "${CAPTURE%.png}-theme-$theme-narrow.png"
    swaymsg 'output HEADLESS-1 mode 2560x1440' >/dev/null
    swaymsg 'resize set width 640 px' >/dev/null
    wait_for_output_height 1440
    wait_for_width 640 2
    if [[ "$theme" != arcade ]]; then
      before_lines=$(wc -l < "$log")
      wtype ']'
      for _ in {1..40}; do
        if tail -n +"$((before_lines + 1))" "$log" | grep -q '^THEME_SELECTED '; then break; fi
        sleep 0.05
      done
    fi
  done
  # Cycle past arcade back to original, then reverse wrap back to arcade.
  wtype ']'
  wait_for_log '^THEME_SELECTED original$' "$log" 40
  grep -q '^THEME_SELECTED original$' "$log"
  wtype '['
  wait_for_log '^THEME_SELECTED arcade$' "$log" 40
  grep -q '^THEME_SELECTED arcade$' "$log"
  echo 'All 21 themes captured at 640px and 378px; runtime keyboard cycle and reverse wrap verified.'
else
  for theme in $THEMES; do
    stop_app
    printf 'enabled = []\ndensity = "comfortable"\ntheme = "%s"\n' "$theme" > "$XDG_CONFIG_HOME/sidescope/config.toml"
    swaymsg 'output HEADLESS-1 mode 2560x1440' >/dev/null
    wait_for_output_height 1440
    SIDESCOPE_VISUAL_SCENARIO=busy-cpu "$BIN" --report "$ROOT/tests/fixtures/usage.json" > "$log" 2>&1 &
    app_pid=$!
    wait_for_window
    swaymsg '[title="Sidescope"] focus' >/dev/null
    swaymsg 'resize set width 640 px' >/dev/null
    wait_for_width 640 2
    read -r x y width height < <(get_sidescope_rect)
    grim -g "$x,$y ${width}x${height}" "${CAPTURE%.png}-theme-$theme-wide.png"
    swaymsg 'output HEADLESS-1 mode 1280x900' >/dev/null
    swaymsg 'resize set width 378 px' >/dev/null
    wait_for_output_height 900
    wait_for_width 378 2
    read -r nx ny nw nh < <(get_sidescope_rect)
    grim -g "$nx,$ny ${nw}x${nh}" "${CAPTURE%.png}-theme-$theme-narrow.png"
    echo "Theme captured at 640px and 378px: $theme"
  done
fi

assert_no_gtk_warnings "$log"
