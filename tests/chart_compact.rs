//! The compact card face: one mark chosen from typed facts, the same truth in
//! Info and the accessible name, and legible plot labels at real widths.
//! Invented data only.

use serde_json::{Value, json};
use sidescope::chart::config::{ChartCardConfig, ChartKind, ResolvedRequest, resolve_request};
use sidescope::chart::dataset::parse_native_snapshot;
use sidescope::chart::state::{SourceInfo, SourceSnapshot};
use sidescope::chart::time::{Timestamp, parse_instant};
use sidescope::chart_view::{
    ChartCardModel, ChartPalette, PlotModel, axis_label_layout, build_model_with, draw_plot,
};
use sidescope::theme::THEMES;
use sidescope::{CardStyle, ClockStyle, PresentOptions, parse_config};
use std::sync::Arc;

use gtk::cairo::{Context, Format, ImageSurface};

const NOW: &str = "2026-11-20T12:00:00Z";

fn ts(text: &str) -> Timestamp {
    parse_instant(text).unwrap()
}

fn request() -> ResolvedRequest {
    let source = parse_config(
        r#"
[[chart_sources]]
id = "example-metrics"
command = ["example-chart-data"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"
"#,
    )
    .unwrap()
    .chart_sources
    .remove(0);
    resolve_request(&source, ts(NOW), 1).unwrap()
}

fn snapshot(json: &Value) -> SourceSnapshot {
    SourceSnapshot {
        source_id: "example-metrics".to_string(),
        dataset: Some(Arc::new(
            parse_native_snapshot(&json.to_string(), &request()).unwrap(),
        )),
        last_error: None,
        stderr_excerpt: None,
        info: SourceInfo {
            executable: "example-chart-data".to_string(),
            last_attempt: Some(ts(NOW)),
            last_success: Some(ts(NOW)),
            next_retry: None,
            latency_ms: Some(42),
            revision: 1,
            retry_suspended: false,
            request_window: None,
            timezone: "UTC".to_string(),
            stale_after_seconds: 90,
        },
    }
}

fn card(kind: ChartKind, style: CardStyle) -> ChartCardConfig {
    ChartCardConfig {
        id: "card".to_string(),
        source: "example-metrics".to_string(),
        kind,
        metric: "amount".to_string(),
        title: Some("Spend".to_string()),
        summary: None,
        group_by: Vec::new(),
        top_n: None,
        stack_by: None,
        bounded_percent: false,
        style,
        plot_height: None,
        accumulate: false,
    }
}

/// One group over invented 20-minute intervals ending at 11:20 or at 12:20
/// when `open` (the newest interval then runs past the request window end).
fn money(
    unknown: Option<&str>,
    values: &[Option<&str>],
    quality: &[&str],
    open: bool,
) -> SourceSnapshot {
    let n = values.len();
    // Simple fixed layout: n consecutive 20-minute intervals ending at the anchor.
    let anchor = ts(if open {
        "2026-11-20T12:20:00Z"
    } else {
        "2026-11-20T11:20:00Z"
    })
    .as_second();
    let spans: Vec<Value> = (0..n)
        .map(|i| {
            let end = anchor - 1_200 * (n - 1 - i) as i64;
            json!({
                "start": Timestamp::from_second(end - 1_200).unwrap().to_string(),
                "end": Timestamp::from_second(end).unwrap().to_string(),
            })
        })
        .collect();
    let mut metric =
        json!({"label": "Spend", "unit": "USD", "quantity": "interval_total", "estimate": false});
    if let Some(unknown) = unknown {
        metric["unknown_contribution"] = json!(unknown);
    }
    json_snapshot(&spans, &metric, values, quality)
}

fn json_snapshot(
    spans: &[Value],
    metric: &Value,
    values: &[Option<&str>],
    quality: &[&str],
) -> SourceSnapshot {
    snapshot(&json!({
        "version": "sidescope-chart-v1",
        "generated_at": "2026-11-20T11:59:50Z",
        "observed_through": null,
        "range": {
            "start": spans[0]["start"],
            "end": spans[spans.len() - 1]["end"],
            "timezone": "UTC"
        },
        "intervals": spans,
        "metrics": {"amount": metric},
        "series": [{
            "id": "a",
            "dimensions": {"project": "Alpha"},
            "metrics": {"amount": {"values": values, "quality": quality}}
        }],
        "notices": []
    }))
}

fn model(config: &ChartCardConfig, snapshot: &SourceSnapshot) -> ChartCardModel {
    build_model_with(config, snapshot, ts(NOW), PresentOptions::default())
}

fn compact(snapshot: &SourceSnapshot) -> ChartCardModel {
    model(&card(ChartKind::TimeSeries, CardStyle::Compact), snapshot)
}

fn info(model: &ChartCardModel) -> String {
    model.info_lines().join("\n")
}

#[test]
fn a_complete_exact_total_has_no_mark() {
    let model = compact(&money(None, &[Some("1250")], &["complete"], false));
    assert_eq!(model.face_value(), "$1,250");
    assert_eq!(model.face_word(), None);
    assert!(info(&model).contains("Total: $1,250"));
    assert!(model.accessible_name().contains("Spend"));
    assert!(model.headline_text().contains("$1,250"));
}

#[test]
fn an_open_interval_adds_the_small_so_far_word_and_nothing_else() {
    let model = compact(&money(
        None,
        &[Some("1000"), Some("250")],
        &["complete", "complete"],
        true,
    ));
    assert_eq!(model.face_value(), "$1,250");
    assert_eq!(model.face_word(), Some("so far"));
    assert!(model.headline_text().contains("so far"));
    assert!(info(&model).contains("includes the current interval"));
}

#[test]
fn at_least_and_incomplete_marks_come_from_the_declared_unknown_contribution() {
    let values = [Some("1000"), Some("250")];
    let quality = ["complete", "partial"];
    let at_least = compact(&money(Some("nonnegative"), &values, &quality, false));
    assert_eq!(at_least.face_value(), "≥ $1,250");
    let incomplete = compact(&money(None, &values, &quality, false));
    assert_eq!(incomplete.face_value(), "$1,250 *");
    assert_eq!(incomplete.face_word(), None);
    for model in [&at_least, &incomplete] {
        assert!(info(model).contains("Marks:"), "the key is in Info once");
        assert!(model.headline_text().contains("incomplete"));
    }
    // The compact face drops the incomplete badge; the mark carries it, and
    // Info still says it.
    assert!(info(&incomplete).contains("Data quality: incomplete"));
}

#[test]
fn no_value_is_a_dash_and_observed_zero_is_dollar_zero() {
    let none = compact(&money(None, &[None, None], &["missing", "missing"], false));
    assert_eq!(none.face_value(), "—");
    assert!(none.message().is_some(), "the message stays visible");
    let zero = compact(&money(
        None,
        &[Some("0"), Some("0")],
        &["complete", "complete"],
        false,
    ));
    assert_eq!(zero.face_value(), "$0");
}

#[test]
fn a_signed_negative_keeps_its_sign_and_currency() {
    let model = compact(&money(None, &[Some("-12.50")], &["complete"], false));
    // The shared amount formatter writes an ASCII hyphen-minus.
    assert_eq!(model.face_value(), "-$12.50");
}

#[test]
fn the_compact_headline_equals_the_full_style_headline_for_the_same_facts() {
    let snapshot = money(
        None,
        &[Some("1000"), Some("250")],
        &["complete", "partial"],
        false,
    );
    let full = model(&card(ChartKind::TimeSeries, CardStyle::Full), &snapshot);
    let small = compact(&snapshot);
    assert_eq!(full.headline(), small.headline());
    assert_eq!(full.accessible_name(), small.accessible_name());
    assert_eq!(full.table_rows(), small.table_rows());
    assert!(
        !info(&full).contains("Marks:"),
        "full style Info is unchanged"
    );
}

#[test]
fn plot_height_sets_the_compact_plot_and_default_is_smaller_than_full() {
    let snapshot = money(
        None,
        &[Some("1"), Some("2")],
        &["complete", "complete"],
        false,
    );
    let mut config = card(ChartKind::TimeSeries, CardStyle::Compact);
    let default = model(&config, &snapshot).preferred_plot_height();
    config.plot_height = Some(140);
    assert_eq!(model(&config, &snapshot).preferred_plot_height(), 140.0);
    assert!(default < 120.0);
}

#[test]
fn ranked_rows_mark_only_rows_that_are_not_complete() {
    let snapshot = money(None, &[Some("500")], &["complete"], false);
    let ranked = model(&card(ChartKind::RankedBars, CardStyle::Compact), &snapshot);
    let PlotModel::Ranked { rows, .. } = ranked.plot() else {
        panic!("ranked plot");
    };
    assert!(rows.iter().all(|row| !row.value_text.contains('*')));
    assert_eq!(rows[0].value_text, "$500");
}

fn palette() -> ChartPalette {
    ChartPalette::from_theme(&THEMES[0])
}

fn many_intervals(count: usize) -> SourceSnapshot {
    let values: Vec<Option<&str>> = (0..count).map(|_| Some("1")).collect();
    let quality = vec!["complete"; count];
    money(None, &values, &quality, false)
}

#[test]
fn axis_labels_never_overlap_and_stay_inside_the_plot_at_real_widths() {
    let snapshot = many_intervals(6);
    for style in [CardStyle::Full, CardStyle::Compact] {
        for clock in [ClockStyle::TwelveHour, ClockStyle::TwentyFourHour] {
            for width in [616.0, 354.0] {
                let config = card(ChartKind::TimeSeries, style);
                let m = build_model_with(&config, &snapshot, ts(NOW), PresentOptions { clock });
                let boxes = axis_label_layout(&m, &palette(), width, m.preferred_plot_height());
                assert!(!boxes.is_empty());
                for pair in boxes.windows(2) {
                    assert!(
                        pair[1].x >= pair[0].x + pair[0].w + 6.0,
                        "{style:?} {clock:?} {width}: {pair:?}"
                    );
                }
                for b in &boxes {
                    assert!(b.x >= 0.0 && b.x + b.w <= width, "{b:?} inside {width}");
                }
            }
        }
    }
}

#[test]
fn drawing_a_compact_card_with_a_selection_readout_succeeds_at_both_widths() {
    let snapshot = many_intervals(6);
    let m = compact(&snapshot);
    for width in [616, 354] {
        let height = m.preferred_plot_height().ceil() as i32;
        let surface = ImageSurface::create(Format::ARgb32, width, height).unwrap();
        let cr = Context::new(&surface).unwrap();
        draw_plot(
            &cr,
            &m,
            &palette(),
            f64::from(width),
            f64::from(height),
            Some(2),
        );
    }
}
