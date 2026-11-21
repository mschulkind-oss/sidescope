//! `layout` parsing and arrangement over invented cards.

use sidescope::layout::{Arrangement, Section, arrange, parse_layout};
use sidescope::{Card, dashboard};

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| id.to_string()).collect()
}

fn cards(list: &[&str]) -> Vec<Card> {
    list.iter()
        .map(|id| dashboard::card(id, id, "", vec![]))
        .collect()
}

const ALL: [&str; 10] = [
    "anthropic",
    "anthropic@work",
    "invented-agent",
    "cpu",
    "ram",
    "network",
    "disk",
    "sensors",
    "weather",
    "air",
];

#[test]
fn parses_reserved_and_known_provider_ids() {
    let sections = parse_layout(&ids(&["charts", "anthropic", "cpu", "providers", "air"])).unwrap();
    assert_eq!(
        sections,
        [
            Section::Charts,
            Section::Provider("anthropic".into()),
            Section::Cpu,
            Section::Providers,
            Section::Air
        ]
    );
}

#[test]
fn rejects_empty_unknown_and_duplicate_with_key_paths() {
    assert_eq!(
        parse_layout(&[]).unwrap_err().key.as_deref(),
        Some("layout")
    );
    let unknown = parse_layout(&ids(&["cpu", "memory"])).unwrap_err();
    assert_eq!(unknown.key.as_deref(), Some("layout[1]"));
    assert!(unknown.message.contains("ram") && unknown.message.contains("charts"));
    let duplicate = parse_layout(&ids(&["cpu", "ram", "cpu"])).unwrap_err();
    assert_eq!(duplicate.key.as_deref(), Some("layout[2]"));
}

#[test]
fn legacy_none_keeps_every_card_in_order_with_charts_after() {
    let all = cards(&ALL);
    let arrangement = arrange(&all, None);
    assert_eq!(
        arrangement,
        Arrangement {
            before: (0..10).collect(),
            after: vec![],
            charts_visible: true
        }
    );
}

#[test]
fn charts_first_and_charts_mid_split_the_cards() {
    let all = cards(&ALL);
    let first = arrange(
        &all,
        Some(&parse_layout(&ids(&["charts", "cpu", "ram"])).unwrap()),
    );
    assert_eq!(
        first,
        Arrangement {
            before: vec![],
            after: vec![3, 4],
            charts_visible: true
        }
    );
    let mid = arrange(
        &all,
        Some(&parse_layout(&ids(&["anthropic", "charts", "cpu"])).unwrap()),
    );
    assert_eq!(
        mid,
        Arrangement {
            before: vec![0, 1],
            after: vec![3],
            charts_visible: true
        }
    );
}

#[test]
fn unlisted_sections_are_hidden_and_charts_can_be_hidden() {
    let all = cards(&ALL);
    let arrangement = arrange(&all, Some(&parse_layout(&ids(&["ram", "cpu"])).unwrap()));
    assert_eq!(
        arrangement,
        Arrangement {
            before: vec![4, 3],
            after: vec![],
            charts_visible: false
        }
    );
}

#[test]
fn providers_means_those_not_named_individually_and_a_base_id_matches_every_entry() {
    let all = cards(&ALL);
    let layout = parse_layout(&ids(&["anthropic", "providers"])).unwrap();
    // `anthropic` places anthropic and anthropic@work; `providers` adds the rest.
    assert_eq!(arrange(&all, Some(&layout)).before, vec![0, 1, 2]);
    let only = parse_layout(&ids(&["providers"])).unwrap();
    assert_eq!(arrange(&all, Some(&only)).before, vec![0, 1, 2]);
}

#[test]
fn a_listed_section_with_nothing_to_show_is_valid_and_empty() {
    let all = cards(&["cpu"]);
    let layout = parse_layout(&ids(&["providers", "sensors", "cpu"])).unwrap();
    assert_eq!(arrange(&all, Some(&layout)).before, vec![0]);
}
