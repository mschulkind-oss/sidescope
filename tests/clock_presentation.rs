//! The displayed clock is 12-hour by default and 24-hour on request; machine
//! timestamps and argv never change. Invented data only.

mod common {
    pub mod charts;
}

use common::charts::*;
use serde_json::{Value, json};
use sidescope::chart::time::{ChartZone, Interval, parse_instant};
use sidescope::chart_view::{
    axis_time, axis_time_with, instant_text, instant_text_with, local_text, local_text_with,
    range_text, range_text_with,
};
use sidescope::clock::{ClockParts, ClockStyle, axis_clock_text, clock_text, iso_local_clock_text};

const H12: ClockStyle = ClockStyle::TwelveHour;
const H24: ClockStyle = ClockStyle::TwentyFourHour;

fn parts(hour: u8, minute: u8, second: Option<u8>, nanos: u32) -> ClockParts {
    ClockParts {
        hour,
        minute,
        second,
        nanos,
    }
}

#[test]
fn clock_text_covers_noon_midnight_and_hour_edges() {
    assert_eq!(clock_text(H12, parts(0, 30, None, 0)), "12:30 AM");
    assert_eq!(clock_text(H12, parts(12, 0, None, 0)), "12:00 PM");
    assert_eq!(clock_text(H12, parts(12, 59, None, 0)), "12:59 PM");
    assert_eq!(clock_text(H12, parts(1, 0, None, 0)), "1:00 AM");
    assert_eq!(clock_text(H12, parts(23, 5, None, 0)), "11:05 PM");
    assert_eq!(clock_text(H24, parts(0, 30, None, 0)), "00:30");
}

#[test]
fn seconds_and_fractions_attach_before_the_meridiem() {
    assert_eq!(clock_text(H12, parts(13, 30, Some(5), 0)), "1:30:05 PM");
    assert_eq!(
        clock_text(H12, parts(13, 30, Some(5), 500_000_000)),
        "1:30:05.5 PM"
    );
    assert_eq!(
        clock_text(H12, parts(13, 30, Some(5), 123_456_789)),
        "1:30:05.123456789 PM"
    );
    assert_eq!(
        clock_text(H24, parts(13, 30, Some(5), 123_456_789)),
        "13:30:05.123456789"
    );
    // A fraction never appears without seconds.
    assert_eq!(clock_text(H12, parts(13, 30, None, 5)), "1:30 PM");
}

#[test]
fn axis_labels_in_both_styles() {
    assert_eq!(axis_clock_text(H12, 9, 0), "9 AM");
    assert_eq!(axis_clock_text(H12, 9, 30), "9:30 AM");
    assert_eq!(axis_clock_text(H12, 0, 0), "12 AM");
    assert_eq!(axis_clock_text(H12, 12, 0), "12 PM");
    assert_eq!(axis_clock_text(H24, 9, 0), "09:00");
    assert_eq!(axis_clock_text(H24, 9, 30), "09:30");
}

#[test]
fn iso_local_clock_text_reads_valid_and_rejects_malformed() {
    assert_eq!(
        iso_local_clock_text(H12, "2026-10-05T15:00").as_deref(),
        Some("3:00 PM")
    );
    assert_eq!(
        iso_local_clock_text(H24, "2026-10-05T15:00").as_deref(),
        Some("15:00")
    );
    assert_eq!(
        iso_local_clock_text(H12, "2026-10-05T00:05").as_deref(),
        Some("12:05 AM")
    );
    for bad in [
        "",
        "2026-10-05",
        "2026-10-05 15:00",
        "2026-10-05T25:00",
        "2026-10-05T15:61",
        "2026-10-05Tab:cd",
    ] {
        assert_eq!(iso_local_clock_text(H12, bad), None, "{bad}");
    }
}

#[test]
fn instants_keep_the_offset_so_a_repeated_dst_hour_stays_distinct() {
    let zone = ChartZone::parse("America/New_York").unwrap();
    let first = parse_instant("2026-11-01T05:30:00Z").unwrap();
    let second = parse_instant("2026-11-01T06:30:00Z").unwrap();
    assert_eq!(
        local_text_with(first, &zone, H12),
        "2026-11-01 1:30:00 AM -04:00"
    );
    assert_eq!(
        local_text_with(second, &zone, H12),
        "2026-11-01 1:30:00 AM -05:00"
    );
    assert_eq!(
        local_text_with(first, &zone, H24),
        "2026-11-01 01:30:00 -04:00"
    );
    let fraction = parse_instant("2026-03-08T17:30:05.123456789Z").unwrap();
    assert_eq!(
        instant_text_with(fraction, &zone, H12),
        "2026-03-08 1:30:05.123456789 PM -04:00"
    );
    assert_eq!(
        instant_text_with(fraction, &zone, H24),
        "2026-03-08 13:30:05.123456789 -04:00"
    );
}

#[test]
fn the_skipped_spring_hour_never_prints() {
    let zone = ChartZone::parse("America/New_York").unwrap();
    let before = parse_instant("2026-03-08T06:59:00Z").unwrap();
    let after = parse_instant("2026-03-08T07:00:00Z").unwrap();
    assert!(local_text_with(before, &zone, H12).contains("1:59:00 AM -05:00"));
    assert!(local_text_with(after, &zone, H12).contains("3:00:00 AM -04:00"));
}

#[test]
fn ranges_and_axes_follow_the_style_and_old_names_render_the_default() {
    let zone = ChartZone::parse("UTC").unwrap();
    let range = Interval {
        start: parse_instant("2026-11-20T09:00:00Z").unwrap(),
        end: parse_instant("2026-11-20T17:30:00Z").unwrap(),
    };
    assert_eq!(
        range_text_with(&range, &zone, H12),
        "2026-11-20 9:00 AM–5:30 PM UTC"
    );
    assert_eq!(
        range_text_with(&range, &zone, H24),
        "2026-11-20 09:00–17:30 UTC"
    );
    assert_eq!(
        range_text(&range, &zone),
        range_text_with(&range, &zone, H12)
    );
    let at = parse_instant("2026-11-20T09:00:00Z").unwrap();
    assert_eq!(axis_time_with(at, &zone, 3600, H12), "9 AM");
    assert_eq!(axis_time_with(at, &zone, 3600, H24), "09:00");
    assert_eq!(
        axis_time(at, &zone, 3600),
        axis_time_with(at, &zone, 3600, H12)
    );
    assert_eq!(local_text(at, &zone), local_text_with(at, &zone, H12));
    assert_eq!(instant_text(at, &zone), instant_text_with(at, &zone, H12));
}

#[test]
fn weather_hourly_description_is_12_hour_by_default() {
    let display = sidescope::weather::demo_cards()
        .into_iter()
        .find_map(|card| card.weather)
        .expect("a demo weather card");
    let default = display.hourly_description();
    assert_eq!(default, display.hourly_description_with(H12));
    let first = default.lines().next().unwrap();
    assert!(first.contains("AM") || first.contains("PM"), "{first}");
    let plain = display.hourly_description_with(H24);
    assert!(!plain.contains("AM") && !plain.contains("PM"), "{plain}");
}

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
dimensions = []

[[chart_sources.mapping.metrics]]
id = "cost"
label = "Cost"
unit = "USD"
quantity = "interval_total"
values = "/cost"

[[chart_cards]]
id = "c"
source = "a"
kind = "time-series"
metric = "cost"
"#;

fn report(clock_line: &str) -> Value {
    static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let scratch = Scratch::new(&format!(
        "clock-{seq}-{}",
        clock_line.replace([' ', '"', '='], "")
    ));
    let data = scratch.write(
        "a.json",
        json!({
            "buckets": [
                {"start": "2026-11-20T11:45:00Z", "end": "2026-11-20T11:50:00Z"},
                {"start": "2026-11-20T11:50:00Z", "end": "2026-11-20T11:55:00Z"},
            ],
            "groups": [{"keys": [], "cost": ["5", "7"]}]
        })
        .to_string(),
    );
    let config = scratch.config(&format!("{clock_line}\n{SOURCE}"));
    let pair = format!("a={data}");
    let out = run(&[
        "charts",
        "replay",
        "--config",
        &config,
        "--at",
        "2026-11-20T12:00:00Z",
        "--data",
        &pair,
        "--details",
        "c",
        "--show-argv",
    ]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    out.card("c").clone()
}

#[test]
fn the_cli_display_is_12_hour_by_default_and_24_hour_on_request() {
    let default = report("");
    let explicit = report("clock = \"12h\"");
    let plain = report("clock = \"24h\"");
    assert_eq!(default["display"], explicit["display"]);
    assert!(
        default["display"]["subtitle"]
            .as_str()
            .unwrap()
            .contains("AM")
    );
    assert!(
        plain["display"]["subtitle"]
            .as_str()
            .unwrap()
            .contains("11:45–11:55")
    );
}

#[test]
fn machine_fields_are_byte_identical_between_styles() {
    let mut a = report("clock = \"12h\"");
    let mut b = report("clock = \"24h\"");
    for card in [&mut a, &mut b] {
        card.as_object_mut().unwrap().remove("display");
        card.as_object_mut().unwrap().remove("drawing");
    }
    let detail_machine = |card: &Value| {
        card["details"]["rows"].as_array().map(|rows| {
            rows.iter()
                .map(|row| row["interval"].clone())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(detail_machine(&a), detail_machine(&b));
    assert_eq!(a["summary"], b["summary"]);
    assert_eq!(a["intervals"], b["intervals"]);
    assert_eq!(a["rows"], b["rows"]);
    assert!(
        a["details"]["rows"][0]["interval"]["start"]
            .as_str()
            .unwrap()
            .ends_with('Z')
    );
}
