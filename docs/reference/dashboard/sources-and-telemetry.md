---
title: "Built-in dashboard: sources and local telemetry"
status: accepted
stage: CURRENT
verified: 2026-12-10
verified_commit: 360bb59
covers:
  - src/lib.rs
  - src/dashboard.rs
  - src/weather.rs
  - src/process.rs
tags: [reference, dashboard, telemetry, weather, ai-usage]
summary: "How AI usage reports, Linux local telemetry, Open-Meteo weather and modeled air quality, and bounded subprocesses are parsed, validated, refreshed, and retained as stale on failure."
---

# Built-in dashboard: sources and local telemetry

**Status:** Verified 2026-12-10 against `360bb59`. MEASURED: Rust unit and CLI tests on synthetic fixtures and local `/proc` smoke checks. UNMEASURED: live authenticated `ai-usagebar` accounts and owner-location Open-Meteo requests. Orientation: [README](README.md).

Three independent source adapters feed `DashboardData` off the GTK main thread: a versioned JSON report parser for `ai-usagebar`, a Linux `/proc` and `statvfs` sampler with bounded session histories, and explicit-location Open-Meteo forecast and air-quality parsers. Each source refreshes on its own schedule and degrades independently to `CardState::Stale` or `CardState::Unavailable`.

## AI usage report normalization

`cards_from_json_at` and `visible_cards_at` in `sidescope` parse `UsageReport` (`schema_version == 1`) emitted by `ai-usagebar usage --json`:

- **Report-driven inventory.** The report defines which agents appear, in report order. Named accounts (such as `anthropic@work`) group under their base target (`base_target`), with an unnamed entry taking precedence when both exist. `PROVIDER_LABELS` supplies short eyebrows for known targets; any other reported agent renders using its own `display_name`. When `enabled` is set in `config.toml`, `visible_cards_at` narrows the output to those IDs in configured order and emits an unavailable card (`missing_card`) for any configured ID absent from the report.
- **Balance-only providers (`openrouter`, `deepseek`).** `balance_metrics` extracts a single monetary `Current balance` row without a progress bar (`fraction: None`), reading `UsageSection::Text` and `UsageSection::Metric` balance entries first and then `entry.metrics`. For DeepSeek percentage-headline metrics labeled `"Balance"`, `balance_amount` falls back to the explicit remaining amount before `" of "` in `detail`.
- **OpenRouter key details.** `openrouter_metrics` appends optional `Per-key limit` (`openrouter_key_limit`) and `Usage by period` (`openrouter_key_spend`) money rows without quota bars, and `openrouter_note_lines` routes optional `Tier` and `Recent models` blocks to `Info` only.

> [!WARNING]
> Never treat OpenRouter's consumed-credit comparison prose as remaining balance, and never synthesize daily spend history from balance changes. Balance-only cards explicitly state that dated daily spend history is unavailable.

- **Quota windows and pace.** Non-balance providers normalize 5-hour and weekly window labels (`metric_label`) and cap Antigravity to four rows (hiding `Claude & GPT OSS` unless `show_agy_gpt_oss = true`) and other providers to three rows. For Muse Code, a report carrying no metrics falls back to text spend/call rows (`spend_metrics`) without progress bars. When a quota reports `reset_at` and `window_secs`, `elapsed_pct_from_window` computes elapsed percentage from the clock even when the reading is stale, while `Pace` verdicts (`used - elapsed`) are emitted **only** for current, non-error readings.
- **Freshness.** `freshness_text` formats source timestamps as coarse relative ages (`just now`, minutes, hours, days), clamping future timestamps to `just now` and falling back to raw text on unrecognized formats.

## Linux local telemetry

`Sampler` in `dashboard` runs on a dedicated background thread and pushes snapshots through a single-slot bounded channel so an inactive UI never accumulates backlogged samples:

- **CPU (`parse_cpu`, `cpu_percent`).** Reads `/proc/stat`, taking up to eight counter fields per `cpu` and `cpuN` row (`idle + iowait` vs total, using checked arithmetic). Requires two samples before emitting percentages; missing or reset counters insert `None` into that core's `History` rather than zero, and removed cores are pruned from `histories`. Graphs sort with `Total` first followed by logical cores in numeric order.
- **Memory and swap (`parse_memory`).** Reads `/proc/meminfo` in `kB`, computing RAM used as `MemTotal - MemAvailable` and swap used as `SwapTotal - SwapFree`. RAM and swap are kept separate; when `SwapTotal == 0`, swap history is removed and the metric notes that no swap is configured.
- **Network (`parse_network`, `network_rate`).** Reads `/proc/net/dev`, ignoring `lo` and matching interfaces individually between consecutive samples so hotplugged or reset interfaces cannot produce aggregate spikes. Receive and transmit rates share a bounded `History` whose Y ceiling auto-scales to the maximum observed rate in the window (floored to prevent zero-height scales) and labels the active range (`auto Y 0–…`). Virtual interfaces may double-count traffic.
- **Root disk (`root_disk`, `disk_usage`).** Calls `libc::statvfs("/")` and computes `Used = (f_blocks - f_bfree) * f_frsize` and `Available = f_bavail * f_frsize` with checked arithmetic, rejecting `f_bavail > f_bfree` or `f_frsize == 0`.

> [!WARNING]
> Do not compute disk `Used` as `total - available`. `Used` must match `df` (`f_blocks - f_bfree`) while `Available` uses `f_bavail` so root-reserved blocks are excluded from normal-user free space without inflating `Used`.

- **Stale retention.** On any local read failure, `Sampler::retain` appends a missing (`None`) slot to that subsystem's histories and returns the last cached `Card` marked `CardState::Stale` (or `CardState::Unavailable` if no sample has succeeded yet). Hardware `hwmon` sensors (`sensors::Sampler`) run in the same loop and append their card to the local vector.

## Open-Meteo weather and modeled air quality

`WeatherConfig` and parsers in `weather` stay completely dormant when `[weather]` is absent from `config.toml`, returning `unconfigured_cards()` with zero network traffic:

- **Validation.** `WeatherConfig::validate` requires finite latitude and longitude within geographic bounds, a non-empty non-control-character `place` label, and closed `Units` (`celsius` default or `fahrenheit`). Coordinates are sent to Open-Meteo; `place` stays local.
- **Forecast (`forecast_card`).** Validates unit agreement (`current_units.temperature_2m`), ISO-8601 timestamps, strictly increasing hourly and daily series, at least twelve upcoming hourly entries from `current.time`, and at least five daily entries. Temperatures are stored in tenths of the configured unit (`WeatherDisplay`) to keep the presentation `Eq` and testable. Null hourly temperatures and null or reversed daily `(low, high)` bounds remain `None` rather than inventing values.
- **Modeled air quality (`air_card`).** Reads non-negative finite `us_aqi` and `pm2_5`, categorizes US AQI into standard bands, and explicitly labels the card as Open-Meteo / CAMS ENSEMBLE modeled data (not PurpleAir or a local sensor, and not a health advisory).
- **Serialized refresh and stale retention.** `refresh_weather` in `main` guards against overlapping runs with a `busy` flag, fetches forecast and air endpoints sequentially off the GTK thread, and calls `merge_remote`. On failure, any prior ready/stale card is retained as `CardState::Stale` with a bounded single-line `REFRESH FAILED` note replacing any previous failure line so notes never grow unboundedly.

## Subprocess boundary

Dashboard subprocesses (`ai-usagebar usage --json` and `curl`) use `process::output` and `process::json_url`, which wrap the shared isolated process-group runner documented in [command runtime](../command-charts/command-runtime.md#process-boundary):

- Commands run with inherited environment and no shell expansion; `stderr` is discarded (`CaptureLimits::stderr = 0`) and `stdout` over the output bound is refused rather than truncated.
- `curl_command` passes `--disable` as its **first argument** so ambient `~/.curlrc` options or credentials are never loaded, enforces `--proto =https`, and sets connect, total, and file-size limits beneath the outer runner deadline.

## What this layer is not

- Not a credential store or provider SDK; authentication belongs to `ai-usagebar` in the user's environment.
- Not a cross-platform telemetry collector (local `/proc` and `statvfs` sampling is Linux-only) or a persistent time-series store.
- Not a commercial weather integration; free Open-Meteo endpoints carry CC BY 4.0 attribution and non-commercial terms.

## What a designer can change here

Change cadences, timeouts, or history capacity in `Current values` owners without altering the rendering contract. Adding a new remote source requires explicit opt-in configuration, `curl --disable` (or another bounded runner), independent `merge_remote` retention, and synthetic fixtures in `tests/fixtures/`.

## Current values

Verified at `360bb59`.

| Value | Setting | Defined in |
| :--- | :--- | :--- |
| Local telemetry cadence | 2 s | `SAMPLE_SECS` in `dashboard` |
| Local history capacity / span | 120 slots (4 min) | `HISTORY_LIMIT`, `HISTORY_WINDOW_SECS` in `dashboard` |
| Local sample channel capacity | 1 slot (`mpsc::sync_channel(1)`) | `start_local_sampling` in `main` |
| Network auto-Y minimum ceiling | 1024 B/s (1 KiB/s) | `Sampler::network_card` in `dashboard` |
| AI usage report auto-refresh / timeout | 300 s (5 min) / 45 s | `REFRESH_INTERVAL_SECS`, `refresh` handler in `main` |
| Weather & air auto-refresh | 1800 s (30 min) | `REFRESH_SECS` in `weather` |
| Subprocess stdout bound | 1 MiB (1,048,576 B) | `OUTPUT_LIMIT` in `process` |
| `curl` connect / max-time / outer timeout | 10 s / 20 s / 25 s | `curl_command`, `json_url` in `process` |
| GTK poll intervals (report / local & weather) | 100 ms / 200 ms | `main` |
| `WeatherConfig` coordinate & place bounds | lat `-90..=90`, lon `-180..=180`, place 1–80 chars | `WeatherConfig::validate` in `weather` |
| Usage report schema version | 1 | `cards_from_json_at` in `lib` |

## Where the code lives

- `sidescope` (`src/lib.rs`) — `UsageReport`, `Card`, `CardMetric`, `Graph`, `CardState`, `Pace`, `visible_cards_at`, `cards_from_json_at`, `freshness_text`.
- `dashboard` (`src/dashboard.rs`) — `Sampler`, `History`, `parse_cpu`, `cpu_percent`, `parse_memory`, `parse_network`, `network_rate`, `disk_usage`, `demo_cards`, `busy_cpu_demo`.
- `weather` (`src/weather.rs`) — `WeatherConfig`, `Units`, `WeatherDisplay`, `Glyph`, `forecast_card`, `air_card`, `unconfigured_cards`, `demo_cards`.
- `process` (`src/process.rs`) — `output`, `json_url`, `curl_command`, `run_bounded`.
