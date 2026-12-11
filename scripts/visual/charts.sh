#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "$SCRIPT_DIR/lib.sh"

visual_setup_paths
visual_require_dbus "$@"
visual_init_session 2560x1440

require_keyboard

chart_launch() {
  local log=$1
  shift
  stop_app
  swaymsg 'output HEADLESS-1 mode 2560x1440' >/dev/null
  wait_for_output_height 1440
  LAST_LOG="$log"
  "$@" > "$log" 2>&1 &
  app_pid=$!
  wait_for_window
  swaymsg '[title="Sidescope"] focus' >/dev/null
  swaymsg 'resize set width 640 px' >/dev/null
  wait_for_width 640 4
  sleep 0.15
}

chart_geometry() {
  read -r x y width height < <(get_sidescope_rect)
  [[ "$width" -ge 374 && "$width" -le 644 ]] || { echo "unexpected chart window width: $width" >&2; return 1; }
}

chart_expect() {
  local log=$1 pattern=$2
  grep -Eq "$pattern" "$log" || { echo "missing expected log line ($pattern) in $log" >&2; cat "$log" >&2; return 1; }
}

chart_capture_pair() {
  local prefix=$1
  chart_geometry
  grim -g "$x,$y ${width}x${height}" "$prefix-wide.png"
  wtype -d 30 -k Page_Down -k Page_Down -k Page_Down -k Page_Down
  sleep 0.25
  grim -g "$x,$y ${width}x${height}" "$prefix-wide-bottom.png"
  swaymsg 'output HEADLESS-1 mode 1280x900' >/dev/null
  swaymsg 'resize set width 378 px' >/dev/null
  wait_for_output_height 900
  wait_for_width 378 4
  sleep 0.15
  chart_geometry
  grim -g "$x,$y ${width}x${height}" "$prefix-narrow.png"
  wtype -d 30 -k Page_Down -k Page_Down -k Page_Down -k Page_Down
  sleep 0.2
  grim -g "$x,$y ${width}x${height}" "$prefix-narrow-bottom.png"
  swaymsg 'output HEADLESS-1 mode 2560x1440' >/dev/null
  swaymsg 'resize set width 640 px' >/dev/null
  wait_for_output_height 1440
  wait_for_width 640 4
}

base="${CAPTURE%.png}-charts"
mkdir -p "$XDG_CONFIG_HOME/sidescope"
printf 'enabled = []\ndensity = "comfortable"\n' > "$XDG_CONFIG_HOME/sidescope/config.toml"

CHART_SCENARIOS=${SIDESCOPE_CHART_SCENARIOS:-"charts-full charts-partial charts-stale charts-failed charts-unavailable charts-dst charts-many-series charts-compact charts-compact-states charts-cumulative"}
for scenario in $CHART_SCENARIOS; do
  log="$RUNTIME/charts-$scenario.log"
  prefix="$base-${scenario#charts-}"
  SIDESCOPE_VISUAL_SCENARIO="$scenario" chart_launch "$log" "$BIN" --report "$ROOT/tests/fixtures/usage.json"
  wtype -d 100 'abc'
  chart_capture_pair "$prefix"
  kill -0 "$app_pid" || { cat "$log" >&2; exit 1; }
  assert_no_gtk_warnings "$log"
  printf 'Chart scenario captured: %s-*.png\n' "$prefix"
done

if [[ -n "${SIDESCOPE_CHART_SCENARIOS:-}" ]]; then
  exit 0
fi

unit_log="$RUNTIME/charts-compact-unit.log"
cargo test --bin sidescope a_compact_card_has_one_labeled_menu_button_and_keeps_its_selection -- --nocapture > "$unit_log" 2>&1 \
  || { cat "$unit_log" >&2; exit 1; }
if grep -q SKIPPED "$unit_log" || ! grep -q '1 passed' "$unit_log"; then
  echo "compact widget unit test did not run with a display" >&2; cat "$unit_log" >&2; exit 1
fi
printf 'Display-backed compact widget unit test ran and passed\n'

printf 'layout = ["charts", "anthropic", "cpu", "ram", "network"]\n' > "$XDG_CONFIG_HOME/sidescope/config.toml"
log="$RUNTIME/charts-layout-order.log"
SIDESCOPE_VISUAL_GEOMETRY=1 SIDESCOPE_VISUAL_SCENARIO=charts-compact chart_launch "$log" "$BIN" --report "$ROOT/tests/fixtures/usage.json"
wait_for_log 'CPU_LAYOUT_POSITION order=anthropic,cpu,ram,network' "$log" 60
kill -0 "$app_pid" || { cat "$log" >&2; exit 1; }
chart_expect "$log" 'CPU_LAYOUT_POSITION order=anthropic,cpu,ram,network'
chart_expect "$log" 'FIT_CARD anthropic height=[0-9]* width=[0-9]*'
fit_width=$(grep -a -o 'FIT_PLAN width=[0-9]*' "$log" | head -1 | cut -d= -f2)
lone_width=$(grep -a -o 'FIT_CARD anthropic height=[0-9]* width=[0-9]*' "$log" | head -1 | sed 's/.*width=//')
[[ -n "$fit_width" && "$lone_width" == "$fit_width" ]] \
  || { echo "lone Screen-fit card width $lone_width, expected the full $fit_width" >&2; cat "$log" >&2; exit 1; }
assert_no_gtk_warnings "$log"

printf 'layout = ["charts", "cpu", "anthropic", "openrouter"]\n' > "$XDG_CONFIG_HOME/sidescope/config.toml"
mkdir -p "$ROOT/screenshots"
for size in wide:640 narrow:378; do
  stop_app
  log="$RUNTIME/charts-compact-dashboard-${size%%:*}.log"
  SIDESCOPE_VISUAL_GEOMETRY=1 SIDESCOPE_VISUAL_SCENARIO=charts-compact-dashboard chart_launch "$log" "$BIN" --report "$ROOT/tests/fixtures/usage.json"
  swaymsg 'output HEADLESS-1 mode 1280x1435' >/dev/null
  swaymsg "resize set width ${size##*:} px height 1410 px" >/dev/null
  wait_for_output_height 1435
  wait_for_width "${size##*:}" 2
  wait_for_log "CHART_COMPACT_GEOMETRY width=$(( ${size##*:} - 4 )) height=[0-9]* .*ok=true" "$log" 80
  chart_geometry
  [[ "$width" == "${size##*:}" && "$height" == 1410 ]] \
    || { echo "compact dashboard window is ${width}x${height}, expected ${size##*:}x1410" >&2; exit 1; }
  chart_expect "$log" "CHART_COMPACT_GEOMETRY width=$(( ${size##*:} - 4 )) height=[0-9]* .*ok=true"
  grim -g "$x,$y ${width}x${height}" "$ROOT/screenshots/compact-dashboard-${size%%:*}.png"
  grep -a 'CHART_COMPACT_GEOMETRY' "$log" | tail -1 | tee "$ROOT/screenshots/compact-dashboard-${size%%:*}-geometry.log"
  kill -0 "$app_pid" || { cat "$log" >&2; exit 1; }
  assert_no_gtk_warnings "$log"
done
printf 'Compact dashboard captured: screenshots/compact-dashboard-{wide,narrow}.png\n'

chart_cpu_scenario() {
  local name=$1 scen=$2 cfg=$3 target_w=$4
  printf '%b' "$cfg" > "$XDG_CONFIG_HOME/sidescope/config.toml"
  stop_app
  log="$RUNTIME/charts-$name.log"
  SIDESCOPE_VISUAL_GEOMETRY=1 SIDESCOPE_VISUAL_SCENARIO="$scen" chart_launch "$log" "$BIN" --report "$ROOT/tests/fixtures/usage.json"
  swaymsg "resize set width $target_w px" >/dev/null
  wait_for_width "$target_w" 4
  if [[ "$cfg" != *"cores ="* ]]; then
    wait_for_log 'CORE_HEATMAP_ALLOCATION.*expected_height=.*ok=true' "$log" 60
  else
    sleep 0.3
  fi
  kill -0 "$app_pid" || { cat "$log" >&2; exit 1; }
  assert_no_gtk_warnings "$log"
}
chart_cpu_scenario cpu32-640 compact-cpu-32 '' 640
[[ "$(grep -a 'CORE_HEATMAP_ALLOCATION.*expected_height' "$log" | tail -1)" == *" rows=1 expected_height="*"ok=true" ]] \
  || { echo "32 cores at 640 px did not settle on one heatmap row" >&2; cat "$log" >&2; exit 1; }
chart_cpu_scenario cpu32-378 compact-cpu-32 '' 378
[[ "$(grep -a 'CORE_HEATMAP_ALLOCATION.*expected_height' "$log" | tail -1)" == *" rows=2 expected_height="*"ok=true" ]] \
  || { echo "32 cores at 378 px did not settle on two heatmap rows" >&2; cat "$log" >&2; exit 1; }
chart_cpu_scenario cpu9 compact-cpu-9 '' 640
[[ "$(grep -a 'CORE_HEATMAP_ALLOCATION.*expected_height' "$log" | tail -1)" == *" rows=1 expected_height="*"ok=true" ]] \
  || { echo "9 cores (above the eight-core grid limit) must be one heatmap row" >&2; cat "$log" >&2; exit 1; }
chart_cpu_scenario cpu32-grid compact-cpu-32 '[cpu]\ncores = "grid"\n' 640
! grep -aq 'CORE_HEATMAP_ALLOCATION' "$log" || { echo "explicit grid must not draw a heatmap" >&2; cat "$log" >&2; exit 1; }
chart_cpu_scenario cpu32-hidden compact-cpu-32 '[cpu]\ncores = "hidden"\n' 640
! grep -aq 'CORE_HEATMAP_ALLOCATION' "$log" || { echo "hidden cores must not draw a heatmap" >&2; cat "$log" >&2; exit 1; }
printf 'enabled = []\ndensity = "comfortable"\n' > "$XDG_CONFIG_HOME/sidescope/config.toml"

log="$RUNTIME/charts-details.log"
GTK_A11Y=test SIDESCOPE_VISUAL_SCENARIO=charts-details chart_launch "$log" "$BIN" --report "$ROOT/tests/fixtures/usage.json"
wait_for_log 'CHART_A11Y plot_label=true card_label=true' "$log" 40
grep -q 'CHART_A11Y plot_label=true card_label=true' "$log"
require_keyboard
wtype -d 100 'abc' -k Return
wait_for_log 'CHART_DETAILS visible=true' "$log" 80
wait_for_log 'CHART_DETAILS_UPDATE' "$log" 80
grep -q 'CHART_DETAILS visible=true' "$log"
grep -q 'CHART_DETAILS_UPDATE visible=true same_widgets=true' "$log"
chart_geometry
grim -g "$x,$y ${width}x${height}" "$base-details-open.png"
grim -o HEADLESS-1 "$base-details-open-output.png"
require_keyboard
wtype -k Escape
wait_for_log 'CHART_DETAILS visible=false' "$log" 80
assert_no_gtk_warnings "$log"
printf 'Chart Details keyboard and in-place update verified: %s-details-open.png\n' "$base"

stop_app
hang="$RUNTIME/hang"
mkdir -p "$hang"
ex="$ROOT/examples/charts"
cat > "$RUNTIME/fake-quota.sh" <<'SH'
#!/bin/sh
while [ "$#" -gt 0 ]; do
  case "$1" in --from) from=$2 ;; --to) to=$2 ;; esac
  shift
done
end=$(date -u -d "$to" +%s)
at() { date -u -d "@$((end - $1 * 60))" +%Y-%m-%dT%H:%M:%SZ; }
printf '{"schemaVersion":1,"generatedAt":"%s","range":{"from":"%s","to":"%s"},"retentionDays":7,"truncated":false,' "$(at 0)" "$from" "$to"
printf '"accounts":[{"provider":"claude","accountKey":"acct-a","accountLabel":"Work","at":["%s","%s","%s","%s","%s","%s","%s"],' \
  "$(at 130)" "$(at 115)" "$(at 100)" "$(at 85)" "$(at 70)" "$(at 15)" "$(at 5)"
printf '"windows":[{"id":"five_hour","label":"five_hour","percent":[64,71.5,80,88.25,6,9,14],'
printf '"resets":[{"index":0,"resetsAt":"%s"},{"index":4,"resetsAt":"%s"}],"edges":[{"index":4,"kind":"reset_changed","utilizationDelta":null}]}]}]}\n' "$to" "$to"
SH
chmod +x "$RUNTIME/fake-quota.sh"
{
  printf 'enabled = []\ndensity = "comfortable"\n'
  cat <<TOML
[[chart_sources]]
id = "spend"
command = ["$ex/synthetic-spend.sh", "--from", "{from}", "--to", "{to}", "--timezone", "{timezone}"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"

[[chart_sources]]
id = "latency"
command = ["/bin/sh", "-c", "echo run >> '$RUNTIME/latency-calls'; exec '$ex/synthetic-latency.sh' \"\$@\"", "sh", "--from", "{from}", "--to", "{to}", "--timezone", "{timezone}"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"
refresh_seconds = 60

[[chart_sources]]
id = "observed"
command = ["python3", "$ex/quota-observed.py", "--account-key", "acct-a", "--window", "five_hour", "--from", "{from}", "--to", "{to}", "--timezone", "{timezone}", "--producer", "$RUNTIME/fake-quota.sh"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"
refresh_seconds = 300

[[chart_sources]]
id = "hung"
command = ["$ROOT/tests/fixtures/charts/runtime/hang.sh", "$hang"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"
timeout_seconds = 60

[[chart_cards]]
id = "spend-line"
source = "spend"
kind = "time-series"
metric = "amount"
group_by = ["project"]

[[chart_cards]]
id = "spend-ranking"
source = "spend"
kind = "ranked-bars"
metric = "amount"
group_by = ["project"]

[[chart_cards]]
id = "latency-line"
source = "latency"
kind = "time-series"
metric = "latency_ms"
group_by = ["service"]

[[chart_cards]]
id = "observed-line"
source = "observed"
kind = "time-series"
metric = "observed_percent"
title = "Last observed five-hour quota (sampled gauge)"
summary = "last"
group_by = []

[[chart_cards]]
id = "hung-card"
source = "hung"
kind = "time-series"
metric = "amount"
title = "Hung source"

TOML
  sed 's#"agent-activity", "ledger", "series"#"'"$ex"'/fake-ledger.sh", "ledger", "series"#' "$ex/agent-activity.toml"
} > "$XDG_CONFIG_HOME/sidescope/config.toml"
cp "$XDG_CONFIG_HOME/sidescope/config.toml" "$RUNTIME/chart-config-before.toml"
log="$RUNTIME/charts-live.log"
chart_launch "$log" "$BIN" --live
for _ in {1..120}; do
  if grep -q 'CHART_SOURCE id=spend dataset=true' "$log" \
    && grep -q 'CHART_SOURCE id=latency dataset=true' "$log" \
    && grep -q 'CHART_SOURCE id=observed dataset=true' "$log" \
    && grep -q 'CHART_SOURCE id=recent dataset=true' "$log" \
    && grep -q 'CHART_SOURCE id=daily dataset=true' "$log"; then break; fi
  sleep 0.1
done
for id in spend latency observed recent daily; do grep -q "CHART_SOURCE id=$id dataset=true error=none" "$log"; done
sleep 1.2
[[ $(wc -l < "$RUNTIME/latency-calls") -eq 1 ]] || { echo "latency source ran $(wc -l < "$RUNTIME/latency-calls") times at startup" >&2; exit 1; }
swaymsg '[title="Sidescope"] focus' >/dev/null
wtype -d 100 'abc'
chart_capture_pair "$base-live"
chart_geometry
wtype -d 30 -k Page_Up -k Page_Up -k Page_Up -k Page_Up -k Page_Up -k Page_Up -k Page_Up -k Page_Up -k Page_Up -k Page_Up
sleep 0.25
grim -g "$x,$y ${width}x${height}" "$RUNTIME/live-before-j.png"
wtype -d 80 'jjjj'
sleep 0.3
grim -g "$x,$y ${width}x${height}" "$RUNTIME/live-after-j.png"
if cmp -s "$RUNTIME/live-before-j.png" "$RUNTIME/live-after-j.png"; then
  echo 'J did not scroll while a chart source was hung' >&2; exit 1
fi
[[ -s "$hang/child" && -s "$hang/descendant" ]]
child=$(< "$hang/child"); descendant=$(< "$hang/descendant")
kill -0 "$child" && kill -0 "$descendant"
kill -TERM "$app_pid"
for _ in {1..50}; do kill -0 "$app_pid" 2>/dev/null || break; sleep 0.05; done
if kill -0 "$app_pid" 2>/dev/null; then echo 'SIGTERM did not stop the stripe' >&2; exit 1; fi
wait "$app_pid" || :
app_pid=""
sleep 0.2
if kill -0 "$child" 2>/dev/null || kill -0 "$descendant" 2>/dev/null; then
  echo "Hung chart source survived SIGTERM: child=$child descendant=$descendant" >&2; exit 1
fi
cmp "$RUNTIME/chart-config-before.toml" "$XDG_CONFIG_HOME/sidescope/config.toml"
assert_no_gtk_warnings "$log"
cp "$log" "$base-live-geometry.log"
printf 'Live charts verified: spend/latency/columns profile loaded, hung source never blocked GTK, SIGTERM left no orphan (child %s, descendant %s)\n' "$child" "$descendant"

{
  printf 'enabled = []\ndensity = "comfortable"\n'
  cat <<TOML
[[chart_sources]]
id = "observed"
command = ["python3", "$ex/quota-observed.py", "--account-key", "acct-a", "--window", "five_hour", "--from", "{from}", "--to", "{to}", "--timezone", "{timezone}", "--producer", "$RUNTIME/fake-quota.sh"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"
refresh_seconds = 300

[[chart_cards]]
id = "observed-line"
source = "observed"
kind = "time-series"
metric = "observed_percent"
title = "Last observed five-hour quota (sampled gauge)"
summary = "last"
group_by = []
TOML
} > "$XDG_CONFIG_HOME/sidescope/config.toml"
log="$RUNTIME/charts-sampled.log"
chart_launch "$log" "$BIN" --live
wait_for_log 'CHART_SOURCE id=observed dataset=true' "$log" 100
grep -q 'CHART_SOURCE id=observed dataset=true error=none' "$log"
sleep 0.2
chart_capture_pair "$base-sampled"
assert_no_gtk_warnings "$log"
printf 'Sampled gauge captured: %s-sampled-*.png\n' "$base"
