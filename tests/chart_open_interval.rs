//! An open (still-running) interval is a temporal fact, not missing data.
//! Invented answers only: a producer-declared quality is preserved, the
//! mapper's quality counter alone makes a cell uncertain, and the card says
//! "so far" once. Nothing here reads a ledger, account or host configuration.

mod common {
    pub mod charts;
}

use common::charts::*;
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

const KNOWN: [&str; 3] = ["500", "700", "1200"];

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

fn replay(output: &str, card_toml_text: &str, details: bool) -> Out {
    let scratch = Scratch::new(&format!("open-{}", output.len() + card_toml_text.len()));
    let data = scratch.write("a.json", output);
    let config = scratch.config(&format!("{SOURCE}\n{card_toml_text}"));
    let mut args = vec![
        "charts", "replay", "--config", &config, "--at", AT, "--data",
    ];
    let pair = format!("a={data}");
    args.push(&pair);
    if details {
        args.extend(["--details", "c"]);
    }
    run(&args)
}

fn assert_known_open_total(output: &str) {
    for kind in [
        ChartKind::TimeSeries,
        ChartKind::TimeBars,
        ChartKind::RankedBars,
    ] {
        let (facts, model) = model_of(output, &card(kind, "cost"));
        let summary = facts.summary.as_ref().unwrap();
        assert_eq!(summary.quality, Quality::Complete, "{kind:?}");
        assert_eq!(summary.bound, Bound::Exact, "{kind:?}");
        assert_eq!(summary.exact.as_ref().unwrap().to_plain_string(), "2400");
        assert_eq!(
            summary.known_subtotal.as_ref().unwrap().to_plain_string(),
            "2400"
        );
        assert!(facts.intervals.as_ref().unwrap().open_right_edge);
        assert_eq!(facts.intervals.as_ref().unwrap().partial, 0);
        let headline = model.headline().unwrap();
        assert!(
            !headline.label.contains("incomplete") && !headline.value.contains("At least"),
            "{kind:?}: {headline:?}"
        );
        let words: Vec<&str> = model.badges().iter().map(String::as_str).collect();
        assert!(words.is_empty(), "{kind:?}: no badges, got {words:?}");
        // "so far" appears once on the main card: the headline note.
        let main = format!(
            "{} {} {} {} {}",
            headline.label,
            headline.value,
            headline.note.clone().unwrap_or_default(),
            words.join(" "),
            model.footnote().unwrap_or_default()
        );
        assert_eq!(main.matches("so far").count(), 1, "{kind:?}: {main}");
    }
}

#[test]
fn a_known_open_interval_with_the_counter_column_omitted_is_exact() {
    assert_known_open_total(&one(json!(KNOWN), None));
}

#[test]
fn a_known_open_interval_with_an_explicit_zero_counter_is_exact() {
    assert_known_open_total(&one(json!(KNOWN), Some(json!([0, 0, 0]))));
}

#[test]
fn a_nonzero_counter_in_the_open_interval_is_still_a_lower_bound() {
    let output = one(json!(KNOWN), Some(json!([0, 0, 2])));
    for kind in [
        ChartKind::TimeSeries,
        ChartKind::TimeBars,
        ChartKind::RankedBars,
    ] {
        let (facts, model) = model_of(&output, &card(kind, "cost"));
        let summary = facts.summary.as_ref().unwrap();
        assert_eq!(summary.quality, Quality::Partial, "{kind:?}");
        assert_eq!(summary.bound, Bound::AtLeast, "{kind:?}");
        assert_eq!(
            summary.known_subtotal.as_ref().unwrap().to_plain_string(),
            "2400"
        );
        let headline = model.headline().unwrap();
        assert!(headline.value.starts_with("At least"), "{headline:?}");
    }
}

#[test]
fn a_missing_cell_in_the_open_interval_stays_unknown() {
    let output = one(json!(["500", "700", null]), None);
    let (facts, model) = model_of(&output, &card(ChartKind::TimeBars, "cost"));
    let summary = facts.summary.as_ref().unwrap();
    assert_ne!(summary.quality, Quality::Complete);
    assert_eq!(summary.exact, None);
    assert_ne!(summary.bound, Bound::Exact);
    assert!(model.headline().unwrap().label.contains("incomplete"));
}

#[test]
fn a_gap_between_closed_intervals_stays_unknown_beside_a_known_open_one() {
    let output = one(json!(["500", null, "1200"]), None);
    let (facts, _) = model_of(&output, &card(ChartKind::TimeSeries, "cost"));
    let summary = facts.summary.as_ref().unwrap();
    assert_ne!(summary.quality, Quality::Complete);
    assert_eq!(summary.exact, None);
    assert_eq!(facts.intervals.as_ref().unwrap().missing, 1);
}

#[test]
fn a_producer_declared_partial_is_preserved_in_the_native_format() {
    let source = parse_config(
        r#"[[chart_sources]]
id = "n"
command = ["example-chart-data"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"
"#,
    )
    .unwrap()
    .chart_sources
    .remove(0);
    let request = resolve_request(&source, ts("2026-11-20T12:00:00Z"), 1).unwrap();
    let text = |quality: &str| {
        std::fs::read_to_string(fixture("native/partial-current.json"))
            .unwrap()
            .replacen(
                "\"complete\"\n          ]",
                &format!("\"{quality}\"\n          ]"),
                1,
            )
    };
    // Last cell: the open day. Complete stays complete, partial stays partial.
    for (declared, expected) in [
        ("complete", Quality::Complete),
        ("partial", Quality::Partial),
    ] {
        let dataset = normalize_output(&source, &text(declared), &request).unwrap();
        let cells = &dataset.series()[0].metrics["amount"];
        assert_eq!(cells[1].quality, expected, "declared {declared}");
    }
}

#[test]
fn the_estimate_caveat_is_in_info_and_the_accessible_name_not_a_badge() {
    let (_, model) = model_of(&one(json!(KNOWN), None), &card(ChartKind::TimeBars, "cost"));
    assert_estimate_is_generic(&model);
}

/// An estimate need not be money: a percentage-point quota estimate carries
/// no list-price meaning, and the card must not claim one.
#[test]
fn a_nonmoney_estimate_gets_the_generic_caveat_without_list_price_wording() {
    let source = SOURCE
        .replace("unit = \"USD\"", "unit = \"percentage points\"")
        .replace("id = \"cost\"", "id = \"quota\"");
    let output = one(json!(["1.5", "2.5", "3"]), None);
    let (_, model) = model_from(&source, &output, &card(ChartKind::TimeBars, "quota"));
    assert_estimate_is_generic(&model);
}

fn assert_estimate_is_generic(model: &sidescope::chart_view::ChartCardModel) {
    assert!(!model.badges().iter().any(|badge| badge == "estimate"));
    let info = model.info_lines().join("\n");
    assert!(
        info.contains("Estimate: a source-reported estimate, not a measurement"),
        "{info}"
    );
    assert!(info.contains("source notices"), "{info}");
    assert!(model.accessible_name().contains("estimated metric"));
    let all = format!("{info} {}", model.accessible_name()).to_lowercase();
    assert!(
        !all.contains("list") && !all.contains("invoice"),
        "an estimate descriptor must not assert a pricing basis: {all}"
    );
}

#[test]
fn the_cli_report_says_exact_and_so_far_once_for_a_known_open_total() {
    let cards =
        "[[chart_cards]]\nid = \"c\"\nsource = \"a\"\nkind = \"time-bars\"\nmetric = \"cost\"\n";
    let out = replay(&one(json!(KNOWN), None), cards, true);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let card = out.card("c");
    assert_eq!(card["summary"]["quality"], "complete");
    assert_eq!(card["summary"]["bound"], "exact");
    assert_eq!(card["summary"]["exact"], "2400");
    assert_eq!(card["intervals"]["open_right_edge"], true);
    assert_eq!(card["intervals"]["partial"], 0);
    let display = &card["display"];
    assert_eq!(display["headline"]["label"], "Total");
    assert_eq!(display["headline"]["value"], "$2,400");
    assert_eq!(display["badges"], json!([]));
    assert!(display["footnote"].is_null());
    let text = display.to_string();
    assert!(
        !text.contains("incomplete") && !text.contains("At least"),
        "{text}"
    );
    assert_eq!(
        format!(
            "{} {}",
            display["headline"]["note"], display["headline"]["label"]
        )
        .matches("so far")
        .count(),
        1
    );
    // The full Details still say which interval is open.
    let rows = card["details"]["rows"].as_array().unwrap();
    assert!(
        rows.iter().all(|row| row["quality"] == "complete"),
        "{rows:?}"
    );
}

#[test]
fn the_cli_report_keeps_at_least_for_a_nonzero_counter_in_the_open_interval() {
    let cards =
        "[[chart_cards]]\nid = \"c\"\nsource = \"a\"\nkind = \"time-bars\"\nmetric = \"cost\"\n";
    let out = replay(&one(json!(KNOWN), Some(json!([0, 0, 2]))), cards, false);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let card = out.card("c");
    assert_eq!(card["summary"]["quality"], "partial");
    assert_eq!(card["summary"]["bound"], "at-least");
    assert!(
        card["display"]["headline"]["value"]
            .as_str()
            .unwrap()
            .starts_with("At least")
    );
}
