---
title: "Request: a denser dashboard column"
date: 2026-11-20
status: draft
tags: [request, dashboard, charts, cpu]
summary: "The owner's open-interval bug report and requests for compact per-core CPU, chart cards placed among the built-ins, compact chart cards, legible money and counts, and cumulative lines; an open interval is repaired first, then presentation and layout only."
---

# Request: a denser dashboard column

The owner reported, in their words, that 32 processors take far too much space, that chart cards carry too much text and too little data, and that the data is not clear enough. They asked for a large dollar figure for today with a spark line over the day so far.

This sanitized record keeps every request, its priority and its acceptance cue. It holds no measurements from the owner's machine, no private captures and no personal configuration. The [research](../research/compact-dashboard.md) records what the current code does about each item.

## Scope

Apart from the open-interval bug above, presentation and layout only. Nothing here changes the chart data contract, sources, mappings, the producer, or how commands are run. Every example applies to any `[[chart_cards]]` source, not to one producer.

## Bug-level: an open interval is reported as missing data

The owner asked why a card hedges with "incomplete" and "at least" when they wanted real numbers. On a card where nothing is unknown, the newest interval is still open, and a total over a range whose only non-complete interval is that open one was reported as a lower bound. This bug is repaired before the compact work and is independent of it.

Observed with invented figures: a producer reports 20,000 metered responses and zero unpriced responses; the unpriced column is omitted and the mapping says an omitted column means zero. Every value in range is known. Sidescope nevertheless reported the open interval as partial, the summary as `partial` with bound `at-least` while the known subtotal equalled the exact sum, the headline as `Known amount · incomplete` with value `At least 1250 USD`, the note `includes the current interval · so far`, and the badges `estimate`, `incomplete`, `so far`. The open interval was being treated as missing data, and the same fact was then stated several times.

Required behavior:

- An open interval is a temporal fact. It is known so far and will grow. It is not missing data and is not uncertain by itself. The producer's or mapping's declared quality (`complete`, `partial`, `missing`) reaches the card unchanged; nothing infers quality from timestamps.
- An open right-edge interval whose mapped quality counter is zero or absent counts as complete-so-far: summary quality `complete`, bound `exact`, exact value equal to the known subtotal.
- `incomplete` and `at least` are reserved for a real unknown: a nonzero quality counter on a metric that declares nonnegative unknown contributions, a producer-declared partial cell, or a missing cell. A nonzero counter in the open interval still makes the total at least the known amount; a missing cell or gap stays unknown.
- "So far" appears once on the main card, as the headline note or mark. It is not also a badge, a footnote and a label.
- `estimate` marks a source-reported estimate rather than a measurement. It is a fixed property of the metric, so it is explained generically in Info and the accessible name, not as a badge repeated on every refresh. The wording never assumes list prices or money: the basis, where there is one, comes from the producer's metric label and notices (the example money profile says list-price estimate, not an invoice, in its own labels).
- Sampled gauges keep their semantics. The native output version, wire schemas, producer, sources and mappings are unchanged.
- The full Details and Info keep the temporal truth (which interval is open) and the quality, and the headless `display` report uses the same presentation as the window.

Regression tests: a range whose only open interval has a zero or omitted quality counter yields `complete` and `exact`; the same range with a nonzero counter in that interval still yields `partial` and `at-least`; a missing cell and a producer-declared partial stay unknown.

## Requests in priority order

Items 1 to 5 are the requested work. Item 6 is optional, lower priority, and never a prerequisite for 1 to 5.

| # | Request | Acceptance cue |
| :--- | :--- | :--- |
| 1 | Make the per-core CPU grid compact or optional. A text grid stops scaling at about eight cores. Offered shapes: `cpu.cores = "grid" \| "heatmap" \| "hidden"`, where a heatmap draws one colored cell per core with the value in a tooltip or Info; or only the busiest N cores plus the total. Small core counts may keep today's look | 32 cores cost one or two rows at a 640 px window |
| 2 | Let chart cards sit above or among the built-in cards, through a top-level ordering key such as `layout = ["charts", "anthropic", "cpu", ...]` or a per-card `position`. Hiding built-in cards (Disk, Air quality) through the same key would also help | A chart is visible at 1410 px high without scrolling |
| 3 | A compact chart card. Row one: title left, headline value large on the right (about twice today's size), incompleteness as one mark (`≥ $1,250`, or a trailing `+` or `*`) with the full wording moved to Info. Then the plot with a configurable `plot_height`. No caption line: range, time zone and metric label move to Info. One small control in place of the Details and Info buttons, or revealed on hover or focus. Accessibility labels keep the full wording | Plot takes most of the card height; the quality is stated once; the control is reachable by keyboard |
| 4 | Format money and counts for reading at a glance: `unit = "USD"` as `$1,250` and `$2,400`, thousands separators everywhere, ranked rows as `$500  36%` with the marker explained once in Info, and larger axis and ranked-row labels in the compact style | No `1250 USD`; no per-row `*` repeated |
| 5 | A running total for the day so far: `accumulate = true` on a time-series card draws the running sum over the range so the line ends at the headline value. The interval line stays the default | With interval-total metrics the endpoint equals the headline |
| 6 | Optional: compare against the previous period, `compare = "previous-day"`, drawn as a muted second line on today's time-of-day axis, with the headline showing today and yesterday at this time | Only after 1 to 5 |

## Constraints the request implies

- Incomplete, partial, estimated, missing, zero, signed, gauge and sampled data keep their meaning in every compact form. A single mark replaces repeated wording; it never replaces the distinction.
- Decimals stay exact; shortened text is display only.
- The full wording remains in Info and in accessibility labels.
- Existing configurations stay valid. Small core counts may keep today's look; a large core count may choose the heatmap automatically, so the design is not bound to an unchanged large-core look.

## Unconfirmed observation

In one headless instance a provider card showed a stale mark while its footer said the source had been fetched minutes earlier. It may be a startup artifact of that run. It is recorded only so it can be checked, and is not a confirmed defect.

## Related, already handled

A separate report that a provider card labeled a model-specific weekly limit with the generic word "Weekly" was fixed in `a581e1e`, with permanent regressions. That fix is completed primary acceptance coverage for this work: it must stay fixed and its regressions must keep passing. It is not new work here.

## Owner ruling: 12-hour clocks by default

The owner ruled that every displayed time uses a 12-hour clock with AM/PM by default, with a global option to choose a 24-hour clock. This is a mandatory later requirement, not part of the open-interval repair, and is not implemented yet.

- Scope: native UI clocks, chart axes, reading instants, Info, Details, weather, and the shared human-facing chart CLI presentation (the report `display` block and text output).
- Unchanged: machine-readable RFC 3339 and ISO timestamps in reports, wire data and command arguments stay as they are; the preference affects presentation only.
- Acceptance cue: with the default setting no human-facing time shows a 24-hour form, and the global option restores 24-hour display everywhere the default applied.
