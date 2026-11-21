//! Clock presentation: one pure style value and the only formatter of
//! displayed times of day. `AM` and `PM` are literals, never a locale's `%p`.
//! Machine timestamps never pass through here.

use serde::Deserialize;

/// How a displayed time of day is written. Twelve-hour is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum ClockStyle {
    #[default]
    #[serde(rename = "12h")]
    TwelveHour,
    #[serde(rename = "24h")]
    TwentyFourHour,
}

/// Typed components of one local time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockParts {
    pub hour: u8,
    pub minute: u8,
    pub second: Option<u8>,
    pub nanos: u32,
}

fn meridiem(hour: u8) -> (u8, &'static str) {
    let twelve = match hour % 12 {
        0 => 12,
        other => other,
    };
    (twelve, if hour < 12 { "AM" } else { "PM" })
}

/// `1:30:05.123456789 PM` or `13:30:05.123456789`. Seconds are omitted when
/// `None`; the fraction attaches to seconds only and trailing zeros are trimmed.
pub fn clock_text(style: ClockStyle, parts: ClockParts) -> String {
    let fraction = match parts.second {
        Some(_) if parts.nanos > 0 => {
            let digits = format!("{:09}", parts.nanos % 1_000_000_000);
            format!(".{}", digits.trim_end_matches('0'))
        }
        _ => String::new(),
    };
    let seconds = parts
        .second
        .map(|second| format!(":{second:02}{fraction}"))
        .unwrap_or_default();
    match style {
        ClockStyle::TwentyFourHour => {
            format!("{:02}:{:02}{seconds}", parts.hour, parts.minute)
        }
        ClockStyle::TwelveHour => {
            let (hour, suffix) = meridiem(parts.hour);
            format!("{hour}:{:02}{seconds} {suffix}", parts.minute)
        }
    }
}

/// Axis label: `9 AM`, `9:30 AM`, `12 AM` or `09:00`.
pub fn axis_clock_text(style: ClockStyle, hour: u8, minute: u8) -> String {
    match style {
        ClockStyle::TwentyFourHour => format!("{hour:02}:{minute:02}"),
        ClockStyle::TwelveHour => {
            let (twelve, suffix) = meridiem(hour);
            if minute == 0 {
                format!("{twelve} {suffix}")
            } else {
                format!("{twelve}:{minute:02} {suffix}")
            }
        }
    }
}

/// The clock of a local ISO string such as `2026-10-05T15:00`; `None` when
/// the shape is not `YYYY-MM-DDTHH:MM` with a valid hour and minute.
pub fn iso_local_clock_text(style: ClockStyle, iso: &str) -> Option<String> {
    let bytes = iso.as_bytes();
    if bytes.len() < 16 || bytes[10] != b'T' || bytes[13] != b':' {
        return None;
    }
    let digits = |range: std::ops::Range<usize>| -> Option<u8> {
        let part = iso.get(range)?;
        if !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let (hour, minute) = (digits(11..13)?, digits(14..16)?);
    if hour > 23 || minute > 59 {
        return None;
    }
    Some(clock_text(
        style,
        ClockParts {
            hour,
            minute,
            second: None,
            nanos: 0,
        },
    ))
}
