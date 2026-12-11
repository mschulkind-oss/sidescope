//! Cumulative facts: running totals are `sum_cells` over prefixes, end exactly
//! at the summary in value, quality and bound, and a time hole between
//! declared intervals is geometry only. Invented data only.

use serde_json::{Value, json};
use sidescope::chart::config::{ChartCardConfig, ChartKind, resolve_request};
use sidescope::chart::dataset::Quality;
use sidescope::chart::facts::{Bound, DataOrigin, reduce_card};
use sidescope::chart::state::{SourceInfo, SourceSnapshot};
use sidescope::chart::time::{Timestamp, parse_instant};
use sidescope::chart_mapping::normalize_output;
use sidescope::chart_view::present_card;
use sidescope::parse_config;
use std::sync::Arc;

const AT: &str = "2026-11-20T12:00:00Z";

const SOURCE: &str = r#"[[chart_sources]]
id = "a"
command = ["example-ledger"]
format = "columns-v1"
window = "15m"
timezone = "UTC"

[chart_sources.mapping]
buckets = "/buckets"
interval_start = "/start"
interval_end = "/end"
groups = "/groups"
dimensions = [{ name = "project", pointer = "/keys/0" }]

[[chart_sources.mapping.metrics]]
id = "cost"
label = "Cost"
unit = "USD"
quantity = "interval_total"
estimate = true
unknown_contribution = "nonnegative"
values = "/cost"
quality_counter = "/unpriced"
omitted = "zero"
"#;

/// Three five-minute buckets; the last ends after the request window ends at AT.
fn buckets() -> Value {
    json!([
        {"start": "2026-11-20T11:45:00Z", "end": "2026-11-20T11:50:00Z"},
        {"start": "2026-11-20T11:50:00Z", "end": "2026-11-20T11:55:00Z"},
        {"start": "2026-11-20T11:55:00Z", "end": "2026-11-20T12:05:00Z"},
    ])
}

fn answer(groups: Value) -> String {
    json!({"buckets": buckets(), "groups": groups}).to_string()
}

fn one(cost: Value, unpriced: Option<Value>) -> String {
    let mut group = json!({"keys": ["alpha"], "cost": cost});
    if let Some(unpriced) = unpriced {
        group["unpriced"] = unpriced;
    }
    answer(json!([group]))
}

fn card(kind: ChartKind, metric: &str) -> ChartCardConfig {
    ChartCardConfig {
        id: "c".to_string(),
        source: "a".to_string(),
        kind,
        metric: metric.to_string(),
        title: None,
        summary: None,
        group_by: Vec::new(),
        top_n: None,
        stack_by: None,
        bounded_percent: false,
        style: sidescope::CardStyle::Full,
        plot_height: None,
        accumulate: false,
    }
}

fn ts(text: &str) -> Timestamp {
    parse_instant(text).unwrap()
}

/// normalize_output -> reduce_card -> present_card, in process.
fn model_of(
    output: &str,
    config: &ChartCardConfig,
) -> (
    sidescope::chart::facts::CardFacts,
    sidescope::chart_view::ChartCardModel,
) {
    model_from(SOURCE, output, config)
}

fn model_from(
    source_toml: &str,
    output: &str,
    config: &ChartCardConfig,
) -> (
    sidescope::chart::facts::CardFacts,
    sidescope::chart_view::ChartCardModel,
) {
    let source = parse_config(source_toml).unwrap().chart_sources.remove(0);
    let request = resolve_request(&source, ts(AT), 1).unwrap();
    let dataset = normalize_output(&source, output, &request).unwrap();
    let snapshot = SourceSnapshot {
        source_id: "a".to_string(),
        dataset: Some(Arc::new(dataset)),
        last_error: None,
        stderr_excerpt: None,
        info: SourceInfo {
            executable: "example-ledger".to_string(),
            last_attempt: Some(ts(AT)),
            last_success: Some(ts(AT)),
            next_retry: None,
            latency_ms: Some(1),
            revision: 1,
            retry_suspended: false,
            request_window: None,
            timezone: "UTC".to_string(),
            stale_after_seconds: 90,
        },
    };
    let facts = reduce_card(config, &snapshot, ts(AT), DataOrigin::Live);
    let model = present_card(&facts);
    (facts, model)
}

fn acc() -> ChartCardConfig {
    ChartCardConfig {
        accumulate: true,
        ..card(ChartKind::TimeSeries, "cost")
    }
}

fn cum_values(facts: &sidescope::chart::facts::CardFacts) -> Vec<Option<String>> {
    facts.rows[0]
        .cumulative
        .as_ref()
        .expect("accumulating card")
        .iter()
        .map(|cell| cell.known_subtotal.as_ref().map(|v| v.to_plain_string()))
        .collect()
}

fn assert_endpoint_is_summary(facts: &sidescope::chart::facts::CardFacts) {
    let summary = facts.summary.as_ref().unwrap();
    let last = facts.rows[0].cumulative.as_ref().unwrap().last().unwrap();
    assert_eq!(last.known_subtotal, summary.known_subtotal);
    assert_eq!(last.quality, summary.quality);
    assert_eq!(last.bound, summary.bound);
}

#[test]
fn accumulate_false_has_no_cumulative_cells() {
    let (facts, _) = model_of(
        &one(json!(["500", "700", "1200"]), None),
        &card(ChartKind::TimeSeries, "cost"),
    );
    assert!(facts.rows[0].cumulative.is_none());
    assert_eq!(facts.cumulative_overflow, None);
}

#[test]
fn complete_cells_end_at_the_summary_and_leave_original_cells_untouched() {
    let (plain, _) = model_of(
        &one(json!(["500", "700", "1200"]), None),
        &card(ChartKind::TimeSeries, "cost"),
    );
    let (facts, model) = model_of(&one(json!(["500", "700", "1200"]), None), &acc());
    assert_eq!(
        cum_values(&facts),
        vec![Some("500".into()), Some("1200".into()), Some("2400".into())]
    );
    assert_endpoint_is_summary(&facts);
    assert_eq!(facts.rows[0].cells, plain.rows[0].cells);
    assert!(facts.rows[0].cumulative.as_ref().unwrap()[2].open);
    assert!(!facts.rows[0].cumulative.as_ref().unwrap()[0].open);
    assert_eq!(model.headline().unwrap().value, "$2,400");
}

#[test]
fn a_time_hole_between_complete_cells_stays_complete_and_exact() {
    let output = json!({
        "buckets": [
            {"start": "2026-11-20T11:45:00Z", "end": "2026-11-20T11:50:00Z"},
            {"start": "2026-11-20T11:55:00Z", "end": "2026-11-20T12:00:00Z"},
        ],
        "groups": [{"keys": ["alpha"], "cost": ["500", "700"]}]
    })
    .to_string();
    let (facts, _) = model_of(&output, &acc());
    let cells = facts.rows[0].cumulative.as_ref().unwrap();
    assert_eq!(cells.len(), 2, "no cell is invented for the hole");
    assert_eq!(
        cum_values(&facts),
        vec![Some("500".into()), Some("1200".into())]
    );
    assert!(cells.iter().all(|cell| cell.quality == Quality::Complete));
    assert!(cells.iter().all(|cell| cell.bound == Bound::Exact));
    assert_endpoint_is_summary(&facts);
}

#[test]
fn a_partial_cell_makes_later_prefixes_at_least_and_the_endpoint_still_matches() {
    let (facts, _) = model_of(
        &one(json!(["500", "700", "1200"]), Some(json!([0, 3, 0]))),
        &acc(),
    );
    let cells = facts.rows[0].cumulative.as_ref().unwrap();
    assert_eq!(cells[0].quality, Quality::Complete);
    assert_eq!(cells[1].quality, Quality::Partial);
    assert_eq!(cells[1].bound, Bound::AtLeast);
    assert_eq!(cells[2].quality, Quality::Partial);
    assert_eq!(cum_values(&facts)[2].as_deref(), Some("2400"));
    assert_endpoint_is_summary(&facts);
}

#[test]
fn an_explicit_missing_cell_propagates_and_a_hole_adds_nothing_more() {
    let output = json!({
        "buckets": [
            {"start": "2026-11-20T11:35:00Z", "end": "2026-11-20T11:40:00Z"},
            {"start": "2026-11-20T11:45:00Z", "end": "2026-11-20T11:50:00Z"},
            {"start": "2026-11-20T11:55:00Z", "end": "2026-11-20T12:00:00Z"},
        ],
        "groups": [{"keys": ["alpha"], "cost": ["100", null, "300"]}]
    })
    .to_string();
    let (facts, _) = model_of(&output, &acc());
    let cells = facts.rows[0].cumulative.as_ref().unwrap();
    assert_eq!(cells[0].quality, Quality::Complete);
    assert_eq!(cells[1].quality, Quality::Missing);
    assert_eq!(
        cells[1].known_subtotal.as_ref().unwrap().to_plain_string(),
        "100"
    );
    assert_eq!(cells[2].quality, Quality::Missing);
    assert_endpoint_is_summary(&facts);
}

#[test]
fn leading_missing_cells_have_no_value_and_all_missing_has_none() {
    let output = json!({
        "buckets": [
            {"start": "2026-11-20T11:45:00Z", "end": "2026-11-20T11:50:00Z"},
            {"start": "2026-11-20T11:50:00Z", "end": "2026-11-20T11:55:00Z"},
        ],
        "groups": [{"keys": ["alpha"], "cost": [null, "300"]}]
    })
    .to_string();
    let (facts, _) = model_of(&output, &acc());
    assert_eq!(cum_values(&facts), vec![None, Some("300".into())]);
    let all = json!({
        "buckets": [{"start": "2026-11-20T11:45:00Z", "end": "2026-11-20T11:50:00Z"}],
        "groups": [{"keys": ["alpha"], "cost": [null]}]
    })
    .to_string();
    let (facts, _) = model_of(&all, &acc());
    assert_eq!(cum_values(&facts), vec![None]);
}

#[test]
fn a_declared_zero_is_an_observed_zero_not_a_missing_value() {
    let (facts, _) = model_of(&one(json!(["0", "0", "5"]), None), &acc());
    assert_eq!(
        cum_values(&facts),
        vec![Some("0".into()), Some("0".into()), Some("5".into())]
    );
    assert_endpoint_is_summary(&facts);
}

#[test]
fn an_overflowing_running_total_refuses_the_card_like_the_headline_sum() {
    // Prefix sums are the headline's own sequential partial sums, so a prefix
    // overflow is always a headline overflow: the card is refused, no cell
    // carries a value and no overflow index is reported.
    let big = "9".repeat(24);
    let (facts, _) = model_of(&one(json!([big, big, "1"]), None), &acc());
    assert!(facts.summary.is_none());
    assert!(facts.rows.iter().all(|row| row.cumulative.is_none()));
    assert_eq!(facts.cumulative_overflow, None);
}

#[test]
fn group_endpoints_sum_to_the_headline() {
    let output = answer(json!([
        {"keys": ["alpha"], "cost": ["1", "2", "3"]},
        {"keys": ["beta"], "cost": ["10", "20", "30"]},
    ]));
    let config = ChartCardConfig {
        group_by: vec!["project".to_string()],
        ..acc()
    };
    let (facts, _) = model_of(&output, &config);
    let total: i64 = facts
        .rows
        .iter()
        .map(|row| {
            row.cumulative
                .as_ref()
                .unwrap()
                .last()
                .unwrap()
                .known_subtotal
                .as_ref()
                .unwrap()
                .to_plain_string()
                .parse::<i64>()
                .unwrap()
        })
        .sum();
    assert_eq!(
        Some(total.to_string()),
        facts
            .summary
            .as_ref()
            .unwrap()
            .known_subtotal
            .as_ref()
            .map(|v| v.to_plain_string())
    );
}
