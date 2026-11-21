---
title: "Compact dashboard reference"
status: accepted
stage: CURRENT
verified: 2026-11-21
verified_commit: 9de4506
covers:
  - src/clock.rs
  - src/layout.rs
  - src/dashboard.rs
  - src/chart_view/
  - src/chart/reduce.rs
  - src/chart/facts.rs
  - src/chart_host.rs
tags: [reference, dashboard, charts, cpu, clock]
summary: "How the clock style, CPU core views, ordered sections, compact chart cards, grouped money and cumulative lines behave, what is verified and what is not."
---

# Compact dashboard reference

**Status:** Baseline `9de4506` plus the closure commit that graduated this page; the QA record names the exact tested head. Behavior was observed on invented data in a private headless Sway. UNMEASURED: a real desktop, real accounts, a screen reader and speech output, the in-GTK Info/Details text, keyboard traversal and focus across theme updates, and a previous-day comparison (not built).

The compact dashboard is presentation and layout only. The producer, the chart wire contract, sources, mappings, command execution and every machine-readable timestamp are unchanged. Configuration is read once at start, so each key takes effect on restart.

| Component | Lives in |
| :--- | :--- |
| Clock style and the shared 12-hour/24-hour formatter | `ClockStyle` in `src/clock.rs`, carried by `PresentOptions` |
| Section order and validation | `src/layout.rs`, `AppConfig::layout` |
| CPU core views | `CpuCores`, the typed per-core readings on `Card`, `src/dashboard.rs` |
| Compact card face, marks, one control | `src/chart_view/` (`present_card_with`, `draw_plot`) |
| Cumulative cells and their overflow index | `src/chart/reduce.rs`, `src/chart/facts.rs` |
| Visual scenarios and geometry checks | `src/chart_host.rs` (`charts-compact-dashboard`), `scripts/visual-charts.sh` |

Reads with: [command charts](command-charts/README.md), [key matrix](command-charts/key-matrix.md), the [guide](../guide.md) and the [sidebar design](../design/sidebar.md).

## Configuration

Every key is optional. A configuration valid before these keys existed stays valid and renders as before, except for two default changes: 12-hour clocks and the heatmap above eight cores. Errors use the existing key-path `ConfigIssue` and exit status 2. Compact is per card only.

| Key | Values | Rejected when |
| :--- | :--- | :--- |
| `clock` | `"12h"` (default), `"24h"` | any other value |
| `cpu.cores` | `"auto"` (default), `"grid"`, `"heatmap"`, `"hidden"` | other value; unknown key in `[cpu]` |
| `layout` | array of section ids; absent keeps the legacy order | empty; unknown id (message lists valid ids); duplicate |
| `chart_cards[].style` | `"full"` (default), `"compact"` | other value |
| `chart_cards[].plot_height` | 48 to 400 pixels, default 120 | out of range; kind `ranked-bars` |
| `chart_cards[].accumulate` | boolean | `true` on a kind other than `time-series`, on a gauge metric, or with a `summary` other than `sum` |

A synthetic configuration that uses them is [`examples/charts/compact-dashboard.toml`](../../examples/charts/compact-dashboard.toml).

## Clock presentation

Every displayed clock time is 12-hour with AM/PM unless `clock = "24h"`. `ClockStyle` is a pure value passed explicitly; the older public formatters delegate to option-taking variants with the default. There is no global or environment state.

- The hour is unpadded; midnight is `12 AM`, noon `12 PM`; both ends of a range carry their own meridiem. Fractional seconds attach to the seconds, before the meridiem; the exact form is composed from typed components. `AM` and `PM` are fixed literals, never a locale's `%p`.
- The numeric offset and date stay where they were, so the two passes through a repeated daylight-saving hour still differ.
- Applies to chart axes, readouts, Info and Details lines, the chart CLI `display` block and text output, the footer and every native weather clock.
- Not rewritten: producer notices and labels, command lines and argv (including resolved `{from}` and `{to}`), and every RFC 3339 or ISO field in reports, requests and capture data. Tests assert these are byte-identical under both styles.

## CPU cores

`cpu.cores` chooses how logical cores appear below the Total plot; the card keeps the id `cpu` and its full-width span.

| Mode | Behavior |
| :--- | :--- |
| `grid` | Per-core rows at any core count |
| `heatmap` | One cell per core, in core order |
| `hidden` | Total plot only |
| `auto` | `grid` for eight cores or fewer, `heatmap` above |

The heatmap's cells are at least 16 px wide with a 2 px gap. The row count is the fewest that fits the width and cells divide evenly: thirty-two cores take one row at 640 px and two rows of sixteen at 378 px. Each core's latest reading is typed (`Option` of a percent), so an unsampled core is an outlined empty cell that reads `—`, distinct from 0%. One caption names the busiest core, color is never the only channel, and the widget is one focusable control: Left, Right, Home and End move a selected cell and Escape clears it. The selection replaces only the busiest part of the caption, so height never changes. The accessible description lists the core count, busiest core, unsampled count and every reading. Busiest-N rows were rejected because rows would reorder on every sample.

## Ordered sections

`layout` lists typed section ids: `providers` (every enabled provider card not named), a provider id from the static display-label table (such as `anthropic`), `cpu`, `ram`, `network`, `disk`, `sensors`, `weather`, `air`, and `charts` (all chart cards, contiguous).

- Listed sections appear in list order; unlisted sections are hidden. A listed section with nothing to show renders nothing.
- The valid ids are a closed static set; nothing is discovered to validate them. An enabled provider outside the table cannot be named and shows only through `providers`, so a `layout` that names providers individually and omits `providers` hides the rest.
- Order and hiding are display only. Collectors, provider fetches and chart sources run as before, including for hidden sections.
- The chart section is one full-width band placed after the nearest preceding visible card. Cards before and after it are packed as separate groups through the density plan, each with its own CPU index. Repositioning moves the existing widget, so focus, plot selection and an open popover survive data, theme and density updates.
- The Screen-fit height budget is applied per part against the whole viewport, not per group.

## Compact chart card

`style = "compact"` changes the face only; facts, Details, Info and the accessible name match the full style. The face is one row (title, headline at about twice the full size, the control), the focusable plot of `plot_height` pixels, and a one-line legend when there is more than one series. The selection readout draws inside the plot's top margin so height never changes.

The face value has two slots, each used once: a quality glyph and a muted temporal word. The mark comes from typed `SummaryFacts` and source standing, never from text.

| State | Face value | Wording elsewhere |
| :--- | :--- | :--- |
| Complete, exact | `$1,250` | Total |
| Exact with the open interval | `$1,250` `so far` | includes the current interval |
| At least | `≥ $1,250` | known amount, incomplete |
| Incomplete | `$1,250 *` | known amount, incomplete |
| No value | `—`, never `0` | no value |
| Observed zero | `$0` | Total |
| Gauge, newest reading present | that reading; never `so far` | unchanged |
| Gauge, newest reading null | the last observed value and `last known` | last observation instant, and that the newest reading is null |
| Estimate | no mark | the source-reported estimate line |
| Stale | value plus the stale badge | unchanged |
| Failed, unavailable, empty | `—`; the banner stays above the plot | unchanged |

Banners and messages are never hidden. One icon `MenuButton` at the end of row one (accessible label `Details and information for <title>`, class `chart-card-popover`) opens a popover with Details and Info pages; Return or space on the plot opens it at Details. Plot style is derived from the card style: full keeps 10 pt, compact uses 12 pt with a 26 px ranked row (cap 32) and a 22 px bottom margin. The left margin is the measured widest tick label clamped to 56 px; time ticks thin until neighbors are 6 px apart and end labels are clamped inside the plot. A ranked row's label ellipsizes first; its value and share stay whole.

## Money and counts

Thousands separators are commas inserted into the exact fixed-point string; the decimal point is a period; no locale lookup. `USD` renders as a `$` prefix (`$1,250`, `-$12.50`, `<$0.0001`); every other unit keeps a joined suffix. Rounding stays on the decimal; the magnitude threshold that picks decimal places is the only `f64` use, and a nonzero value never prints as zero. Axis ticks keep `k`, `M`, `G` with the symbol. Ranked rows read `$500  36%`; a complete row carries no mark.

## Cumulative lines

`accumulate = true` draws each series' running sum over the range; the summary is `sum`. `reduce_card` adds cumulative cells beside each row's untouched cells, produced by the summing rules of `sum_cells` applied to prefixes; the renderer converts to `f64` for geometry only.

- **Invariant:** for one series the last cumulative cell's subtotal, quality and bound equal the summary's, as exact decimals, with or without time holes. With `group_by` each line ends at its own series subtotal and the per-series endpoints sum to the headline; without `group_by` the single line ends at the headline.
- Each point sits at the end of its interval; the line starts at zero only when the first cell has a value; the open interval's point is at collected-through, else now, never in the future.
- A Partial cell adds its known value, gets a marker, and the line continues dashed. A Missing cell adds nothing, leaves a gap marker, and the line resumes dashed at the next valued cell. Leading Missing cells draw nothing. A declared zero draws a flat segment.
- A span between non-touching intervals is not data and not an unknown: it changes no value, quality or bound; the line breaks and resumes at the same running value and style. No zero cell, gap marker or Details row is invented.
- When `checked_add` refuses, later cells have no value and the line stops; the card shows a visible reason rather than a wrong number. The refusal is observed through the headline path, which preempts the cumulative one; the separate cumulative-prefix message (`CUMULATIVE_OVERFLOW_MESSAGE`) has no independent coverage (backlog m4).
- Details keeps the per-interval rows and adds a running-total column; the CLI report's intent lists `accumulate`, `style` and `plot_height`.

## Negative space

> [!WARNING]
> There is no previous-day comparison: `compare` is rejected as an unknown key. A two-day line is available through `calendar_days = 2`. A later comparison must slice the one dataset a multi-day source already returns, align by local wall-clock time, mark a straddling bucket at-least, interpolate nothing and add no producer change. A bucket is never invented for a time hole.

The stale mark beside a recent Claude fetch time is unconfirmed and untouched; a reproduction gets a failing regression first.

## Verification state

Observed with invented data in a private headless Sway: 32 cores in one heatmap row at 640 px and two rows at 378 px; grid and hidden modes; charts-first, middle and legacy orders; compact, cumulative, DST and 24-hour scenarios; the compact dashboard at 640x1410 and 378x1410 with plots at least half of each card; Details open, in-place update and Escape close; `charts replay` with identical protocol timestamps and argv across clock styles. The [QA record](../qa/compact-dashboard.md) lists every red, its cause and what is not verified.

## Why it's this way

- **Compact is per card.** A global style would be a second source of truth for three lines of configuration.
- **Facts, not text, choose the mark.** Parsing a rendered label would break the moment wording changed.
- **Exact decimals end to end.** Grouping inserts into the fixed-point string and the cumulative endpoint equals the headline exactly; `f64` is geometry only.
- **Hidden still collects.** Hiding a section never stops collection, so a layout change cannot hide a failing source from `sidescope charts`.
- **Unlisted means hidden.** One rule, no second hide list.

## Current values

| Value | Setting | Defined in |
| :--- | :--- | :--- |
| Default clock | `12h` | `ClockStyle` |
| Default CPU mode, auto threshold | `auto`, more than 8 cores | `CpuCores` |
| Heatmap cell minimum, gap | 16 px, 2 px | `src/dashboard.rs` |
| `plot_height` range, default | 48 to 400, 120 | chart card configuration |
| Compact font, ranked row, bottom margin | 12 pt, 26 px (cap 32), 22 px | `draw_plot` style |
| Left margin cap, tick spacing | 56 px, 6 px | `draw_plot` |

## Backlog

- Previous-day comparison is unbuilt and optional.
- m4: a cumulative prefix overflow that the total does not share has no test (the `CUMULATIVE_OVERFLOW_MESSAGE` branch).
- m5: the per-part Screen-fit height budget (applied against the whole viewport, not per group) is documented but its per-group fit is not investigated.
- Unverified in GTK: popover Info/Details text, keyboard traversal, focus across theme updates, the accessibility tree and speech output.
