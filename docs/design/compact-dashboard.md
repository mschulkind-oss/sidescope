---
title: "Compact dashboard design"
date: 2026-11-21
status: accepted
stage: DECIDED
tags: [design, dashboard, charts, cpu, clock]
summary: "Decided behavior for compact CPU cores, ordered and hidden dashboard sections, compact chart cards, grouped money and counts, cumulative interval-total lines and the 12-hour clock default; previous-day comparison is an explicit follow-up."
---

# Compact dashboard design

This document decides behavior for the [compact dashboard request](../requests/compact-dashboard.md), grounded in the [research](../research/compact-dashboard.md) and extending the [sidebar design](sidebar.md). The companion [plan seed](compact-dashboard-plan.md) lists the settled material for planning; where the two differ, this document wins.

## 1. Status and scope

| Item | Status at `d9a9d59` |
| :--- | :--- |
| Model-specific quota labels (bug) | Fixed in `a581e1e`; its regressions are acceptance coverage |
| Open interval reported as missing (bug) | Fixed in `d9a9d59`; its regressions are acceptance coverage |
| Requests 1 to 5 and the 12-hour clock ruling | Decided here, not built |
| Request 6, previous-day comparison | Optional follow-up (section 9), not built, not promised |
| Stale mark beside a recent fetch time | Unconfirmed; no change. If reproduced it gets its own failing regression first |

Status evidence, 2026-11-21: behavior is decided and accepted. Both bugs are fixed and protected by regressions at `a581e1e` and `d9a9d59`. Requests 1 to 5 and the 12-hour clock are not built. An earlier `just done` run exited 101 and its diagnostic was lost; a later green run does not explain it.

Presentation and layout only. The producer, the chart wire contract, sources, mappings, command execution and every machine-readable timestamp are unchanged. Configuration is read once at start, so every new key takes effect on restart; no reload is added.

Terms: a *section* is one entry of the dashboard order (a card, the provider group, or the chart group). The *face* is what a card shows without opening a popover. A *mark* is one glyph that stands for a quality wording. *Exact* means carried as `ChartDecimal`, never through `f64`.

## 2. Configuration

All keys are optional. A configuration that is valid today stays valid and renders as today, except the two decided default changes: 12-hour clocks (owner ruling) and the heatmap for more than eight cores (permitted by the request).

| Key | Values | Default | Rejected with a key-path error when |
| :--- | :--- | :--- | :--- |
| `clock` | `"12h"`, `"24h"` | `"12h"` | any other value |
| `cpu.cores` | `"auto"`, `"grid"`, `"heatmap"`, `"hidden"` | `"auto"` | any other value; unknown key in `[cpu]` |
| `layout` | array of section ids | absent (legacy order) | empty array; unknown id (`layout[2]`, message lists valid ids); duplicate id |
| `chart_cards[].style` | `"full"`, `"compact"` | `"full"` | any other value |
| `chart_cards[].plot_height` | integer pixels, 48 to 400 | 120 | out of range; card kind is `ranked-bars` (its height is rows) |
| `chart_cards[].accumulate` | boolean | `false` | `true` on a kind other than `time-series`; on a gauge metric; with a `summary` other than `sum` |

Errors use the existing `ConfigIssue` key paths and the existing exit status 2. Compact is per card only: a global style would be a second source of truth for three lines of configuration. The key matrix, the example and the `--help` sentence about chart placement are updated with the keys.

## 3. Clock presentation

Every displayed clock time is 12-hour with AM/PM by default; `clock = "24h"` restores today's forms everywhere the default applies.

### 3.1 Mechanism

A pure value `ClockStyle { TwelveHour, TwentyFourHour }` with `Default = TwelveHour` is the only input. It travels inside a presentation-options value passed to `present_card` and to one shared clock formatter. Existing public builders and formatters (`local_text`, `exact_local_text`, `axis_time`, `range_text`, `present_card`, the test `build_model`) keep their signatures and delegate to option-taking variants with the default, so they now render 12-hour. There is no global, static or environment state, so tests cannot race. The application and the chart CLI read `clock` from the same configuration and pass it down; theme, density and data updates reuse the value held since start and do not touch selection or control state.

### 3.2 Forms

| Surface | 12-hour | 24-hour (unchanged) |
| :--- | :--- | :--- |
| Instant (`local_text`) | `2026-03-08 1:30:05 PM -04:00` | `2026-03-08 13:30:05 -04:00` |
| Exact instant | `2026-03-08 1:30:05.123456789 PM -04:00` | `2026-03-08 13:30:05.123456789 -04:00` |
| Axis, range of two days or less | `9 AM`, `9:30 AM`, `12 AM`, `12 PM` | `09:00`, `09:30` |
| Range (`range_text`) | `9:00 AM–5:30 PM` | `09:00–17:30` |
| Footer and weather clocks | `3:04:05 PM`, `6:12 AM` | `15:04:05`, `06:12` |

- The hour is unpadded; midnight is `12 AM` and noon is `12 PM`; both ends of a range carry their own meridiem.
- Fractional seconds attach to the seconds, before the meridiem. The exact form is composed from typed components, not by splitting a rendered string.
- The numeric offset and the date stay wherever they appear today, so the two passes through a repeated daylight-saving hour still differ (`1:30 AM -04:00`, `1:30 AM -05:00`). Dates and longer-range axis labels are unchanged.
- `AM` and `PM` are fixed literals from the shared formatter, never a locale's `%p`, which can be empty. The footer stops formatting through `glib::DateTime::format`.
- Applies to: chart axes, selection readouts, range and reading instants, Info and Details lines, the chart CLI `display` block and text output, the dashboard footer, and every native weather clock.
- Not rewritten: producer notices and labels, command lines and argv (including resolved `{from}` and `{to}`), and every RFC 3339 or ISO field in reports, requests and capture data.

## 4. CPU cores

`cpu.cores` chooses how logical cores are shown below the Total plot. The card keeps the id `cpu` and its full-width span in the wide stack in every mode.

| Mode | Behavior |
| :--- | :--- |
| `grid` | Today's per-core rows, unchanged, at any core count |
| `heatmap` | One cell per core, in core order |
| `hidden` | Total plot only |
| `auto` | `grid` for eight cores or fewer, `heatmap` above eight |

Heatmap:

- Cells are at least 16 px wide with a 2 px gap. Rows are balanced: the row count is the fewest that fits the width, and cells divide evenly across rows. Thirty-two cores take one row at 640 px and two rows of sixteen at 378 px.
- The card carries a typed latest reading per core (`Option` of the percent); the heatmap never parses labels. A cell's color is a sequential ramp from the theme palette. An unsampled core is an outlined empty cell, visibly different from 0%, and reads `—`.
- One caption line: `Logical cores · 0–100% · busiest Core 7 92%`. Color is never the only channel.
- The heatmap is one focusable widget. Left, Right, Home and End move a selected cell; Escape clears it. The selected or hovered cell replaces the caption's busiest part with `Core 7 · 12%`, in place, so the height never changes. Each cell has the same text as a tooltip.
- The accessible description states the core count, the busiest core, the unsampled count, and every core's reading.

Busiest-N rows were rejected: rows would reorder on every sample and most cores would be unreadable. The three-versus-four core-column trial in the density plan applies to `grid` only; other modes give the plan one measured height. Scenarios that pin grid geometry set `grid` explicitly.

## 5. Ordered sections

`layout` is an ordered list of typed section ids:

| Id | Section |
| :--- | :--- |
| `providers` | Every enabled provider card not named individually, in today's order |
| a provider id from the static label table, such as `anthropic` | That provider's card |
| `cpu`, `ram`, `network`, `disk`, `sensors`, `weather`, `air` | That built-in card |
| `charts` | All chart cards, contiguous, in `chart_cards` order |

- Absent `layout`: today's order exactly (providers, CPU, memory, network, disk, sensors, weather, air, charts).
- Present `layout`: listed sections appear in list order; every unlisted section is hidden.
- A listed section with nothing to show (a provider that is not enabled, no sensors, no chart cards) is valid and renders nothing.
- Empty, unknown and duplicate entries are configuration errors (section 2). The valid ids are a closed static set: `providers`, `charts`, the built-in card ids, and the provider ids in the static display-label table (`PROVIDER_LABELS`), which includes `anthropic`. Nothing is discovered or queried to validate `layout`.
- `enabled` is unchanged: it accepts any nonempty provider id, and the installed `ai-usagebar` decides the inventory. An enabled provider that is not in the static table cannot be named in `layout`; it displays through `providers`. A `layout` that names providers individually and omits `providers` therefore hides every other enabled provider, by the unlisted-means-hidden rule. The unknown-id error lists the valid ids and says that other providers appear through `providers`.
- Order and hiding are display only. Collectors, provider fetches and chart sources run exactly as they do today, including for hidden sections, and `sidescope charts` is unaffected. The key documentation says that hiding does not stop collection.

Placement and reconciliation:

- `render_dashboard` builds cards in layout order. The chart section stays one named widget; it is positioned after the nearest preceding visible card, or first, instead of always last. Repositioning moves the existing widget and never recreates it.
- The in-place paths are unchanged: built-in cards update in place when ids, theme, density and size match; chart cards update in place unless the chart id list changes. Keyboard focus, plot selection and an open Details or Info popover survive data, theme and density updates.
- The chart section is a full-width band. Cards before it and cards after it are packed as separate groups, each through the existing density plan with its own visible order and its own CPU index (none when CPU is hidden or in the other group). Existing density budget assertions stay.
- Rebuild identity for a chart card is its id, kind, style and plot height. These cannot change without a restart today; the rule keeps a later reload honest.

## 6. Compact chart card

`style = "compact"` changes the face only. Facts, Details, Info and the accessible name are the same as the full style, which is unchanged.

### 6.1 Face

1. **Row one:** title on the left (ellipsized), the headline value on the right at about twice the full-style size, then the one control.
2. **Plot:** `plot_height` pixels, focusable, same keys as today.
3. **Legend:** one wrapped line, only when there is more than one series.

There is no caption, no quality label line, no note line and no footnote on the face. Metric label, unit, range, time zone, the footnote text and a one-line key to the marks are in Info. The selection readout is drawn inside the plot's top margin, so selecting never changes card height.

### 6.2 One mark, from typed facts

The mark is chosen from `SummaryFacts` (`bound`, `quality`, `includes_open_interval`, `newest_is_null`) and the source standing, never by parsing text.

| State | Face value | Accessible and Info wording |
| :--- | :--- | :--- |
| Complete, exact | `$1,250` | Total |
| Exact, open interval included | `$1,250` and a small muted `so far` | includes the current interval, so far |
| At least (nonnegative unknown) | `≥ $1,250` | at least; known amount, incomplete |
| Incomplete (unknown of either sign) | `$1,250 *` | known amount, incomplete |
| No value (a sum with no known amount, or a gauge with no observation at all) | `—` | no value; never `0` |
| Observed zero | `$0` | Total |
| Signed negative | `−$12.50` | unchanged |
| Gauge, sampled, newest reading present | that reading, such as `42%`; never `so far` | unchanged |
| Gauge, newest reading null, an older observation exists | the selected last observed value and a small muted `last known`, such as `42%` `last known` | last observed value, its observation instant in the configured clock style, and that the newest reading is null; never worded as current |
| Estimate | no mark | fixed source-reported estimate line, as today |
| Stale | value plus the existing stale badge beside the title | unchanged |
| Failed, unavailable, empty | `—`; the existing banner or message stays visible above the plot | unchanged |

The face value has two slots, each used at most once: a quality glyph (`≥` or a trailing `*`) and a muted temporal word (`so far` or `last known`). The two words never coincide, because a sampled gauge is never `so far`. When a last-known gauge observation is itself Partial, the face reads `42% *` `last known`: one glyph, one word, no extra line. The observation and `newest_is_null` facts are the reducer's existing ones, unchanged, and are the same in the full style, Details, Info and the accessible name. A stale source is independent and keeps its badge.

The `incomplete` badge is dropped from the compact face because the mark carries it; standing badges such as stale remain. Banners and messages are never hidden, so an ordinary error is explained on the face in both styles.

### 6.3 One control

A single icon `MenuButton` at the end of row one replaces the two buttons. It is in the tab order, has a visible focus ring, a tooltip and the accessible label `Details and information for <title>`. It opens one popover (class `chart-card-popover`) with a Details page and an Info page. Return or space on the plot opens the same popover at Details. The value label's accessible text is the full headline (label, value, note), and the card's accessible name is unchanged.

### 6.4 Legible labels and fit

`draw_plot` takes a pure plot style derived from the card style. Full keeps 10 pt and today's margins. Compact uses 12 pt, a ranked row of 26 px (cap 32 px) and a bottom margin of 22 px.

- The left margin is the measured width of the widest tick label, clamped to 56 px.
- Time-axis labels are measured; ticks thin out until neighbors are at least 6 px apart, and the first and last labels are clamped inside the plot. This rule applies to both styles, because 12-hour labels are wider.
- Ranked rows: the label ellipsizes first; the value and share are always whole. The full label is in Details and the accessible text.
- All of this holds at 640 px and 378 px for both clock styles.

## 7. Money and counts

- Thousands separators are commas inserted into the exact fixed-point string; the decimal point is a period. No locale lookup, so output is deterministic. Grouping applies to every amount shown as text: headlines, ranked values, readouts, table rows, Details and tooltips, in both styles and in the CLI `display` block.
- Unit symbols come from a closed table keyed by the unit string. `USD` renders as a `$` prefix (`$1,250`, `−$12.50`, `<$0.0001`). Every other unit keeps the joined suffix (`1,250 EUR`, `20,000 responses`). New symbols are table rows, never guesses.
- Rounding stays where it is, on the decimal. The magnitude threshold that picks decimal places is the only `f64` use. A nonzero value never prints as zero; the existing below-threshold form remains.
- Axis ticks keep `k`, `M`, `G` and gain the symbol (`$1.2k`).
- Ranked rows read `$500  36%`. A complete row has no mark. A row that is truly not complete uses the headline's glyphs (`≥` or a trailing `*`), which the Info key explains once. Share computation is unchanged.

## 8. Cumulative lines

`accumulate = true` draws, for each series of a time-series card over an interval-total metric, the running sum over the range. The summary is `sum`.

- **Where:** `reduce_card` adds, beside each row's untouched `cells`, a list of cumulative cells: known subtotal (exact), quality and bound through that interval, produced by the same summing rules as `sum_cells` applied to prefixes. The renderer converts to `f64` for geometry only.
- **Invariant:** for one series, the last cumulative cell's subtotal, quality and bound equal the summary's known subtotal, quality and bound, as exact decimals. This holds with time holes in the range, because a hole changes none of them. With `group_by`, the per-series endpoints sum to the headline.
- **Placement:** each point sits at the end of its interval. The line starts at zero at the first interval's start only when the first cell has a value. The open interval's point sits at collected-through when present, otherwise now, clamped to the interval; it is never drawn in the future.
- **Declared unknowns:** only a cell the dataset declares Partial or Missing changes prefix quality and bound, by the same rules as the headline sum.
  - A Partial cell adds its known value. Its point is drawn at the interval's end with a marker, and the line from that point on is a dashed known-subtotal line.
  - A Missing cell adds nothing and has no point. A gap marker sits at its interval, the line is not connected across it, and it resumes dashed at the next cell that has a value.
  - Leading Missing cells draw nothing; the line starts, dashed, at the first cell that has a value. No false zero appears.
  - Every cell without a value: no line, existing message.
- **Time holes:** a span between non-touching intervals has no declared cell. It is not data and not an unknown: it adds nothing and leaves prefix value, quality and bound unchanged, so declared Complete cells around a hole still give a Complete, Exact running total. The line is not connected across the hole. It ends at the earlier interval's end and resumes at the later interval's start at the same running value, in the same style it had before the hole. No gap marker, no zero cell and no Details row is invented for a hole; the producer is not required to return empty intervals.
- **Declared zero:** a Complete cell whose value is zero is an observed zero and draws a flat segment in the current style.
- **Overflow:** when `checked_add` refuses, cumulative cells from that interval on have no value, the line stops there, and the card shows a visible message that the running total exceeds the supported range.
- **Evidence:** Details keeps the original per-interval rows and temporal marks and adds a running-total column. A readout reads `Through 3:00 PM · $412 · this interval $18`.
- **CLI proof:** the report's intent block lists `accumulate`, `style` and `plot_height`; rows carry the cumulative cells; a test asserts the final cumulative value equals the summary and the `display` headline.

## 9. Previous-day comparison (follow-up, not shipped)

No `compare` key is added; a configuration that uses one is rejected as an unknown key. A two-day line remains available today through `calendar_days = 2`. Comparison is deferred because every primary item delivers without it. A later design is bound by these rules:

- It slices the one dataset a `calendar_days` source of two or more days already returns. No second query, no producer change.
- Days are local days in the dataset zone; points align by local wall-clock time. A 23-hour day leaves its skipped hour empty; a repeated hour is kept apart by offset.
- "Yesterday at this time" sums yesterday's buckets that end at or before the same wall-clock time. A bucket straddling the cutoff is excluded and the figure is marked at-least. Nothing is interpolated across unequal or unaligned buckets.
- A missing earlier day shows no overlay and one Info line. All arithmetic is exact and lives in facts.

## 10. Acceptance

1. Thirty-two cores cost one heatmap row at 640 px and two at 378 px; eight cores keep the grid; `grid` and `hidden` work at any count; unsampled differs from 0%.
2. With `charts` first in `layout`, a chart card is on screen without scrolling; hidden sections do not render and still collect; legacy configurations render in the legacy order.
3. A compact card's plot is most of its height; quality appears once; the control and plot are keyboard reachable; Info and the accessible name hold the full wording for every state in section 6.2.
4. No `1250 USD` form remains; grouping is exact; ranked rows carry no mark when complete.
5. A cumulative line ends at the headline, exactly, and shows gaps and uncertainty.
6. By default no displayed time is 24-hour; `clock = "24h"` restores it everywhere; machine timestamps and argv are byte-identical in both.
7. Both repaired bugs keep passing their regressions.

## 11. Assumptions the plan must confirm

These were not read from source for this document. Each changes mechanics only, not the decided behavior.

| Id | Assumption |
| :--- | :--- |
| A1 | The chart section can be packed as a full-width band between two density-plan groups; how the screen-fit budget counts it today is unverified |
| A2 | The demo dashboard's core count is unverified; scenarios pinning grid geometry may need explicit `grid` |
| A3 | Resolved, and the original assumption was false: `enabled` accepts any nonempty provider id and has no known-id check. `layout` validates provider ids against the static display-label table instead (section 5) |
| A4 | The report accepts additive intent and row fields without a version bump |
| A5 | Weather and other clock surfaces beyond the footer are found by search during planning |
| A6 | Badges other than `incomplete` are standing badges; Details precision stays as it is |
