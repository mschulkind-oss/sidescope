#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "$SCRIPT_DIR/lib.sh"

visual_setup_paths
visual_require_dbus "$@"
visual_init_session 2560x1440

require_keyboard
SCENARIOS=${SIDESCOPE_DENSITY_SCENARIOS:-"screen-fit fit-controls fit-theme fit-details fit-info fit-report-details fit-report-info fit-missing fit-extreme fit-errors fit-high fit-sensors-zero fit-sensors-missing fit-sensors-error fit-stale-quota"}

for scenario in $SCENARIOS; do
  for theme in original paper terminal; do
    if [[ "$scenario" != screen-fit && "$theme" != original ]]; then continue; fi
    stop_app
    swaymsg 'output HEADLESS-1 mode 2560x1440' >/dev/null
    wait_for_output_height 1440
    mkdir -p "$XDG_CONFIG_HOME/sidescope"
    printf 'density = "screen-fit"\ntheme = "%s"\nshow_agy_gpt_oss = true\n' "$theme" > "$XDG_CONFIG_HOME/sidescope/config.toml"
    cp "$XDG_CONFIG_HOME/sidescope/config.toml" "$RUNTIME/density-before.toml"
    log="$RUNTIME/density-$scenario-$theme.log"
    LAST_LOG="$log"
    prefix="${CAPTURE%.png}-density-$scenario-$theme"

    SIDESCOPE_VISUAL_SCENARIO="$scenario" "$BIN" --report "$ROOT/tests/fixtures/screen-fit-usage.json" > "$log" 2>&1 &
    app_pid=$!
    wait_for_window
    swaymsg '[title="Sidescope"] focus' >/dev/null
    swaymsg 'resize set width 640 px' >/dev/null
    wait_for_width 640 4
    wait_for_log "DENSITY_GEOMETRY mode=ScreenFit theme=$theme" "$log" 80
    sleep 0.15
    read -r x y width height < <(get_sidescope_rect)
    grim -g "$x,$y ${width}x${height}" "$prefix-wide.png"

    if [[ "$scenario" == screen-fit && "$theme" == original ]]; then
      for preview in original paper terminal blueprint editorial contrast retro cloud minimal nord solar rose ocean ember orchid forest cobalt sand mint noir arcade; do
        wait_for_log "DENSITY_GEOMETRY mode=ScreenFit theme=$preview .*no_scroll=true cards=13 horizontal_clip=false" "$log" 60
        grim -g "$x,$y ${width}x${height}" "${CAPTURE%.png}-density-theme-$preview.png"
        wtype ']'
      done
      sleep 0.25
      swaymsg 'output HEADLESS-1 mode 2560x1360' >/dev/null
      wait_for_output_height 1360
      wait_for_log 'DENSITY_GEOMETRY mode=ScreenFit theme=original width=636 height=1333 .*cards=13 horizontal_clip=false' "$log" 60
      grep -q 'FIT_PLAN width=612 available=[0-9]* .*core_columns=4' "$log"
      grim -g "$x,$y ${width}x1360" "${CAPTURE%.png}-density-short-height.png"
      swaymsg 'output HEADLESS-1 mode 2560x900' >/dev/null
      wait_for_output_height 900
      wait_for_log 'DENSITY_GEOMETRY mode=ScreenFit theme=original width=636 height=873 .*no_scroll=false' "$log" 60
      grim -g "$x,$y ${width}x900" "${CAPTURE%.png}-density-short-overflow.png"
      swaymsg 'output HEADLESS-1 mode 2560x1440' >/dev/null
      wait_for_output_height 1440
    fi

    if [[ "$scenario" == fit-theme ]]; then
      wait_for_log 'THEME_LIVE_UPDATE tick=3 selected=blueprint local_and_report_preserved=true' "$log" 160
      grim -g "$x,$y ${width}x${height}" "$prefix-after-updates.png"
    fi

    if [[ "$scenario" == fit-report-details || "$scenario" == fit-report-info ]]; then
      wait_for_log 'REPORT_TRANSITION tick=1 .*visible=true focus_preserved=true hosts_preserved=true packing_preserved=true' "$log" 80
      grim -g "$x,$y ${width}x${height}" "$prefix-failure.png"
      wait_for_log 'REPORT_TRANSITION tick=2 .*visible=true focus_preserved=true hosts_preserved=true packing_preserved=true' "$log" 80
      grim -g "$x,$y ${width}x${height}" "$prefix-changed-failure.png"
      wait_for_log 'REPORT_BANNER tick=3 ' "$log" 80
      grep -q 'REPORT_TRANSITION tick=3 .*visible=true focus_preserved=true hosts_preserved=true packing_preserved=true' "$log"
      grim -g "$x,$y ${width}x${height}" "$prefix-recovery.png"
      wtype -k Escape
    fi

    if [[ "$scenario" == fit-stale-quota ]]; then
      wait_for_log 'TIME_MARK card=openai metric=1 elapsed=55 verdict=pace-even' "$log" 60
      grep -q 'TIME_MARK card=anthropic metric=0 elapsed=25 verdict=none' "$log"
      grep -q 'TIME_MARK card=anthropic metric=1 elapsed=58 verdict=none' "$log"
      grep -q 'TIME_MARK card=openai metric=1 elapsed=55 verdict=pace-even' "$log"
      printf 'Stale quota time marks verified: %s\n' "$prefix"
    fi

    if [[ "$scenario" == fit-details || "$scenario" == fit-info ]]; then
      wait_for_log 'LIVE_DETAILS_UPDATE tick=3 visible=true focus_preserved=true' "$log" 160
      grim -g "$x,$y ${width}x${height}" "$prefix-details.png"
      wtype -k Escape
    fi

    if [[ "$scenario" == screen-fit || "$scenario" == fit-controls ]]; then
      grep -Eq "DENSITY_GEOMETRY mode=ScreenFit theme=$theme .*no_scroll=true cards=13 horizontal_clip=false" "$log"
      wtype -d 80 'abcd'
      wait_for_log "DENSITY_GEOMETRY mode=Comfortable theme=$theme" "$log" 60
      grim -g "$x,$y ${width}x${height}" "$prefix-comfortable.png"
      wtype -d 80 'd]'
      wait_for_log 'DENSITY_GEOMETRY mode=ScreenFit .*no_scroll=true' "$log" 60
      grim -g "$x,$y ${width}x${height}" "$prefix-next-theme.png"
    fi

    swaymsg 'output HEADLESS-1 mode 1280x900' >/dev/null
    swaymsg 'resize set width 378 px' >/dev/null
    wait_for_output_height 900
    wait_for_width 378 4
    wait_for_log 'DENSITY_GEOMETRY mode=ScreenFit .*width=374 .*no_scroll=false' "$log" 60
    sleep 0.15
    read -r x y width height < <(get_sidescope_rect)
    grim -g "$x,$y ${width}x${height}" "$prefix-narrow.png"
    if [[ "$scenario" == fit-info ]]; then
      wait_for_log 'NARROW_INFO_GEOMETRY width=' "$log" 40
      wtype -k Escape
    fi
    wtype -d 30 -k Page_Down -k Page_Down -k Page_Down -k Page_Down -k Page_Down -k Page_Down
    sleep 0.25
    grim -g "$x,$y ${width}x${height}" "$prefix-narrow-bottom.png"
    grep -q 'DENSITY_GEOMETRY mode=ScreenFit .*width=374 .*no_scroll=false' "$log"
    cmp "$RUNTIME/density-before.toml" "$XDG_CONFIG_HOME/sidescope/config.toml"
    cp "$log" "$prefix-geometry.log"
    kill -0 "$app_pid" || { cat "$log" >&2; exit 1; }
    assert_no_gtk_warnings "$log"
    printf 'Density fixture verified: %s\n' "$prefix"
  done
done
