//! Grouped money and counts from exact decimal text.

use sidescope::chart::decimal::ChartDecimal;
use sidescope::chart_view::{
    amount_text, group_digits, tick_text, tick_text_with_unit, unit_symbol,
};

fn amount(text: &str, unit: &str) -> String {
    amount_text(&ChartDecimal::parse(text).unwrap(), unit)
}

#[test]
fn usd_is_a_grouped_dollar_prefix() {
    assert_eq!(amount("999", "USD"), "$999");
    assert_eq!(amount("1000", "USD"), "$1,000");
    assert_eq!(amount("1234567.5", "USD"), "$1,234,568");
    assert_eq!(amount("12.5", "USD"), "$12.50");
    assert_eq!(amount("-12.5", "USD"), "-$12.50");
}

#[test]
fn twenty_four_integer_digits_group_exactly() {
    let digits = "9".repeat(24);
    let expected = format!("${}", group_digits(&digits));
    assert_eq!(amount(&digits, "USD"), expected);
    assert_eq!(group_digits(&digits).matches(',').count(), 7);
}

#[test]
fn tiny_values_never_print_as_zero_and_observed_zero_does() {
    assert_eq!(amount("0.00001", "USD"), "<$0.0001");
    assert_eq!(amount("-0.00001", "USD"), ">-$0.0001");
    assert_eq!(amount("0", "USD"), "$0");
    assert_eq!(amount("0.00001", "responses"), "<0.0001 responses");
}

#[test]
fn other_units_keep_the_suffix_form() {
    assert_eq!(amount("1250", "EUR"), "1,250 EUR");
    assert_eq!(amount("20000", "responses"), "20,000 responses");
    assert_eq!(amount("42", "percent"), "42.00%");
    assert_eq!(amount("1250", ""), "1,250");
    assert_eq!(unit_symbol("USD"), Some("$"));
    assert_eq!(unit_symbol("EUR"), None);
}

#[test]
fn group_digits_only_touches_the_integer_part() {
    assert_eq!(group_digits("1234567.891"), "1,234,567.891");
    assert_eq!(group_digits("-1000"), "-1,000");
    assert_eq!(group_digits("12"), "12");
    assert_eq!(group_digits("1,000"), "1,000");
}

#[test]
fn tick_labels_gain_the_symbol() {
    assert_eq!(tick_text_with_unit(1200.0, "USD"), "$1.2k");
    assert_eq!(tick_text_with_unit(-3.0, "USD"), "-$3");
    assert_eq!(tick_text_with_unit(0.0, "USD"), "0");
    assert_eq!(tick_text_with_unit(1200.0, "EUR"), "1.2k");
    assert_eq!(tick_text(1200.0), "1.2k");
}
