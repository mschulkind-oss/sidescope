//! Cumulative lines as the card model presents them: points at interval ends,
//! dashed after an incomplete prefix, gaps for missing cells, no fake totals.
//! Invented data only.

use serde_json::{Value, json};
use sidescope::chart::config::{ChartCardConfig, ChartKind, ResolvedRequest, resolve_request};
use sidescope::chart::dataset::parse_native_snapshot;
use sidescope::chart::state::{SourceInfo, SourceSnapshot};
use sidescope::chart::time::{Timestamp, parse_instant};
use sidescope::chart_view::{ChartCardModel, LineSeries, PlotModel, build_model_with};
use sidescope::{CardStyle, ClockStyle, PresentOptions, parse_config};
use std::sync::Arc;

const NOW: &str = "2026-11-20T15:30:00Z";

fn ts(text: &str) -> Timestamp {
    parse_instant(text).unwrap()
}

fn request() -> ResolvedRequest {
    let source = parse_config(
        "[[chart_sources]]\nid = \"s\"\ncommand = [\"x\"]\nformat = \"sidescope-chart-v1\"\nwindow = \"6h\"\ntimezone = \"UTC\"\n",
    )
    .unwrap()
    .chart_sources
    .remove(0);
    resolve_request(&source, ts(NOW), 1).unwrap()
}

/// Hourly intervals from 10:00 (index i covers `10+i` to `11+i`), skipping the
/// indices in `holes`; values and quality are for the kept intervals.
fn snapshot(hours: &[u32], values: &[Option<&str>], quality: &[&str]) -> SourceSnapshot {
    let spans: Vec<Value> = hours
        .iter()
        .map(|h| {
            json!({"start": format!("2026-11-20T{h:02}:00:00Z"), "end": format!("2026-11-20T{:02}:00:00Z", h + 1)})
        })
        .collect();
    let json = json!({
        "version": "sidescope-chart-v1",
        "generated_at": "2026-11-20T15:29:50Z",
        "observed_through": null,
        "range": {"start": spans[0]["start"], "end": spans[spans.len()-1]["end"], "timezone": "UTC"},
        "intervals": spans,
        "metrics": {"amount": {"label": "Spend", "unit": "USD", "quantity": "interval_total", "estimate": false}},
        "series": [{"id": "a", "dimensions": {"project": "Alpha"},
            "metrics": {"amount": {"values": values, "quality": quality}}}],
        "notices": []
    });
    SourceSnapshot {
        source_id: "s".to_string(),
        dataset: Some(Arc::new(
            parse_native_snapshot(&json.to_string(), &request()).unwrap(),
        )),
        last_error: None,
        stderr_excerpt: None,
        info: SourceInfo {
            executable: "x".to_string(),
            last_attempt: Some(ts(NOW)),
            last_success: Some(ts(NOW)),
            next_retry: None,
            latency_ms: None,
            revision: 1,
            retry_suspended: false,
            request_window: None,
            timezone: "UTC".to_string(),
            stale_after_seconds: 90,
        },
    }
}

fn card(accumulate: bool) -> ChartCardConfig {
    ChartCardConfig {
        id: "c".to_string(),
        source: "s".to_string(),
        kind: ChartKind::TimeSeries,
        metric: "amount".to_string(),
        title: None,
        summary: accumulate.then_some(sidescope::chart::reduce::Reduction::Sum),
        group_by: Vec::new(),
        top_n: None,
        stack_by: None,
        bounded_percent: false,
        style: CardStyle::Compact,
        plot_height: None,
        accumulate,
    }
}

fn model(snapshot: &SourceSnapshot, accumulate: bool, clock: ClockStyle) -> ChartCardModel {
    build_model_with(
        &card(accumulate),
        snapshot,
        ts(NOW),
        PresentOptions { clock },
    )
}

fn line(model: &ChartCardModel) -> &LineSeries {
    match model.plot() {
        PlotModel::Lines { series, .. } => &series[0],
        other => panic!("lines expected, got {other:?}"),
    }
}

fn values(line: &LineSeries) -> Vec<Vec<f64>> {
    line.segments
        .iter()
        .map(|segment| segment.iter().map(|point| point.value).collect())
        .collect()
}

const COMPLETE: [&str; 3] = ["complete"; 3];

#[test]
fn the_line_starts_at_zero_and_ends_at_the_summary() {
    let snap = snapshot(
        &[10, 11, 12],
        &[Some("100"), Some("50.5"), Some("0")],
        &COMPLETE,
    );
    let m = model(&snap, true, ClockStyle::TwelveHour);
    assert_eq!(values(line(&m)), vec![vec![0.0, 100.0, 150.5, 150.5]]);
    assert!(line(&m).segments[0].iter().all(|point| !point.dashed));
    assert_eq!(
        m.face_value(),
        "$151",
        "the face rounds; the column below is exact"
    );
    assert_eq!(
        m.table_rows().last().unwrap().last().unwrap(),
        "150.5",
        "the running total column ends at the exact summary"
    );
    assert_eq!(
        m.details_header(),
        [
            "Interval",
            "Group",
            "Value",
            "Quality",
            "Unit",
            "Running total"
        ]
    );
}

#[test]
fn accumulate_false_is_the_plain_series() {
    let snap = snapshot(
        &[10, 11, 12],
        &[Some("100"), Some("50"), Some("1")],
        &COMPLETE,
    );
    let m = model(&snap, false, ClockStyle::TwelveHour);
    assert_eq!(values(line(&m)), vec![vec![100.0, 50.0, 1.0]]);
    assert_eq!(m.details_header().len(), 5);
    assert!(line(&m).gaps.is_empty());
}

#[test]
fn readouts_name_the_interval_end_in_the_chosen_clock() {
    let snap = snapshot(
        &[10, 11, 12],
        &[Some("100"), Some("50"), Some("18")],
        &COMPLETE,
    );
    let twelve = model(&snap, true, ClockStyle::TwelveHour);
    assert_eq!(
        twelve.selection_readout(2).unwrap(),
        "Through 1:00 PM · $168 · this interval $18.00 · complete"
    );
    let twenty_four = model(&snap, true, ClockStyle::TwentyFourHour);
    assert!(
        twenty_four
            .selection_readout(2)
            .unwrap()
            .starts_with("Through 13:00 · $168")
    );
}

#[test]
fn a_partial_cell_is_marked_and_the_line_after_it_is_dashed() {
    let snap = snapshot(
        &[10, 11, 12],
        &[Some("100"), Some("50"), Some("10")],
        &["complete", "partial", "complete"],
    );
    let m = model(&snap, true, ClockStyle::TwelveHour);
    let points = &line(&m).segments[0];
    assert_eq!(points.len(), 4);
    assert!(
        !points[2].dashed,
        "the partial cell is reached by a solid line"
    );
    assert!(points[3].dashed, "dashed from the partial cell on");
    assert_ne!(
        points[2].quality,
        sidescope::chart::dataset::Quality::Complete
    );
}

#[test]
fn a_missing_cell_has_a_gap_mark_and_no_connection_across_it() {
    let snap = snapshot(
        &[10, 11, 12],
        &[Some("100"), None, Some("10")],
        &["complete", "missing", "complete"],
    );
    let m = model(&snap, true, ClockStyle::TwelveHour);
    let series = line(&m);
    assert_eq!(series.gaps.len(), 1);
    assert_eq!(values(series), vec![vec![0.0, 100.0], vec![110.0]]);
}

#[test]
fn leading_missing_cells_draw_nothing_and_no_false_zero() {
    let snap = snapshot(
        &[10, 11, 12],
        &[None, Some("5"), Some("5")],
        &["missing", "complete", "complete"],
    );
    let series = line(&model(&snap, true, ClockStyle::TwelveHour)).clone();
    assert!(series.gaps.is_empty());
    assert_eq!(values(&series), vec![vec![5.0, 10.0]]);
    assert!(
        series.segments[0][1].dashed,
        "dashed from the first known cell"
    );
}

#[test]
fn a_time_hole_breaks_the_line_without_a_gap_mark_or_dash() {
    let snap = snapshot(
        &[10, 11, 13],
        &[Some("100"), Some("50"), Some("10")],
        &COMPLETE,
    );
    let m = model(&snap, true, ClockStyle::TwelveHour);
    let series = line(&m);
    assert!(series.gaps.is_empty());
    assert_eq!(
        values(series),
        vec![vec![0.0, 100.0, 150.0], vec![150.0, 160.0]]
    );
    assert!(series.segments.iter().flatten().all(|point| !point.dashed));
    assert_eq!(m.table_rows().len(), 3, "no Details row for the hole");
}
