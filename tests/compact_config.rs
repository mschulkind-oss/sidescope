//! Configuration keys for the compact dashboard: defaults, rejections with key
//! paths, and legacy files. `compare` is a follow-up and stays rejected.

use sidescope::{CardStyle, ClockStyle, CpuCores, parse_config, parse_config_detailed};

const SOURCE: &str = r#"[[chart_sources]]
id = "a"
command = ["example"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"
"#;

fn with_card(extra: &str, kind: &str) -> String {
    format!(
        "{SOURCE}\n[[chart_cards]]\nid = \"c\"\nsource = \"a\"\nkind = \"{kind}\"\nmetric = \"m\"\n{extra}\n"
    )
}

fn key_of(source: &str) -> Option<String> {
    parse_config_detailed(source)
        .expect_err("must be rejected")
        .key
}

#[test]
fn defaults_and_legacy_files_parse_to_the_old_behavior() {
    let config = parse_config("").unwrap();
    assert_eq!(config.clock, ClockStyle::TwelveHour);
    assert_eq!(config.cpu.cores, CpuCores::Auto);
    assert!(config.layout.is_none());
    let legacy = parse_config(&with_card("", "time-series")).unwrap();
    let card = &legacy.chart_cards[0];
    assert_eq!(card.style, CardStyle::Full);
    assert_eq!(card.plot_height, None);
    assert!(!card.accumulate);
}

#[test]
fn explicit_values_parse() {
    let config = parse_config(
        "clock = \"24h\"\nlayout = [\"charts\", \"anthropic\"]\n[cpu]\ncores = \"heatmap\"\n",
    )
    .unwrap();
    assert_eq!(config.clock, ClockStyle::TwentyFourHour);
    assert_eq!(config.cpu.cores, CpuCores::Heatmap);
    assert_eq!(config.layout.unwrap(), ["charts", "anthropic"]);
    let card = parse_config(&with_card(
        "style = \"compact\"\nplot_height = 80\naccumulate = true",
        "time-series",
    ))
    .unwrap()
    .chart_cards
    .remove(0);
    assert_eq!(card.style, CardStyle::Compact);
    assert_eq!(card.plot_height, Some(80));
    assert!(card.accumulate);
}

#[test]
fn enabled_still_accepts_any_provider_id_while_layout_is_closed() {
    assert!(parse_config("enabled = [\"not-a-provider\"]").is_ok());
    let issue = parse_config_detailed("layout = [\"not-a-provider\"]").unwrap_err();
    assert_eq!(issue.key.as_deref(), Some("layout[0]"));
    assert!(
        issue.message.contains("anthropic") && issue.message.contains("providers"),
        "{}",
        issue.message
    );
    assert!(parse_config("layout = [\"anthropic@work\"]").is_err());
}

#[test]
fn invalid_values_name_their_key_path() {
    assert!(parse_config("clock = \"13h\"").is_err());
    assert!(parse_config("[cpu]\ncores = \"top\"").is_err());
    assert!(parse_config("[cpu]\nextra = 1").is_err());
    assert_eq!(key_of("layout = []").as_deref(), Some("layout"));
    assert_eq!(
        key_of("layout = [\"cpu\", \"ram\", \"cpu\"]").as_deref(),
        Some("layout[2]")
    );
    assert_eq!(
        key_of("layout = [\"cpu\", \"bogus\"]").as_deref(),
        Some("layout[1]")
    );
    assert!(parse_config(&with_card("style = \"tiny\"", "time-series")).is_err());
}

#[test]
fn plot_height_and_accumulate_rules() {
    for bad in ["47", "401"] {
        let key = key_of(&with_card(&format!("plot_height = {bad}"), "time-series"));
        assert_eq!(key.as_deref(), Some("chart_cards[0].plot_height"), "{bad}");
    }
    assert!(parse_config(&with_card("plot_height = 48", "time-series")).is_ok());
    assert!(parse_config(&with_card("plot_height = 400", "time-bars")).is_ok());
    assert_eq!(
        key_of(&with_card("plot_height = 100", "ranked-bars")).as_deref(),
        Some("chart_cards[0].plot_height")
    );
    for kind in ["time-bars", "ranked-bars"] {
        assert_eq!(
            key_of(&with_card("accumulate = true", kind)).as_deref(),
            Some("chart_cards[0].accumulate")
        );
    }
    assert_eq!(
        key_of(&with_card(
            "accumulate = true\nsummary = \"last\"",
            "time-series"
        ))
        .as_deref(),
        Some("chart_cards[0].accumulate")
    );
}

#[test]
fn accumulate_on_a_gauge_metric_is_rejected_when_the_mapping_declares_it() {
    let mapped = r#"[[chart_sources]]
id = "a"
command = ["example"]
format = "columns-v1"
window = "3h"
timezone = "UTC"

[chart_sources.mapping]
buckets = "/b"
interval_start = "/s"
interval_end = "/e"
groups = "/g"

[[chart_sources.mapping.metrics]]
id = "m"
label = "M"
unit = "percent"
quantity = "gauge"
values = "/v"

[[chart_cards]]
id = "c"
source = "a"
kind = "time-series"
metric = "m"
accumulate = true
"#;
    assert_eq!(key_of(mapped).as_deref(), Some("chart_cards[0].accumulate"));
}

#[test]
fn compare_is_an_unknown_key() {
    assert!(parse_config(&with_card("compare = \"previous-day\"", "time-series")).is_err());
    assert!(parse_config("compare = \"previous-day\"").is_err());
}
