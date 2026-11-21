---
title: "Compact dashboard plan"
date: 2026-11-21
status: accepted
stage: DECIDED
next: "Run Shared foundation tasks F1 to F3 serially; then the Dashboard and CPU lane and the Chart presentation lane in parallel; then Integration and verification"
depends-on:
  - compact-dashboard.md
tags: [plan, dashboard, charts, cpu, clock]
summary: "Build hand-off for the compact dashboard design: one serial foundation, two disjoint lanes, one serial integration, grounded in the tree at de0b1bb."
---

# Compact dashboard plan

**Written against `de0b1bb`, 2026-11-21** (code is identical to `d9a9d59`; both bug repairs, `a581e1e` and `d9a9d59`, are in).
**Design:** [compact-dashboard.md](compact-dashboard.md), accepted. Requirements: [request](../requests/compact-dashboard.md). Current-code facts: [research](../research/compact-dashboard.md). Tasks: [docs/tasks/compact-dashboard.md](../tasks/compact-dashboard.md).

Precedence: the design wins on behavior, the tree wins on fact, this file is advice and the first thing to be wrong. Stop and report, do not commit, when: a red test is not red as predicted, a named file is dirty with someone else's work, a named symbol is gone, the fix needs a file outside the task's fence, or a gate fails outside the task's scope.

Coverage: primary items 1 to 5 (CPU cores; layout; compact card; money and counts; cumulative), the 12-hour clock ruling and both repaired bugs are all built here. Item 6 (previous-day comparison) is **not built**: the only item-6 work is a test that `compare` is rejected as an unknown key (F1). It is never a prerequisite. The stale-mark observation is unconfirmed and gets no change.

## Corrections to the design's assumptions (A1 to A6, read from the tree)

| Id | Finding | Consequence (mechanics only) |
| :--- | :--- | :--- |
| A1 | Screen-fit does not count the chart section at all: `sync_chart_section` (`main.rs:2328`) appends it as a sibling after the one `fit_cards_layout` body. Density budgets cover only built-in cards. | With `layout`, the stack becomes `[body-before, chart-section, body-after]`; each body goes through `fit_cards_layout` with its own `cpu_index`. The chart section stays uncounted, as today. |
| A2 | The demo CPU data is whatever `dashboard.rs` samples from the host; scenarios fix nothing. | The dashboard lane adds a synthetic 32-core scenario; scenarios that pin grid geometry (`CORE_ROW_GEOMETRY`, `FIT_PLAN`, `cards_layout` height assert) set `cpu.cores = "grid"` in their config. |
| A3 | **Corrected.** `enabled` has no known-id set: `parse_config("enabled = ['not-a-provider']")` is accepted (`lib.rs` test), because ai-usagebar may report agents this build does not name. The only fixed set is `PROVIDER_LABELS` (`lib.rs:~110`). | `layout` accepts: the reserved ids, and a provider id from `PROVIDER_LABELS`. Any other id is the design's "unknown id" error, listing the valid ids. An unlisted reported agent is still placed by `providers`. A provider id matches `base_target`, so `anthropic` places every `anthropic@work` entry. |
| A4 | `CardIntent` and the report rows are plain `Serialize` structs; `chart_cli::report` has no version field tied to rows. Additive fields do not need a version bump. | `accumulate`, `style`, `plot_height` join the intent block; cumulative cells join rows. Existing report tests that compare whole blocks are updated, not loosened. |
| A5 | Human clocks: `chart_view::format` (`local_text`, `exact_local_text`, `axis_time`, `range_text`), `main.rs:230` `local_check_time` (`%H:%M:%S`), `weather.rs:142` (`&h.time[11..16]`), `main.rs:3676` (tooltip prints raw `hour.time`, an ISO string), `main.rs:3691` (weather axis `[11..16]`). `main.rs:3727` `%a %d` is a date, not a clock. No other `HH:MM` surface exists in `src`. | Those five sites are the clock boundary. `hourly_description` is also a human surface. |
| A6 | Badges are built in `present_card`; `incomplete` is the only one a compact mark replaces. `so far` and `estimate` were already moved by `d9a9d59`. | No new finding. |

## Shared contracts (names are the contract; bodies are not)

All of these land in the foundation, so both lanes compile against them.

```rust
// src/clock.rs (new, GTK-free, in the library)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum ClockStyle { #[default] #[serde(rename = "12h")] TwelveHour, #[serde(rename = "24h")] TwentyFourHour }
pub struct ClockParts { pub hour: u8, pub minute: u8, pub second: Option<u8>, pub nanos: u32 }
pub fn clock_text(style: ClockStyle, parts: ClockParts) -> String;   // "1:30:05.123456789 PM" | "13:30:05.123456789"; seconds omitted when None, fraction only with seconds, trailing zeros trimmed
pub fn axis_clock_text(style: ClockStyle, hour: u8, minute: u8) -> String; // "9 AM", "9:30 AM", "12 AM" | "09:00"
pub fn iso_local_clock_text(style: ClockStyle, iso: &str) -> Option<String>; // "2026-10-05T15:00" -> "3:00 PM" | "15:00"; None when malformed
// src/lib.rs
pub struct PresentOptions { pub clock: ClockStyle }                  // Default; Copy
pub enum CpuCores { Auto, Grid, Heatmap, Hidden }                    // "auto" default
pub struct CpuConfig { pub cores: CpuCores }                         // deny_unknown_fields
pub enum CardStyle { Full, Compact }                                 // "full" default
// AppConfig += clock: ClockStyle, cpu: CpuConfig, layout: Option<Vec<String>>
// ChartCardConfig += style: CardStyle, plot_height: Option<u16>, accumulate: bool
pub struct CoreReading { pub core: usize, pub percent: Option<u8> }  // None = unsampled, never 0
// Card += cores: Vec<CoreReading>   (empty for every non-CPU card)
// src/layout.rs (new, pure)
pub enum Section { Providers, Provider(String), Cpu, Ram, Network, Disk, Sensors, Weather, Air, Charts }
pub fn parse_layout(ids: &[String]) -> Result<Vec<Section>, ConfigIssue>;   // key paths layout[N]; message lists valid ids
pub struct Arrangement { pub before: Vec<usize>, pub after: Vec<usize>, pub charts_visible: bool }
pub fn arrange(cards: &[Card], layout: Option<&[Section]>) -> Arrangement;   // indices into cards; None = legacy order, charts after all
// src/cpu_cores.rs (new, pure)
pub enum CoreView { Grid, Heatmap, Hidden }
pub fn core_view(mode: CpuCores, core_count: usize) -> CoreView;            // auto: <=8 Grid, >8 Heatmap
pub struct HeatmapShape { pub rows: usize, pub per_row: usize, pub cell: u32 }
pub fn heatmap_shape(core_count: usize, width_px: u32) -> HeatmapShape;     // cell >= 16, gap 2, fewest rows, balanced
pub fn heatmap_caption(cores: &[CoreReading], selected: Option<usize>) -> String;
pub fn heatmap_description(cores: &[CoreReading]) -> String;
pub fn heat_step(percent: Option<u8>, steps: u8) -> Option<u8>;             // None = unsampled; Some(0) only for observed 0%
// chart presentation
pub fn present_card_with(facts: &CardFacts, options: PresentOptions) -> ChartCardModel;
pub fn build_model_with(card: &ChartCardConfig, snapshot: &SourceSnapshot, now: Timestamp, options: PresentOptions) -> ChartCardModel;
// format.rs: local_text_with / instant_text_with / interval_text_with / axis_time_with / range_text_with (style as last arg); old names delegate with default
// facts (src/chart/facts.rs)
pub struct CumulativeCell { pub known_subtotal: Option<ChartDecimal>, pub quality: Quality, pub bound: Bound, pub open: bool }
// GroupRow += cumulative: Option<Vec<CumulativeCell>>; CardFacts += cumulative_overflow: Option<usize>
```

The CPU grid keeps parsing nothing new: the `Card.cores` field is the typed source for the heatmap only; grid rows still come from `Graph` labels (design section 4).

## The map

| Path | Owner | Change |
| :--- | :--- | :--- |
| `src/clock.rs` | F1 | new: `ClockStyle`, `clock_text`, `axis_clock_text`, `iso_local_clock_text` |
| `src/lib.rs` | F1 | `AppConfig` keys, `PresentOptions`, `CpuCores`, `CpuConfig`, `Card.cores`, validation call into `layout::parse_layout`; keep the `a581e1e` quota-label code and tests untouched |
| `src/chart/config.rs` | F1 | `CardStyle`, `plot_height`, `accumulate` fields and `validate_card` rules |
| `src/chart/schema.rs`, `docs/reference/command-charts/key-matrix.md` | F1 | three `KeyDescriptor`s, `CARD_RULES` lines (count 6 becomes 8), regenerated by `just charts-matrix` |
| `src/chart_view/format.rs`, `model.rs` (`present_card_with`, `build_model_with` only), `a11y.rs` | F1 | option-taking variants; defaults delegate; times use `clock.rs` |
| `src/chart_cli.rs`, `src/chart_cli/report.rs` | F1 | pass `config.clock` into `card_block`; intent block keys |
| `src/weather.rs` | F1 | `hourly_description_with(&self, ClockStyle)`; old name delegates |
| `src/chart_host.rs` | F1 | `sync_charts(.., options: PresentOptions, anchor: SectionAnchor<'_>)`; `SectionAnchor::{Last, First, After(&gtk::Widget)}` replaces the hard-coded last-child reorder; behavior with `Last` equals today's |
| `src/main.rs` | F1 | one call site (`sync_chart_section`): pass `PresentOptions` from `config.clock` and `SectionAnchor::Last`; no other edit |
| `src/cli.rs` | F1 | help text: new keys, replaces "Chart cards appear below the other cards" |
| `src/layout.rs` | F2 | new: `Section`, `parse_layout`, `arrange` |
| `src/cpu_cores.rs` | F2 | new: `CoreView`, `core_view`, `heatmap_shape`, `heatmap_caption`, `heatmap_description`, `heat_step` |
| `src/chart_view/format.rs` | F2 | `group_digits`, closed `unit_symbol` table, `amount_text`, `tick_text` with symbol |
| `src/chart/facts.rs`, `src/chart/reduce.rs` | F3 | prefix sums beside untouched cells; overflow index |
| `src/chart_cli/report.rs` | F3 | rows carry cumulative cells |
| `src/main.rs` | Dashboard | `cpu_view`, `render_dashboard`, `fit_cards_layout` callers, footer, weather labels, startup wiring, scenarios |
| `src/dashboard.rs` | Dashboard | `cpu_card` fills `Card.cores` |
| `src/cpu_heatmap.rs` | Dashboard | new bin module: the focusable heatmap widget |
| `src/chart_view/{model,widget,draw,rank,palette}.rs`, `src/chart_host.rs` | Chart | compact face, one control, plot style, marks, cumulative line and Details column |
| `tests/clock_presentation.rs` | F1 | new |
| `tests/compact_config.rs` | F1 | new: keys, defaults, rejections, legacy file, `compare` rejected |
| `tests/chart_money.rs` | F2 | new |
| `tests/chart_cumulative_facts.rs` | F3 | new |
| `tests/layout_sections.rs`, `tests/cpu_cores.rs` | F2 | new |
| `tests/chart_compact.rs`, `tests/chart_cumulative_view.rs` | Chart | new |
| `scripts/visual-compact.sh`, `scripts/visual-test.sh`, `tests/fixtures/compact-dashboard/*` | Integration | new script, one hook line, invented fixtures |
| `README.md`, `docs/guide.md`, `config.example.toml`, `docs/reference/command-charts/*`, `docs/qa/compact-dashboard.md`, `roadmap.md` | Integration | docs |

Existing files that will have mechanical edits: every `ChartCardConfig { .. }` and `Card { .. }` literal (`rg -n "ChartCardConfig \{|Card \{" src tests` lists them: `src/lib.rs`, `src/sensors.rs`, `src/dashboard.rs`, `tests/chart_facts.rs`, `tests/chart_open_interval.rs`, `tests/chart_view.rs`, `tests/chart_view_repair.rs`, `tests/chart_integration.rs`). F1 gives them `style: CardStyle::Full, plot_height: None, accumulate: false` and `cores: Vec::new()`. Mechanical only: no assertion edits in that sweep.

## Reuse before you write

- Clock: `chart_view::format::{local_text, exact_local_text, axis_time, range_text}` already take a `ChartZone` and return typed `local.hour/minute`; the 12-hour work reads the same components. `exact_local_text` currently splits the rendered string with `rsplit_once(' ')`; replace with typed components (the design forbids splitting).
- Footer: use the `glib::DateTime::now_local()` accessors (`hour()`, `minute()`, `second()`) and call `clock_text`; drop `format("%H:%M:%S")`.
- Weather: `iso_local_clock_text` over `HourForecast.time` (ISO `YYYY-MM-DDTHH:MM`); `valid_time` (`weather.rs:199`) already proves the shape.
- Config: mirror `SensorConfig` for `CpuConfig` (`#[serde(default)]`, `deny_unknown_fields`); mirror the `top_n` and `stack_by` branches of `validate_card` and its `ConfigIssue` key path form (`chart_cards[0].top_n`). `parse_config_detailed` (`lib.rs:173`) is where `layout` is validated, like `enabled` at `lib.rs:181`.
- Schema: `KEY`/`CARD_KEYS` in `chart/schema.rs` is the source of the key matrix; edit the descriptor, never the generated Markdown (`just charts-matrix`; `tests/chart_cookbook.rs::the_key_matrix_is_the_generated_schema_text` fails when stale).
- Sums: `chart::reduce::sum_cells` is the only summing rule. Cumulative cells call it on prefixes; they never add decimals directly. `ChartDecimal::checked_add` refuses overflow.
- Tests: `tests/common` (`source_toml`, `card_toml`, `run`); `build_model` plus a Cairo `ImageSurface` and `hit_test` in `tests/chart_view.rs`; `chart_host::demo_entries(scenario)` for widgets; `tests/charts_cli_run.rs` for the report's `display` block as headless proof; `tests/chart_open_interval.rs` as the pattern for a source-named regression file.
- CPU: `dashboard.rs::cpu_card` already holds `Option<u64>` per core; fill `CoreReading.percent` from the same value that formats the label. `history_plot` (`main.rs:3244`) is the Cairo-in-`DrawingArea` sibling to copy for drawing; `plot::core_label_parts` stays for grid only.
- Density: `density::plan(heights, cpu, cpu_height, width, available)` is unchanged; the dashboard lane calls it once per group.

## House style that is not obvious

- Presentation text is derived from typed facts in `present_card`; the renderer never parses a string and never sums. Mirror this for every new string.
- A source-named regression file per defect or feature (`tests/chart_open_interval.rs` is the model); tests drive public interfaces (`parse_config`, `build_model`, `report`), never a seam opened for the test.
- No global, static or environment presentation state. `SIDESCOPE_VISUAL_*` env vars are scenario selectors for the demo only.
- Gate wrapper: `./scripts/native-env.sh cargo ...` via `just`; AGENTS.md says `just check-ci` is the read-only gate and `just done` adds a clean-tree check.

## Traps

| Trap | Symptom or reason |
| :--- | :--- |
| `%p` or locale | Empty meridiem on some locales; use literal `AM`/`PM` from `clock.rs` |
| Fraction after the meridiem | `1:30:05 PM.123`; fraction attaches to seconds, before `PM` |
| Midnight and noon | `0:30 AM` or `12:30 AM` confusion; hour 0 is `12`, hour 12 is `12 PM`, 13 to 23 subtract 12 |
| DST repeated hour | Both passes print `1:30 AM`; the `-04:00`/`-05:00` offset in `local_text` is what tells them apart, so never drop it. Axis labels carry no offset by design |
| 12-hour axis is wider | `12:30 AM` collides at 378 px; chart lane's tick thinning applies to both styles |
| Protocol timestamps | `card_block` carries RFC 3339 fields, requests and argv; none passes through `ClockStyle`. F1 test compares serialized machine fields across both styles byte for byte |
| `deny_unknown_fields` | `AppConfig`, `ChartCardConfig`, `CpuConfig` reject new keys until added; `compare` must stay rejected |
| `f64` for money | Grouping and symbol operate on the exact `format_fixed` string. The only `f64` use is the magnitude threshold that picks places. 24 integer digits group correctly |
| Tiny values | `$0.00001` must print `<$0.0001`, never `$0`; a count of `0.4` is not `0`. Zero prints `$0` only when observed zero |
| Sign and symbol | `amount_text` prints an ASCII `-` today and `>-0.0001` for a tiny negative. Keep the sign character `amount_text` already prints and place the symbol after it (`-$12.50`, `>-$0.0001`); the design's `−$12.50` is typographic shorthand for the same rule. Cheap, and the implementer's; do not switch characters elsewhere |
| Missing is not zero | Marks come from `SummaryFacts`, not text: no value is `—`, observed zero is `$0`; open interval with no unknown is exact plus `so far`; estimate gets no mark |
| Ranked gauges | `Quantity::Gauge` rows keep their sampled wording and `top_n` applies to ranked only; no `so far`, no cumulative |
| Scalar unknown units | A unit not in the symbol table keeps the suffix form (`20,000 responses`); `percent` stays `%`; an empty unit prints the bare number |
| Open buckets | An open right-edge interval is complete-so-far after `d9a9d59`; cumulative and marks use `includes_open_interval`, not `quality == Partial`. Do not reintroduce the downgrade |
| Reload and caches | Config is read once; `render_dashboard` caches by `(theme, density, width, height)` and card ids (`RENDER_CACHE`); layout and cpu mode join that key, or a stale body is reused. Chart card rebuild identity is `(id, kind, style, plot_height)` |
| Focus | Reordering the chart section uses `reorder_child_after`, never remove and append; the focused plot and an open Details popover must survive theme, density and data updates |
| Responsive layout | Wide stack is more than 500 px; 640 px wide packs two columns, 378 px one; `fit_cards_layout` falls back to one column when the widest card does not fit. The heatmap card spans both columns in the wide stack and keeps id `cpu` |
| Theme CSS | Chart CSS is a separate provider at priority application + 3 reloaded on theme change (`palette::css`); the heatmap draws with Cairo from the active theme and adds no CSS |
| CLI equality | `display` block, window and `accessible_name` all come from one `present_card_with`; a test asserts the compact headline equals the report's `display.headline` |
| Old tests | Assertions of `1250 USD`, `09:00` and `*` rows change meaning by decree. Rewrite each to the new default form; where a test wants the old form, select it explicitly with `ClockStyle::TwentyFourHour`. Never relax an assertion until it passes |

## Tasks

### Shared foundation

One worker, three serial commits. Nothing else runs until F3 lands. After F3, `cargo build --all-targets` compiles with both lanes' interfaces present, so the lanes need no edits to each other's files.

**F1: configuration, clock, presentation options** (independent)

- **Settled** (do not re-open): `clock = "12h" | "24h"`, default `12h`; one pure `ClockStyle` in presentation options; existing public signatures stay and render the default; no global or environment state; forms in design section 3.2; applies to chart axes, readouts, ranges, Info, Details, CLI `display` and text, footer and weather; never producer prose, argv or machine timestamps. `cpu.cores`, `layout`, `style`, `plot_height`, `accumulate` keys and rejections as design section 2. Item 6: no `compare` key.
- **Preconditions:** `git rev-parse HEAD` descends from `de0b1bb`; `git status --short` clean; `rg -n "fn local_text|fn hourly_description" src` finds both.
- **Tests first (red):** create `tests/clock_presentation.rs` and `tests/compact_config.rs`, then `./scripts/native-env.sh cargo test --test clock_presentation --test compact_config` and confirm compile failure or red for each case.
  - Clock: noon, midnight, `12:59 PM`, `1:00 AM`; seconds; fraction `.5` and `.123456789` before the meridiem; zone offset kept; repeated DST hour gives two different strings (`1:30 AM -04:00`, `1:30 AM -05:00`); skipped hour absent; axis `9 AM`, `9:30 AM`, `12 AM`, `12 PM`; `range_text` `9:00 AM–5:30 PM`; both styles; old-name function output equals `_with(default)`; `iso_local_clock_text` valid and malformed; weather `hourly_description` 12-hour by default and 24-hour on request; CLI `charts run` text and `display` 12-hour by default and `clock = "24h"` restores; report machine fields and argv byte-identical between styles (use the replay fixtures under `tests/fixtures`).
  - Config: each key's default; each rejection with its key path (`clock`, `cpu.cores`, `layout[2]` with valid ids listed, empty `layout`, duplicate, `chart_cards[0].plot_height` 47/401, plot_height on ranked-bars, `accumulate` on a non-time-series, on a gauge metric, with `summary = "last"`); `[cpu] extra = 1` rejected; `compare = "previous-day"` rejected as unknown; a legacy file (no new keys) parses to defaults; `layout = ["charts", "anthropic"]` valid, `layout = ["anthropic@work"]` rejected.
- **Change:** files in the map for F1. `ClockStyle` lives in `src/clock.rs` and is re-exported from `lib.rs`. `local_text` and siblings gain `_with` variants; the footer and weather call sites in `main.rs` are **not** edited here (Dashboard lane owns them). Regenerate with `just charts-matrix`.
- **Gates:** the two new test files green; `./scripts/native-env.sh cargo test` green after rewriting only the assertions whose expected strings are 24-hour or default-clock by decree (list them in the report); `just format`; `just check-ci`.
- **Fences:** do not touch `src/chart_view/{widget,draw,rank,palette}.rs`, the CPU or layout parts of `main.rs`, `dashboard.rs` logic, `scripts/`; do not touch the quota-label code or tests (`a581e1e`) or `tests/chart_open_interval.rs` assertions. Fence tier: a worker-discipline rule, checked by `git diff --stat` in the report.
- **Commit:** `feat(config): clock, cpu and layout keys, 12-hour presentation default`
- **Report:** the red run, the green run, the list of rewritten assertions with their old and new strings.

**F2: pure interfaces for layout, cores and money** (after F1)

- **Settled:** `layout` semantics, design section 5 (absent is legacy order; present means listed in order, unlisted hidden; empty listed section valid; `providers` is every enabled provider not named individually; `charts` contiguous in `chart_cards` order). `cpu.cores` modes and heatmap geometry, design section 4 (cells at least 16 px, 2 px gap, fewest rows, balanced; 32 cores one row at 640 px, two rows of sixteen at 378 px; `auto` grid up to 8, heatmap above). Money, design section 7 (commas in the exact string; `USD` is a `$` prefix from a closed table; other units suffix; `<$0.0001`; ticks `$1.2k`).
- **Tests first (red):** `tests/layout_sections.rs`, `tests/cpu_cores.rs`, `tests/chart_money.rs` through the library's public functions: `parse_layout`/`arrange` (charts first, charts mid, provider id with `providers`, hidden sections absent, duplicate and unknown errors, empty provider section, legacy `None`, indices into a `Vec<Card>` of invented ids); `core_view` for 8, 9, 32; `heatmap_shape(32, 616)` and `(32, 354)` giving one and two rows, balanced, and widths for 1, 9, 33 cores; `heat_step(None)` differs from `heat_step(Some(0))`; caption for busiest, ties (lowest index), all unsampled (`busiest —`), selected `Core 7 · 12%`; description names count, busiest, unsampled count and every reading; money at 999, 1,000, 1,234,567.5, 24 integer digits, negative, `<$0.0001`, `0` observed, `€`-less `EUR` suffix, `responses` suffix, `percent`, empty unit; `tick_text` with symbol. Command: `./scripts/native-env.sh cargo test --test layout_sections --test cpu_cores --test chart_money`.
- **Change:** `src/layout.rs`, `src/cpu_cores.rs` (new, exported from `lib.rs`); `format.rs` grouping and symbol table. Rewrite, not repair, tests asserting `1250 USD` shapes (`tests/chart_view.rs`, `tests/chart_view_repair.rs`, `tests/chart_open_interval.rs`, `tests/charts_cli_*.rs`, `tests/chart_quota_wrappers.rs` as found by `rg -n " USD" tests`), and record each. The ranked-row mark rule is **not** here; it belongs to the Chart lane.
- **Gates:** new tests green; `cargo test` green; `just format`; `just check-ci`.
- **Fences:** as F1 plus `src/chart_view/model.rs` ranked value code; no GTK widget code.
- **Commit:** `feat(charts): grouped money text, pure layout and core-view interfaces`
- **Report:** red and green runs; the rewritten assertions.

**F3: cumulative facts and report rows** (after F2)

- **Settled:** design section 8 facts half: `reduce_card` adds, beside each row's untouched `cells`, `cumulative` cells produced by `sum_cells` over prefixes; the last cell's subtotal, quality and bound equal the summary's, exactly, including across time holes; with `group_by`, endpoints sum to the headline; only a declared Partial or Missing cell changes prefix quality and bound (by `sum_cells` rules, no `f64`); a time hole between non-touching intervals adds no cell and changes no value, quality or bound (the renderer breaks the line from the interval times, no cell is invented); leading Missing cells have `known_subtotal: None`; a declared zero is an observed zero; `checked_add` refusal sets `cumulative_overflow` to the first affected interval index and later cells have no value; open interval cell has `open: true`; gauge metric yields no cumulative. The intent block lists `accumulate`, `style`, `plot_height`.
- **Tests first (red):** `tests/chart_cumulative_facts.rs` through `reduce_card` and `chart_cli` report: endpoint equals summary and `display.headline` (complete, grouped, open interval, partial middle cell, missing cell, leading missing, declared zero, exact Complete cells separated by a time hole (endpoint Complete and Exact, no invented cell), a hole plus an explicit missing cell, all unknown, overflow at 24 digits, gauge refused with the existing refusal), rows' original `cells` unchanged, `accumulate = false` produces `None`. `./scripts/native-env.sh cargo test --test chart_cumulative_facts`.
- **Change:** `chart/facts.rs`, `chart/reduce.rs` (prefix helper that calls `sum_cells`), `chart_cli/report.rs`.
- **Gates:** new test green; `cargo test` green; `just format`; `just check-ci`.
- **Fences:** no `chart_view` change except the compile fix that the new fields require.
- **Commit:** `feat(charts): cumulative interval-total facts`
- **Report:** red and green; the reduce function signature actually used.

### Dashboard and CPU lane

Starts after F3. Runs in parallel with the chart lane, on its own worktree. Owns: `src/main.rs`, `src/dashboard.rs`, `src/cpu_heatmap.rs` (new), `tests/fixtures/compact-dashboard/cpu-*.toml` and unit tests inside those files. Writes nothing under `src/chart_view/`, `src/chart_host.rs`, `src/chart/`, `tests/chart_*`.

**D1: CPU cores** (independent)

- **Settled:** design section 4: modes; the card keeps id `cpu` and full width in the wide stack; heatmap one focusable widget, Left, Right, Home, End move the selected cell, Escape clears; selected or hovered cell replaces the busiest part of the one caption line in place (height never changes); each cell has the same text as a tooltip; unsampled is an outlined empty cell reading `—`; color is never the only channel; accessible description from `heatmap_description`; `grid` is today's rows at any count; `hidden` shows the Total plot only.
- **Tests first (red):** in `src/cpu_heatmap.rs` unit tests and `main.rs` tests, with `cargo test --bin sidescope`: `cpu_card` for 9 and 32 invented samples fills `Card.cores` with `None` for an unsampled core; key handling moves selection and `Escape` clears it, clamped at both ends; widget height identical with and without selection; the heatmap's drawn rows equal `heatmap_shape` at 616 and 354 px; `cards_layout` demo CPU height assertion pinned to `grid` config for the existing 8-core case and a 32-core heatmap height less than the grid's. Red command: the same, before the change.
- **Change:** `dashboard.rs::cpu_card` fills `cores`; `main.rs::cpu_view(graphs, cores, view: CoreView)` picks grid or heatmap or total-only through `core_view(config.cpu.cores, cores.len())`; `cpu_heatmap::heatmap_widget(cores: &[CoreReading], width: u32) -> gtk::Widget`. Scenarios: `compact-cpu-32`, `compact-cpu-9` (invented samples, one unsampled core) in the `SIDESCOPE_VISUAL_SCENARIO` branch.
- **Gates:** `cargo test --bin sidescope`; `just format`; `just check-ci`.
- **Commit:** `feat(dashboard): heatmap, grid and hidden CPU core views`
- **Report:** red and green, `FIT_PLAN`/`CORE_ROW_GEOMETRY` lines for the 32-core scenario at 640 and 378 px.

**D2: ordered sections** (after D1; same files)

- **Settled:** design section 5. Order and hiding are display only; collectors and chart sources run as today. The chart section is one named widget, repositioned not recreated; cards before and after pack as separate density-plan groups, each with its own visible order and CPU index (none when CPU is hidden or in the other group). Rebuild identity for the render cache includes layout and cpu mode.
- **Tests first (red):** `main.rs` tests plus the visual harness hook (Integration runs it): `render_dashboard` with `layout = ["charts", "anthropic", "cpu"]` yields stack children `[chart-section, body]`; charts mid yields `[body, chart-section, body]`; a hidden section's card is absent but its sampler still ran (assert on `DashboardData`, not the widget tree); legacy config child order unchanged; focus on the first plot and an open Details popover survive a data, theme and density update after repositioning (extend `test_chart_details_across_updates`, `main.rs:1636`). Red before the change.
- **Change:** `render_dashboard` uses `layout::arrange` and the config's `Option<Vec<Section>>` kept in a `Config`-derived startup value; `sync_chart_section` passes `SectionAnchor::After(last widget of the before-body)` or `First` instead of `Last`; the empty-after case still removes nothing. Footer: `local_check_time` uses `clock_text(config.clock, ..)`. Weather: label sites `main.rs:3676`, `3691`, and the weather tooltip use `iso_local_clock_text`. The clock value is read once at start and held, as `config` is.
- **Gates:** `cargo test --bin sidescope`; `just format`; `just check-ci`.
- **Commit:** `feat(dashboard): ordered sections, chart band placement, 12-hour footer and weather`
- **Report:** the red and green; the stack child orders asserted.

### Chart presentation lane

Starts after F3, parallel with the dashboard lane. Owns: `src/chart_view/{model,widget,draw,rank,palette,a11y}.rs`, `src/chart_host.rs` (rebuild identity, demo scenarios), `tests/chart_compact.rs`, `tests/chart_cumulative_view.rs` (new), and the rewrites in existing `tests/chart_*` and `tests/charts_cli_*` that its behavior changes (ranked marks). Writes nothing in `src/main.rs`, `src/dashboard.rs`, `src/cpu_*`, `src/layout.rs`.

**C1: compact card face, one control, marks** (independent)

- **Settled:** design section 6: face = row one (title, value about twice the full size, one icon `MenuButton`), plot of `plot_height`, optional one-line legend when more than one series; no caption, quality line, note or footnote on the face; selection readout drawn inside the plot's top margin; marks from `SummaryFacts` and source standing per the table in 6.2 (exact none; open interval small `so far`; at least `≥ $1,250`; incomplete `$1,250 *`; no value `—`; observed zero `$0`; signed `−$12.50`; sampled gauge newest reading, never `so far`; newest null with an older observation shows the selected last observed value and muted `last known` (plus `*` if that observation is Partial), dash only when no observation exists; estimate no mark; stale badge kept; failed, unavailable, empty `—` with banner and message visible); Info and `accessible_name` carry the full wording of each state; `incomplete` badge dropped from the compact face only; one popover (`chart-card-popover`) with Details and Info pages, accessible label `Details and information for <title>`; Return or space on the plot opens Details; full style unchanged. Ranked rows: `$500  36%`, mark only on rows that are not complete, explained once in Info (also settled for the full style).
- **Tests first (red):** `tests/chart_compact.rs` through `build_model_with` / `present_card_with` and `chart_host::demo_entries`: one case per row of 6.2 asserting face text, `info_lines`, `accessible_name`; the compact headline equals the CLI report's `display.headline` for the same facts; complete ranked rows have no `*`; an incomplete row has the headline's glyph; full style unchanged (snapshot of an existing model's strings); widget test (GTK, in `chart_host` unit tests like the existing ones): compact card has exactly one `MenuButton`, focusable, tooltip and accessible label set; no widget named `chart-subtitle` visible; plot height equals `plot_height`; `update_card_widget` keeps focus and the selected index. `./scripts/native-env.sh cargo test --test chart_compact` and `cargo test --lib chart_host` (red first).
- **Change:** `model.rs` mark selection and compact-only text; `widget.rs` compact builder; `rank.rs`/`model.rs` ranked rows; `palette.rs` compact CSS classes (distinct `chart-compact-*` names so full-style CSS is untouched); `chart_host.rs`: `build_model_with(card, snapshot, now, options)` and rebuild identity `(id, kind, style, plot_height)` in `same_cards`. Demo scenarios `charts-compact`, `charts-compact-states` (one card per 6.2 state, invented data).
- **Gates:** the above tests; `cargo test`; `just format`; `just check-ci`.
- **Commit:** `feat(charts): compact card face with one mark and one control`
- **Report:** red and green; the model strings for every state in a table in the report.

**C2: plot style and legible labels** (after C1)

- **Settled:** design 6.4: `draw_plot` takes a pure plot style derived from the card style: full is 10 pt with today's margins (`LEFT 34, RIGHT 6, TOP 6, BOTTOM 18`); compact is 12 pt, ranked row 26 px (cap 32 px), bottom margin 22 px. Left margin is the measured widest tick label, clamped to 56 px. Time-axis ticks thin until neighbors are at least 6 px apart, first and last labels clamped inside the plot, both styles. Ranked rows ellipsize the label first; value and share are whole.
- **Tests first (red):** `tests/chart_compact.rs` additions through `draw_plot` on a Cairo `ImageSurface` at 616 and 354 px for both clock styles and both card styles: tick label rectangles (exposed through a pure `axis_label_layout(model, style, width) -> Vec<LabelBox>` in `draw.rs`, public for tests) never overlap, stay inside the plot, and neighbors are 6 px apart; ranked rows keep value and share whole with a 60-character label; `PlotStyle::Full` pixel output equals the previous output on the existing `charts-full` fixture (a regression guard).
- **Change:** `draw.rs` `PlotStyle`, margins by measurement, tick thinning; `setup_text` takes size.
- **Gates:** `cargo test --test chart_compact --test chart_view`; `just format`; `just check-ci`.
- **Commit:** `feat(charts): compact plot style, measured margins and tick thinning`

**C3: cumulative line and Details column** (after C2; independent of C1/C2 in logic but shares `draw.rs` and `model.rs`)

- **Settled:** design section 8 presentation half: each point at the end of its interval; the line starts at zero at the first interval's start only when the first cell has a value; the open interval's point is at collected-through, else now, clamped to the interval, never future; a Partial cell gets a marker and the line is dashed from there; a Missing cell has no point, a gap marker, no connection across it, and resumes dashed; a time hole only breaks the line (ends at the earlier interval's end, resumes at the later start at the same value and style, no marker, no zero cell, no Details row); leading Missing cells draw nothing; every cell without a value shows the existing message; overflow stops the line and shows the visible message `The running total exceeds the supported range`; Details keeps the original per-interval rows and temporal marks and adds a running-total column; readout `Through 3:00 PM · $412 · this interval $18` in the chosen clock style.
- **Tests first (red):** `tests/chart_cumulative_view.rs`: model `PlotModel::Lines` series with `dashed` spans and gap marks derived from the facts' cumulative cells (the last point's value equals the summary as an exact string round-trip); readout text both clock styles; Details rows keep every original column plus the running total, with no row for a hole; a time hole breaks the line without dashing or a marker; overflow message; `accumulate = false` unchanged; CLI `display` unchanged except the card keys. Red command: `./scripts/native-env.sh cargo test --test chart_cumulative_view`.
- **Change:** `model.rs::build_lines` reads `GroupRow.cumulative` (conversion to `f64` for geometry only); `draw.rs` dashed segments and gap marker; Details table column. Demo scenario `charts-cumulative`.
- **Gates:** as C2.
- **Commit:** `feat(charts): opt-in cumulative interval-total lines`

### Integration and verification

Serial, one worker, after both lanes are merged (merge order: dashboard, then chart; no file overlaps by fence, so conflicts are not expected; stop and report if `git merge` conflicts). Owns every shared file left: `scripts/visual-compact.sh` (new), `scripts/visual-test.sh` (one `source` and call line), `tests/fixtures/compact-dashboard/` (invented config and report fixtures), `config.example.toml`, `README.md`, `docs/guide.md`, `docs/reference/command-charts/*` (check behavioral claims of every page that mentions chart placement, `USD`, clock or headline wording), `docs/qa/compact-dashboard.md` (new), `roadmap.md`, `docs/tasks/compact-dashboard.md`.

- **Visual fixtures and capture paths** (private headless Sway, never the host, invented data only; no live shoot script; captures are ignored by `.gitignore`):
  - Real-size 640×1410 and narrow 378 px, written to `screenshots/compact-dashboard-<name>-640x1410.png` and `screenshots/compact-dashboard-<name>-378.png`.
  - Names: `cpu32` (32-core heatmap, one row at 640 and two at 378), `cpu9`, `cpu-grid` (explicit grid), `cpu-hidden`, `layout-charts-first`, `layout-charts-mid`, `compact-states`, `compact-cumulative`, `clock-24h`, `clock-12h`, `dst`.
  - Scenario selection through `SIDESCOPE_VISUAL_SCENARIO` values the lanes added (`compact-cpu-32`, `compact-cpu-9`, `charts-compact`, `charts-compact-states`, `charts-cumulative`, `charts-dst`) and fixture configs under `tests/fixtures/compact-dashboard/`.
  - Machine assertions in the script: `SIDESCOPE_VISUAL_GEOMETRY` lines show the 32-core CPU card height under the grid's, a chart card's plot is at least 50 percent of its height, with `charts` first the first chart card's rect starts inside the 1410 px viewport, no GTK warnings in the log, and the existing density budgets still pass.
  - After the run, **open every PNG** and judge it; a successful capture is not evidence of quality.
- **Full gate, once, before landing:** `just done > .yolo/durable/compact-dashboard-build/gate-final.log 2>&1; echo "exit=$?" >> .yolo/durable/compact-dashboard-build/gate-final.log`, then `just test-visual` the same way to `gate-visual.log`. Never pipe to `tail` or `head`; read the log from its path. An earlier `just done` exited 101 and its diagnostic was lost; that is unexplained and stays recorded in the QA file. A recurrence is diagnosed from the saved log and repaired, not rerun until green.
- **Acceptance checks** (design section 10, each with the test or capture that proves it): items 1 to 7 in order, plus both bug regressions named by file (`tests/chart_open_interval.rs`, the `a581e1e` tests in `src/lib.rs`).
- **Docs:** README and `docs/guide.md` describe `clock`, `cpu`, `layout`, `style`, `plot_height`, `accumulate`, state that hiding does not stop collection and that configuration needs a restart; `config.example.toml` gains commented, invented examples; `--help` already updated in F1. `docs/design/sidebar.md` is checked for 24-hour or chart-placement claims. `docs/qa/compact-dashboard.md` records observations, the unexplained exit 101, the unconfirmed stale mark, and item 6 as the explicit follow-up.
- **Commit:** `test(dashboard): compact dashboard visual suite and documentation`
- **Report:** gate log paths with exit codes, capture paths with a one-line judgement each.
- **Graduation:** after review, the reference doc replaces this plan (delete it with the system doc commit; traps that proved real move to the reference). Out of scope here.

## Ships with

- Tests by level: unit (`clock`, `layout`, `cpu_cores`, money, cumulative facts), consumer-interface (`parse_config`, `build_model_with`, report `display`, `draw_plot` on a surface), widget (`chart_host`, `cpu_heatmap`), integration (`tests/chart_compact.rs` compact headline equals the CLI report; `test_chart_details_across_updates` across a repositioned section), visual (`scripts/visual-compact.sh`).
- Tests that break and are rewritten, not repaired: every `USD`-suffix expectation, every 24-hour axis, range and instant expectation, `*`-on-every-ranked-row expectations, `cards_layout` CPU height asserts on a machine with more than 8 cores, the `--help` text assertion in `tests/cli.rs`.
- Docs that now describe old behavior: README and `docs/guide.md` chart placement and clock, `src/cli.rs` help, `docs/reference/command-charts/key-matrix.md` (generated) and any page showing `USD` or `09:00` forms, the "Chart cards appear below" sentence.
- Config and surfaces: new keys and defaults in `config.example.toml`; key matrix regenerated by `just charts-matrix`; report intent block fields.

## Don't

- Do not add a `compare` key, a global style, a config reload, a watcher, or an environment variable for presentation.
- Do not change the producer, wire contract, sources, mappings, command execution or any machine timestamp.
- Do not parse a rendered string to choose a mark or a core value.
- Do not make the heatmap sort cores by load; core order is fixed.
- Do not touch `/ctx/agent-activity`, the private scratch screenshots or config, or run `scratch/**/shoot.sh`; do not commit coordinates, accounts or host paths.
- Do not push, switch branches on main, or edit host config.

## Blockers

None. The A3 correction (no known-provider set for `enabled`) changes mechanics only: `layout` validates provider ids against `PROVIDER_LABELS`, which keeps the design's "unknown id is an error" rule. If the owner instead wants any provider id accepted in `layout`, that is a one-line change in `parse_layout`, not a plan change.
