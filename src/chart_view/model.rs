//! The pure card model. `build_model` is total: every source status and every
//! dataset shape yields a model, and card-level problems become a visible
//! message instead of a failure.

use super::a11y::{accessible_name, age_text, freshness};
use super::format::{
    amount_text, axis_time_with, day_label, exact_text, full_label, instant_text_with,
    interval_text_with, join_unit, local_text_with, range_text_with, share_text,
    tick_text_with_unit, unit_text,
};
use super::palette::Swatch;
use super::rank::{Entry, shown_entries};
use crate::chart::config::{ChartCardConfig, ChartKind};
use crate::chart::dataset::{
    ChartDataset, MAX_VISIBLE_SERIES, MetricDescriptor, Quality, Quantity, UnknownContribution,
};
use crate::chart::decimal::ChartDecimal;
use crate::chart::facts::{
    CapacityLimit, CapacityRefusal, CardFacts, CumulativeCell, DataOrigin, DetailGrain,
    MAX_LEGEND_ENTRIES, Mismatch, MismatchSubject, Outcome, Refusal, Standing, SummaryFacts,
    reduce_card,
};
use crate::chart::geometry::{ScaleKind, TimeAxis, ValueScale, value_scale};
use crate::chart::reduce::Reduction;
use crate::chart::state::{SourceSnapshot, SourceStatus};
use crate::chart::time::{ChartZone, Interval, Timestamp};
use crate::{CardStyle, ClockStyle, PresentOptions};

pub const TABLE_HEADER: [&str; 5] = ["Interval", "Group", "Value", "Quality", "Unit"];
const RUNNING_TOTAL_HEADER: &str = "Running total";
const COMPACT_PLOT_HEIGHT: f64 = 96.0;
const COMPACT_RANKED_ROW_HEIGHT: f64 = 26.0;
/// The visible message when a running total leaves the supported range.
pub const CUMULATIVE_OVERFLOW_MESSAGE: &str = "The running total exceeds the supported range";
const MAX_READOUT_GROUPS: usize = 5;
const PLOT_HEIGHT: f64 = 120.0;
const RANKED_ROW_HEIGHT: f64 = 22.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Headline {
    pub label: String,
    pub value: String,
    pub note: Option<String>,
    /// The bare amount without wording, for the compact face; `None` is no value.
    pub amount: Option<String>,
    /// Typed marks for the compact face; derived from facts, not from text.
    pub mark: HeadlineMark,
}

/// One quality glyph and one muted temporal word, each used at most once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeadlineMark {
    pub glyph: Option<QualityGlyph>,
    pub word: Option<TemporalWord>,
}

/// `≥` before the value, or a trailing `*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityGlyph {
    AtLeast,
    Incomplete,
}

/// `so far` for an open interval; `last known` for an older gauge observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalWord {
    SoFar,
    LastKnown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegendEntry {
    pub label: String,
    pub full_label: String,
    pub swatch: Swatch,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlotPoint {
    /// Fraction of the returned range, by real time.
    pub x: f64,
    pub value: f64,
    pub quality: Quality,
    /// The line arriving at this point is dashed: the running total before it
    /// was already incomplete. Only cumulative lines set it.
    pub dashed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineSeries {
    pub label: String,
    pub swatch: Swatch,
    /// A gap in the data or between intervals starts a new segment.
    pub segments: Vec<Vec<PlotPoint>>,
    /// Range fractions of intervals a cumulative line has no value for.
    pub gaps: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarSegment {
    pub swatch: Swatch,
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    /// Index of the interval this bar stands for.
    pub index: usize,
    pub x0: f64,
    pub x1: f64,
    /// Empty when the interval has no known value.
    pub segments: Vec<BarSegment>,
    pub quality: Quality,
    pub so_far: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Named,
    Other,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RankedRow {
    pub label: String,
    pub full_label: String,
    pub swatch: Swatch,
    pub kind: RowKind,
    pub value: Option<f64>,
    pub value_text: String,
    /// Share of the known subtotal; absent for signed metrics.
    pub share: Option<String>,
    pub quality: Quality,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Axes {
    pub scale: ValueScale,
    pub y_labels: [String; 3],
    /// Fraction and text; three for compact timelines.
    pub x_labels: Vec<(f64, String)>,
    /// True when every value is zero: a labeled baseline, no trend.
    pub zero_baseline: bool,
    /// Interval centers as range fractions, by interval index.
    pub centers: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlotModel {
    Empty,
    Lines {
        series: Vec<LineSeries>,
        axes: Axes,
    },
    Bars {
        bars: Vec<Bar>,
        axes: Axes,
    },
    Ranked {
        rows: Vec<RankedRow>,
        scale: ValueScale,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartCardModel {
    card_id: String,
    kind: ChartKind,
    title: String,
    subtitle: String,
    style: CardStyle,
    plot_height: Option<u16>,
    running_total: bool,
    headline: Option<Headline>,
    badges: Vec<String>,
    banner: Option<String>,
    message: Option<String>,
    footnote: Option<String>,
    plot: PlotModel,
    legend: Vec<LegendEntry>,
    legend_overflow: usize,
    table_rows: Vec<Vec<String>>,
    readouts: Vec<String>,
    info_lines: Vec<String>,
    accessible_name: String,
}

impl ChartCardModel {
    pub fn card_id(&self) -> &str {
        &self.card_id
    }
    pub fn kind(&self) -> ChartKind {
        self.kind
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn subtitle(&self) -> &str {
        &self.subtitle
    }
    pub fn headline(&self) -> Option<&Headline> {
        self.headline.as_ref()
    }
    pub fn badges(&self) -> &[String] {
        &self.badges
    }
    pub fn accessible_name(&self) -> &str {
        &self.accessible_name
    }
    /// Header: exact interval, group, unrounded value, quality, unit.
    pub fn table_header(&self) -> [&'static str; 5] {
        TABLE_HEADER
    }
    pub fn table_rows(&self) -> &[Vec<String>] {
        &self.table_rows
    }
    pub fn info_lines(&self) -> &[String] {
        &self.info_lines
    }
    /// "Refresh failed", "Stale", "Source unavailable: <reason>", "Loading".
    pub fn banner(&self) -> Option<&str> {
        self.banner.as_deref()
    }
    /// Card-level text shown instead of or beside the plot.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }
    pub fn footnote(&self) -> Option<&str> {
        self.footnote.as_deref()
    }
    pub fn plot(&self) -> &PlotModel {
        &self.plot
    }
    /// At most five named entries; the rest are in the details table.
    pub fn legend(&self) -> &[LegendEntry] {
        &self.legend
    }
    pub fn legend_overflow(&self) -> usize {
        self.legend_overflow
    }
    pub fn x_labels(&self) -> &[(f64, String)] {
        match &self.plot {
            PlotModel::Lines { axes, .. } | PlotModel::Bars { axes, .. } => &axes.x_labels,
            _ => &[],
        }
    }
    /// Number of keyboard-selectable positions: intervals, or ranked rows.
    pub fn selection_count(&self) -> usize {
        self.readouts.len()
    }
    /// Exact interval, group, unrounded value, quality and unit for one position.
    pub fn selection_readout(&self, index: usize) -> Option<&str> {
        self.readouts.get(index).map(String::as_str)
    }
    pub fn preferred_plot_height(&self) -> f64 {
        let compact = self.style == CardStyle::Compact;
        match &self.plot {
            PlotModel::Ranked { rows, .. } => {
                let row = if compact {
                    COMPACT_RANKED_ROW_HEIGHT
                } else {
                    RANKED_ROW_HEIGHT
                };
                (rows.len() as f64 * row).max(row)
            }
            PlotModel::Empty => 0.0,
            _ if compact => self
                .plot_height
                .map_or(COMPACT_PLOT_HEIGHT, |height| f64::from(height)),
            _ => self
                .plot_height
                .map_or(PLOT_HEIGHT, |height| f64::from(height)),
        }
    }
    pub fn style(&self) -> CardStyle {
        self.style
    }
    /// Details column names; a running-total column is last when shown.
    pub fn details_header(&self) -> Vec<&'static str> {
        let mut header = TABLE_HEADER.to_vec();
        if self.running_total {
            header.push(RUNNING_TOTAL_HEADER);
        }
        header
    }
    /// The compact face value: the bare amount with at most one quality
    /// glyph, or `—` when the card has no value to show.
    pub fn face_value(&self) -> String {
        let Some(headline) = &self.headline else {
            return "—".to_string();
        };
        match (&headline.amount, headline.mark.glyph) {
            (None, _) => "—".to_string(),
            (Some(amount), Some(QualityGlyph::AtLeast)) => format!("≥ {amount}"),
            (Some(amount), Some(QualityGlyph::Incomplete)) => format!("{amount} *"),
            (Some(amount), None) => amount.clone(),
        }
    }
    /// The small muted word beside the face value.
    pub fn face_word(&self) -> Option<&'static str> {
        match self.headline.as_ref()?.mark.word? {
            TemporalWord::SoFar => Some("so far"),
            TemporalWord::LastKnown => Some("last known"),
        }
    }
    /// The complete headline in words, for the value label's accessible text.
    pub fn headline_text(&self) -> String {
        let Some(headline) = &self.headline else {
            return format!("{}: no value", self.title);
        };
        let mut text = format!("{}: {}", headline.label, headline.value);
        if let Some(note) = &headline.note {
            text.push_str(" · ");
            text.push_str(note);
        }
        text
    }
}

#[derive(Default)]
struct Built {
    headline: Option<Headline>,
    plot: Option<PlotModel>,
    legend: Vec<LegendEntry>,
    rows: Vec<Vec<String>>,
    readouts: Vec<String>,
    badges: Vec<String>,
    footnote: Option<String>,
    message: Option<String>,
    running_total: bool,
}

fn refusal(message: impl Into<String>) -> Built {
    Built {
        message: Some(message.into()),
        ..Built::default()
    }
}

fn quality_text(quality: Quality, so_far: bool) -> String {
    let text = match quality {
        Quality::Complete => "complete",
        Quality::Partial => "partial",
        Quality::Missing => "missing",
    };
    if so_far {
        format!("{text} · so far")
    } else {
        text.to_string()
    }
}

fn worst(a: Quality, b: Quality) -> Quality {
    a.max(b)
}

/// The live model of one card: `present_card` over the card's facts.
pub fn build_model(
    card: &ChartCardConfig,
    snapshot: &SourceSnapshot,
    now: Timestamp,
) -> ChartCardModel {
    build_model_with(card, snapshot, now, PresentOptions::default())
}

/// As `build_model`, with explicit presentation options.
pub fn build_model_with(
    card: &ChartCardConfig,
    snapshot: &SourceSnapshot,
    now: Timestamp,
    options: PresentOptions,
) -> ChartCardModel {
    present_card_with(&reduce_card(card, snapshot, now, DataOrigin::Live), options)
}

/// The only constructor of a card model: every string is derived from typed
/// facts and nothing is reduced or ranked here.
pub fn present_card(facts: &CardFacts) -> ChartCardModel {
    present_card_with(facts, PresentOptions::default())
}

/// `present_card` with explicit presentation options.
pub fn present_card_with(facts: &CardFacts, options: PresentOptions) -> ChartCardModel {
    let clock = options.clock;
    let snapshot = &facts.source.snapshot;
    let now = facts.source.now;
    let dataset = snapshot.dataset.as_deref();
    let metric = facts.metric.as_ref();
    let title = facts
        .intent
        .title
        .clone()
        .or_else(|| metric.map(|metric| metric.label.clone()))
        .unwrap_or_else(|| facts.intent.metric.clone());
    let banner = banner_text(facts);

    let mut built = match (dataset, metric) {
        (Some(dataset), Some(metric)) => build_dataset(facts, dataset, metric, clock),
        _ => refusal(message_of(&facts.outcome).unwrap_or_default()),
    };

    let subtitle = match (dataset, metric) {
        (Some(dataset), Some(metric)) => format!(
            "{} · {} · {}",
            metric.label,
            unit_text(&metric.unit),
            range_text_with(&dataset.range(), dataset.timezone(), clock)
        ),
        _ => String::new(),
    };
    let legend_overflow = built.legend.len().saturating_sub(MAX_LEGEND_ENTRIES);
    built.legend.truncate(MAX_LEGEND_ENTRIES);
    let reading = match (dataset, facts.summary.as_ref()) {
        (Some(dataset), Some(summary)) if metric.is_some_and(|metric| metric.sampled) => summary
            .observed
            .map(|observed| instant_text_with(observed.interval.start, dataset.timezone(), clock)),
        _ => None,
    };
    let freshness = match facts.source.standing {
        Standing::Replayed => "replayed, not live".to_string(),
        Standing::Live(status) => freshness(snapshot, status, now),
    };
    let mut access = accessible_name(
        facts.intent.kind,
        &title,
        metric.map(|metric| unit_text(&metric.unit)),
        dataset,
        reading.as_deref(),
        &freshness,
        clock,
    );
    if dataset.is_some() && metric.is_some_and(|metric| metric.estimate) {
        access.push_str(", estimated metric");
    }
    let mut info = Vec::new();
    if facts.intent.style == CardStyle::Compact {
        info.extend(compact_info(&subtitle, &built));
    }
    info.extend(info_lines(facts, dataset, clock));
    ChartCardModel {
        card_id: facts.intent.id.clone(),
        kind: facts.intent.kind,
        title,
        subtitle,
        style: facts.intent.style,
        plot_height: facts.intent.plot_height,
        running_total: built.running_total,
        headline: built.headline,
        badges: built.badges,
        banner,
        message: built.message,
        footnote: built.footnote,
        plot: built.plot.unwrap_or(PlotModel::Empty),
        legend: built.legend,
        legend_overflow,
        table_rows: built.rows,
        readouts: built.readouts,
        info_lines: info,
        accessible_name: access,
    }
}

/// What the compact face leaves out, stated once at the top of Info: the
/// caption, the headline in words, data quality, the footnote and a key to
/// the marks.
fn compact_info(subtitle: &str, built: &Built) -> Vec<String> {
    let mut lines = Vec::new();
    if !subtitle.is_empty() {
        lines.push(format!("Metric: {subtitle}"));
    }
    if let Some(headline) = &built.headline {
        let note = headline
            .note
            .as_ref()
            .map(|note| format!(" ({note})"))
            .unwrap_or_default();
        lines.push(format!("{}: {}{note}", headline.label, headline.value));
    }
    if !built.badges.is_empty() {
        lines.push(format!("Data quality: {}", built.badges.join(", ")));
    }
    if let Some(footnote) = &built.footnote {
        lines.push(format!("Note: {footnote}"));
    }
    lines.push(
        "Marks: ≥ at least, unknown amounts could add more · * known amount, incomplete · so far: includes the current interval · last known: the newest reading was not reported"
            .to_string(),
    );
    lines
}

fn banner_text(facts: &CardFacts) -> Option<String> {
    let snapshot = &facts.source.snapshot;
    match facts.source.standing {
        Standing::Replayed => Some("Replayed data · not live".to_string()),
        Standing::Live(SourceStatus::Fresh) => None,
        Standing::Live(SourceStatus::Loading) => Some("Loading".to_string()),
        Standing::Live(SourceStatus::Stale) => Some("Stale".to_string()),
        Standing::Live(SourceStatus::RefreshFailed { stale: false }) => {
            Some("Refresh failed".to_string())
        }
        Standing::Live(SourceStatus::RefreshFailed { stale: true }) => {
            Some("Refresh failed · stale".to_string())
        }
        Standing::Live(SourceStatus::Unavailable) => Some(format!(
            "Source unavailable: {}",
            snapshot
                .last_error
                .as_ref()
                .map_or("unknown reason", |error| error.kind.label())
        )),
    }
}

fn mismatch_text(mismatch: &Mismatch) -> String {
    match mismatch.subject {
        MismatchSubject::Metric => "Card mismatch: the source does not provide this metric",
        MismatchSubject::Dimension => {
            "card mismatch: the source does not provide a requested dimension"
        }
        MismatchSubject::Summary => "Card mismatch: this metric does not support that summary",
        MismatchSubject::BoundedPercent => "Card mismatch: bounded_percent needs a percent metric",
        MismatchSubject::Grouping => {
            "Card mismatch: time bars stack by one dimension; use stack_by, group_by is not supported"
        }
        MismatchSubject::Stacking => "Stacking is only available for nonnegative interval totals",
        MismatchSubject::Sampled => {
            "Card mismatch: sampled readings are instants, not interval totals; draw them as a time series"
        }
        MismatchSubject::GaugeMerge => {
            "Gauge series are never summed; group by a dimension that separates them"
        }
    }
    .to_string()
}

fn capacity_text(capacity: &CapacityRefusal) -> String {
    match capacity.limit {
        CapacityLimit::UnknownSeries => format!(
            "Too many Unknown series: {} groups with an empty value exceed the {} the plot can show; every row is in Details",
            capacity.count.unwrap_or_default(),
            capacity.maximum.unwrap_or(MAX_VISIBLE_SERIES)
        ),
        CapacityLimit::GaugeSeries => format!(
            "Too many series: {} gauge series cannot be combined; group by fewer dimensions",
            capacity.count.unwrap_or_default()
        ),
        CapacityLimit::NumericRange => "Totals exceed the supported numeric range".to_string(),
    }
}

/// The card-level text of an outcome that is not a plot; `None` for
/// `Plotted`.
fn message_of(outcome: &Outcome) -> Option<String> {
    Some(match outcome {
        Outcome::Plotted => return None,
        Outcome::NoObservations => "No observations".to_string(),
        Outcome::NoIntervals => "No intervals in this range".to_string(),
        Outcome::NoKnownValues => "No known values in this range".to_string(),
        Outcome::Refused(Refusal::CardMismatch(mismatch)) => mismatch_text(mismatch),
        Outcome::Refused(Refusal::Capacity(capacity)) => capacity_text(capacity),
        Outcome::Unavailable { source_error: None } => "Waiting for the first answer".to_string(),
        Outcome::Unavailable {
            source_error: Some(_),
        } => "No data to show".to_string(),
    })
}

/// A fixed property of the metric, shown in Info and the accessible name, not
/// as a badge on every refresh. It names no pricing basis: an estimate may be
/// a percentage, a count or a forecast, and the source says how it was made.
const ESTIMATE_CAVEAT: &str = "Estimate: a source-reported estimate, not a measurement; the source notices and the metric label give its basis";

fn info_lines(facts: &CardFacts, dataset: Option<&ChartDataset>, clock: ClockStyle) -> Vec<String> {
    let snapshot = &facts.source.snapshot;
    let now = facts.source.now;
    let info = &snapshot.info;
    let zone = dataset
        .map(|dataset| dataset.timezone().clone())
        .or_else(|| ChartZone::parse(&info.timezone).ok())
        .or_else(|| ChartZone::parse("UTC").ok());
    let when = |instant: Option<Timestamp>| match (instant, &zone) {
        (Some(instant), Some(zone)) => local_text_with(instant, zone, clock),
        _ => "never".to_string(),
    };
    let mut lines = Vec::new();
    if facts.source.standing == Standing::Replayed {
        lines.push("Origin: replayed from saved output; no command ran".to_string());
    }
    lines.extend([
        format!("Source: {}", snapshot.source_id),
        format!("Command: {}", info.executable),
        format!("Last attempt: {}", when(info.last_attempt)),
        format!(
            "Last success: {}{}",
            when(info.last_success),
            info.last_success
                .map(|success| format!(" ({})", age_text(now.as_second() - success.as_second())))
                .unwrap_or_default()
        ),
    ]);
    lines.push(if info.retry_suspended {
        "Next retry: suspended until settings change or a retry is requested".to_string()
    } else {
        match info.next_retry {
            Some(retry) => format!("Next retry: {}", when(Some(retry))),
            None => "Next retry: not scheduled".to_string(),
        }
    });
    lines.push(match info.latency_ms {
        Some(ms) => format!("Latency: {ms} ms"),
        None => "Latency: unknown".to_string(),
    });
    lines.push(format!("Request revision: {}", info.revision));
    lines.push(format!("Stale after: {} s", info.stale_after_seconds));
    if let (Some(window), Some(zone)) = (&info.request_window, &zone) {
        lines.push(format!(
            "Requested window: {}",
            interval_text_with(window, zone, clock)
        ));
    }
    if dataset.is_some() && facts.metric.as_ref().is_some_and(|metric| metric.estimate) {
        lines.push(ESTIMATE_CAVEAT.to_string());
    }
    if let Some(dataset) = dataset {
        lines.push(format!(
            "Returned range: {}",
            interval_text_with(&dataset.range(), dataset.timezone(), clock)
        ));
        lines.push(format!("Time zone: {}", dataset.timezone().name()));
        lines.push(format!(
            "Answer generated: {}",
            local_text_with(dataset.generated_at(), dataset.timezone(), clock)
        ));
        lines.push(match dataset.observed_through() {
            Some(through) => format!(
                "Collected through: {}",
                local_text_with(through, dataset.timezone(), clock)
            ),
            None => "Collected through: unknown".to_string(),
        });
        lines.push(match dataset.revision() {
            Some(revision) => format!("Source revision: {revision}"),
            None => "Source revision: none".to_string(),
        });
        for notice in dataset.notices() {
            lines.push(format!("Notice: {notice}"));
        }
    }
    if let Some(error) = &snapshot.last_error {
        lines.push(format!("Last error: {error}"));
    }
    if let Some(excerpt) = &snapshot.stderr_excerpt {
        lines.push(format!("Diagnostics: {excerpt}"));
    }
    lines
}

/// An interval total is "so far" while its interval is still open; a sampled
/// reading is an instant and never is.
fn so_far(dataset: &ChartDataset, metric: &MetricDescriptor, interval: &Interval) -> bool {
    !metric.sampled && interval.end > dataset.request_window().end
}

fn scale_kind(bounded_percent: bool, negative: bool) -> ScaleKind {
    if bounded_percent {
        ScaleKind::Percent0To100
    } else if negative {
        ScaleKind::Signed
    } else {
        ScaleKind::Nonnegative
    }
}

fn is_signed(facts: &CardFacts) -> bool {
    facts.groups.as_ref().is_some_and(|groups| groups.signed)
}

fn build_dataset(
    facts: &CardFacts,
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    clock: ClockStyle,
) -> Built {
    match facts.outcome {
        Outcome::Plotted | Outcome::NoKnownValues => match facts.intent.kind {
            ChartKind::TimeSeries => build_lines(facts, dataset, metric, clock),
            ChartKind::TimeBars => build_bars(facts, dataset, metric, clock),
            ChartKind::RankedBars => build_ranked(facts, dataset, metric, clock),
        },
        _ => Built {
            message: message_of(&facts.outcome),
            rows: table_rows(facts, dataset, metric, clock),
            ..Built::default()
        },
    }
}

/// The running total through one Details row's interval, exact; a row with
/// no cumulative cell (an overflowed interval) has no value.
fn running_total_text(
    facts: &CardFacts,
    dataset: &ChartDataset,
    row: &crate::chart::facts::DetailRow,
) -> String {
    let index = dataset
        .intervals()
        .iter()
        .position(|interval| *interval == row.interval);
    facts
        .rows
        .iter()
        .find(|candidate| candidate.group.as_ref() == Some(&row.group))
        .and_then(|candidate| candidate.cumulative.as_ref())
        .zip(index)
        .and_then(|(cumulative, index)| cumulative[index].known_subtotal.as_ref())
        .map_or_else(|| "no value".to_string(), exact_text)
}

/// The Details table as the GUI shows it: time cards group-major, ranked
/// cards in value order.
fn table_rows(
    facts: &CardFacts,
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    clock: ClockStyle,
) -> Vec<Vec<String>> {
    let zone = dataset.timezone();
    let when = |interval: &Interval, sampled: bool| {
        if sampled {
            instant_text_with(interval.start, zone, clock)
        } else {
            interval_text_with(interval, zone, clock)
        }
    };
    let value_text =
        |value: Option<&ChartDecimal>| value.map_or_else(|| "no value".to_string(), exact_text);
    match facts.details.grain {
        None => Vec::new(),
        Some(DetailGrain::IntervalGroup) => {
            let accumulate =
                facts.intent.accumulate && facts.rows.iter().all(|row| row.cumulative.is_some());
            let mut ordered: Vec<_> = facts.details.rows.iter().collect();
            ordered.sort_by(|a, b| a.group.cmp(&b.group));
            ordered
                .into_iter()
                .map(|row| {
                    let mut cells = vec![
                        when(&row.interval, row.sampled),
                        full_label(&row.group),
                        value_text(row.known_subtotal.as_ref()),
                        quality_text(row.quality, so_far(dataset, metric, &row.interval)),
                        unit_text(&row.unit).to_string(),
                    ];
                    if accumulate {
                        cells.push(running_total_text(facts, dataset, row));
                    }
                    cells
                })
                .collect()
        }
        Some(DetailGrain::Group) => {
            let open = facts
                .intervals
                .as_ref()
                .is_some_and(|intervals| intervals.open_right_edge);
            let sum = facts.intent.summary == Some(Reduction::Sum);
            facts
                .details
                .rows
                .iter()
                .map(|row| {
                    let mut quality = quality_text(row.quality, sum && open);
                    if row.last_known {
                        quality.push_str(" · last known");
                    }
                    vec![
                        when(&row.interval, row.sampled),
                        full_label(&row.group),
                        value_text(row.known_subtotal.as_ref()),
                        quality,
                        unit_text(&row.unit).to_string(),
                    ]
                })
                .collect()
        }
    }
}

/// The one place a card says its newest interval is still open.
const OPEN_INTERVAL_NOTE: &str = "includes the current interval · so far";

fn sum_headline(
    known: Option<&ChartDecimal>,
    quality: Quality,
    metric: &MetricDescriptor,
    note: Option<String>,
) -> Headline {
    // The open-interval note is passed exactly when the newest interval is open.
    let word = note.is_some().then_some(TemporalWord::SoFar);
    if quality == Quality::Complete && known.is_some() {
        return Headline {
            label: "Total".to_string(),
            value: known.map_or_else(String::new, |known| amount_text(known, &metric.unit)),
            note,
            amount: known.map(|known| amount_text(known, &metric.unit)),
            mark: HeadlineMark { glyph: None, word },
        };
    }
    let glyph = known.map(|_| {
        if metric.unknown_contribution == UnknownContribution::Nonnegative {
            QualityGlyph::AtLeast
        } else {
            QualityGlyph::Incomplete
        }
    });
    let value = match known {
        Some(known) if metric.unknown_contribution == UnknownContribution::Nonnegative => {
            format!("At least {}", amount_text(known, &metric.unit))
        }
        Some(known) => amount_text(known, &metric.unit),
        None => "No known amount".to_string(),
    };
    Headline {
        label: "Known amount · incomplete".to_string(),
        value,
        note,
        amount: known.map(|known| amount_text(known, &metric.unit)),
        mark: HeadlineMark { glyph, word },
    }
}

fn gauge_headline(
    summary: &SummaryFacts,
    zone: &ChartZone,
    metric: &MetricDescriptor,
    clock: ClockStyle,
) -> Headline {
    let Some((value, observed)) = summary.exact.as_ref().zip(summary.observed) else {
        return Headline {
            label: if metric.sampled {
                "Last observed"
            } else {
                "Latest"
            }
            .to_string(),
            value: "No known value".to_string(),
            note: None,
            amount: None,
            mark: HeadlineMark::default(),
        };
    };
    let incomplete = summary.quality != Quality::Complete;
    if metric.sampled {
        let mut label = "Last observed".to_string();
        if incomplete {
            label.push_str(" · incomplete");
        }
        let mut note = format!(
            "as of {}",
            instant_text_with(observed.interval.start, zone, clock)
        );
        if summary.newest_is_null {
            note.push_str(" · newest reading was not reported");
        }
        return Headline {
            label,
            value: amount_text(value, &metric.unit),
            note: Some(note),
            amount: Some(amount_text(value, &metric.unit)),
            mark: HeadlineMark {
                glyph: incomplete.then_some(QualityGlyph::Incomplete),
                word: summary.newest_is_null.then_some(TemporalWord::LastKnown),
            },
        };
    }
    let mut label = if observed.is_latest {
        "Latest"
    } else {
        "Last known"
    }
    .to_string();
    if incomplete {
        label.push_str(" · incomplete");
    }
    Headline {
        label,
        value: amount_text(value, &metric.unit),
        note: (!observed.is_latest).then(|| {
            format!(
                "observed {}",
                interval_text_with(&observed.interval, zone, clock)
            )
        }),
        amount: Some(amount_text(value, &metric.unit)),
        mark: HeadlineMark {
            glyph: incomplete.then_some(QualityGlyph::Incomplete),
            word: (!observed.is_latest).then_some(TemporalWord::LastKnown),
        },
    }
}

/// Header for time charts: the sum over all groups, or the single gauge's
/// last reading.
fn time_headline(
    facts: &CardFacts,
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    clock: ClockStyle,
) -> Option<Headline> {
    let groups = facts.groups.as_ref()?;
    if metric.quantity == Quantity::Gauge {
        if groups.total != 1 {
            return Some(Headline {
                label: "Series".to_string(),
                value: format!("{} series", groups.total),
                note: None,
                amount: Some(format!("{} series", groups.total)),
                mark: HeadlineMark::default(),
            });
        }
        return facts
            .summary
            .as_ref()
            .map(|summary| gauge_headline(summary, dataset.timezone(), metric, clock));
    }
    let summary = facts.summary.as_ref()?;
    Some(sum_headline(
        summary.known_subtotal.as_ref(),
        summary.quality,
        metric,
        summary
            .includes_open_interval
            .then(|| OPEN_INTERVAL_NOTE.to_string()),
    ))
}

fn legend_of(entries: &[Entry]) -> Vec<LegendEntry> {
    if entries.len() == 1 && entries[0].key.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .map(|entry| LegendEntry {
            label: entry.label.clone(),
            full_label: entry.full_label.clone(),
            swatch: entry.swatch,
        })
        .collect()
}

fn badges_for(facts: &CardFacts) -> Vec<String> {
    let mut badges = Vec::new();
    if facts
        .intervals
        .as_ref()
        .is_some_and(|intervals| intervals.partial + intervals.missing > 0)
    {
        badges.push("incomplete".to_string());
    }
    badges
}

/// Where an interval's reading sits on the axis: the center of an interval
/// total, the start instant of a sampled reading.
fn position(axis: &TimeAxis, metric: &MetricDescriptor, interval: &Interval) -> f64 {
    if metric.sampled {
        axis.fraction(interval.start)
    } else {
        axis.center(interval)
    }
}

fn axes_for(
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    scale: ValueScale,
    values: &[f64],
    x_labels: Vec<(f64, String)>,
) -> Axes {
    let axis = TimeAxis::new(dataset.range());
    Axes {
        scale,
        y_labels: scale
            .ticks()
            .map(|tick| tick_text_with_unit(tick, &metric.unit)),
        x_labels,
        zero_baseline: values.iter().all(|value| *value == 0.0),
        centers: dataset
            .intervals()
            .iter()
            .map(|interval| position(&axis, metric, interval))
            .collect(),
    }
}

fn line_x_labels(dataset: &ChartDataset, clock: ClockStyle) -> Vec<(f64, String)> {
    let range = dataset.range();
    let span = range.seconds();
    let middle = Timestamp::from_second(range.start.as_second() + span / 2).unwrap_or(range.start);
    [(0.0, range.start), (0.5, middle), (1.0, range.end)]
        .into_iter()
        .map(|(x, instant)| (x, axis_time_with(instant, dataset.timezone(), span, clock)))
        .collect()
}

fn selection_readouts(
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    shown: &[Entry],
    clock: ClockStyle,
) -> Vec<String> {
    dataset
        .intervals()
        .iter()
        .enumerate()
        .map(|(index, interval)| {
            let when = if metric.sampled {
                instant_text_with(interval.start, dataset.timezone(), clock)
            } else {
                interval_text_with(interval, dataset.timezone(), clock)
            };
            let mut parts = vec![when];
            for entry in shown.iter().take(MAX_READOUT_GROUPS) {
                let cell = &entry.cells[index];
                let value = cell.value.as_ref().map_or_else(
                    || "no value".to_string(),
                    |value| join_unit(&exact_text(value), &metric.unit),
                );
                let group = if entry.key.is_empty() && shown.len() == 1 {
                    String::new()
                } else {
                    format!("{}: ", entry.full_label)
                };
                parts.push(format!(
                    "{group}{value} · {}",
                    quality_text(cell.quality, so_far(dataset, metric, interval))
                ));
            }
            if shown.len() > MAX_READOUT_GROUPS {
                parts.push(format!(
                    "+{} more in Details",
                    shown.len() - MAX_READOUT_GROUPS
                ));
            }
            parts.join(" · ")
        })
        .collect()
}

/// The instant a cumulative point sits at: the end of its interval, or for
/// the open interval the collected-through instant, else now, clamped into the
/// interval and never in the future.
fn cumulative_instant(
    dataset: &ChartDataset,
    interval: &Interval,
    open: bool,
    now: Timestamp,
) -> Timestamp {
    if !open {
        return interval.end;
    }
    let at = dataset.observed_through().unwrap_or(now).min(now);
    at.max(interval.start).min(interval.end)
}

struct CumulativeLine {
    segments: Vec<Vec<PlotPoint>>,
    gaps: Vec<f64>,
    /// Interval index to the point instant of its running total.
    instants: Vec<Option<Timestamp>>,
}

/// The running-total line of one series from the facts' cumulative cells; no
/// arithmetic, only geometry. A missing cell has no point and a gap marker, a
/// time hole only ends and restarts the line, and the line from a partial or
/// missing prefix onward is dashed.
fn cumulative_line(
    entry: &Entry,
    cumulative: &[CumulativeCell],
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    axis: &TimeAxis,
    now: Timestamp,
    values: &mut Vec<f64>,
) -> CumulativeLine {
    let intervals = dataset.intervals();
    let mut line = CumulativeLine {
        segments: Vec::new(),
        gaps: Vec::new(),
        instants: vec![None; intervals.len()],
    };
    let mut started = false;
    let mut joined = false;
    let mut after_missing = false;
    let mut last = 0.0;
    for (index, (cell, total)) in entry.cells.iter().zip(cumulative).enumerate() {
        let interval = &intervals[index];
        let Some(value) = cell.value.as_ref().and(total.known_subtotal.as_ref()) else {
            if cell.value.is_some() {
                break;
            }
            if started {
                line.gaps.push(position(axis, metric, interval));
            }
            joined = false;
            after_missing = true;
            continue;
        };
        let value = value.to_f64();
        let arrives_dashed = index > 0 && cumulative[index - 1].quality != Quality::Complete;
        let touching = index > 0 && intervals[index - 1].end == interval.start;
        if !(joined && touching) {
            line.segments.push(Vec::new());
            if index == 0 {
                values.push(0.0);
                line.segments.last_mut().expect("segment").push(PlotPoint {
                    x: axis.fraction(interval.start),
                    value: 0.0,
                    quality: Quality::Complete,
                    dashed: false,
                });
            } else if started && !after_missing {
                values.push(last);
                line.segments.last_mut().expect("segment").push(PlotPoint {
                    x: axis.fraction(interval.start),
                    value: last,
                    quality: Quality::Complete,
                    dashed: false,
                });
            }
        }
        let at = cumulative_instant(dataset, interval, total.open, now);
        line.instants[index] = Some(at);
        values.push(value);
        let has_prior = line
            .segments
            .last()
            .is_some_and(|segment| !segment.is_empty());
        line.segments.last_mut().expect("segment").push(PlotPoint {
            x: axis.fraction(at),
            value,
            quality: cell.quality,
            dashed: arrives_dashed && has_prior,
        });
        started = true;
        joined = true;
        after_missing = false;
        last = value;
    }
    line
}

fn build_lines(
    facts: &CardFacts,
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    clock: ClockStyle,
) -> Built {
    let shown = shown_entries(facts);
    let headline = time_headline(facts, dataset, metric, clock);
    let axis = TimeAxis::new(dataset.range());
    let intervals = dataset.intervals();
    let now = facts.source.now;
    let accumulate =
        facts.intent.accumulate && shown.iter().all(|entry| entry.cumulative.is_some());
    let mut values = Vec::new();
    let mut instants: Vec<Vec<Option<Timestamp>>> = Vec::new();
    let series: Vec<LineSeries> = shown
        .iter()
        .map(|entry| {
            if let (true, Some(cumulative)) = (accumulate, entry.cumulative.as_ref()) {
                let line =
                    cumulative_line(entry, cumulative, dataset, metric, &axis, now, &mut values);
                instants.push(line.instants);
                return LineSeries {
                    label: entry.label.clone(),
                    swatch: entry.swatch,
                    segments: line.segments,
                    gaps: line.gaps,
                };
            }
            let mut segments: Vec<Vec<PlotPoint>> = Vec::new();
            let mut open = false;
            for (index, cell) in entry.cells.iter().enumerate() {
                // Interval totals join only across touching intervals; sampled
                // readings join unless the answer declares a break.
                let connected = index > 0
                    && if metric.sampled {
                        !entry.breaks.contains(&index)
                    } else {
                        intervals[index - 1].end == intervals[index].start
                    };
                match &cell.value {
                    Some(value) => {
                        let value = value.to_f64();
                        values.push(value);
                        if !(open && connected) {
                            segments.push(Vec::new());
                        }
                        segments
                            .last_mut()
                            .expect("segment exists")
                            .push(PlotPoint {
                                x: position(&axis, metric, &intervals[index]),
                                value,
                                quality: cell.quality,
                                dashed: false,
                            });
                        open = true;
                    }
                    None => open = false,
                }
            }
            LineSeries {
                label: entry.label.clone(),
                swatch: entry.swatch,
                segments,
                gaps: Vec::new(),
            }
        })
        .collect();
    let kind = scale_kind(facts.intent.bounded_percent, is_signed(facts));
    let rows = table_rows(facts, dataset, metric, clock);
    let running_total = accumulate && facts.details.grain == Some(DetailGrain::IntervalGroup);
    let overflow = accumulate
        .then_some(facts.cumulative_overflow)
        .flatten()
        .map(|_| CUMULATIVE_OVERFLOW_MESSAGE.to_string());
    let Some(scale) = value_scale(&values, kind) else {
        return Built {
            headline,
            message: overflow.or_else(|| message_of(&Outcome::NoKnownValues)),
            rows,
            badges: badges_for(facts),
            running_total,
            ..Built::default()
        };
    };
    let axes = axes_for(
        dataset,
        metric,
        scale,
        &values,
        line_x_labels(dataset, clock),
    );
    let readouts = if accumulate {
        cumulative_readouts(dataset, metric, &shown, &instants, clock)
    } else {
        selection_readouts(dataset, metric, &shown, clock)
    };
    Built {
        headline,
        plot: Some(PlotModel::Lines { series, axes }),
        legend: legend_of(&shown),
        rows,
        readouts,
        badges: badges_for(facts),
        footnote: None,
        message: overflow,
        running_total,
    }
}

/// `Through 3:00 PM · $412 · this interval $18`, one clause per shown series.
fn cumulative_readouts(
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    shown: &[Entry],
    instants: &[Vec<Option<Timestamp>>],
    clock: ClockStyle,
) -> Vec<String> {
    let zone = dataset.timezone();
    let short_range = dataset.range().seconds() <= 2 * 86_400;
    dataset
        .intervals()
        .iter()
        .enumerate()
        .map(|(index, interval)| {
            let at = instants
                .iter()
                .find_map(|series| series[index])
                .unwrap_or(interval.end);
            let through = if short_range {
                let local = zone.local(at);
                crate::clock::clock_text(
                    clock,
                    crate::clock::ClockParts {
                        hour: local.hour as u8,
                        minute: local.minute as u8,
                        second: None,
                        nanos: 0,
                    },
                )
            } else {
                instant_text_with(at, zone, clock)
            };
            let mut parts = vec![format!("Through {through}")];
            for (entry, series) in shown.iter().zip(instants).take(MAX_READOUT_GROUPS) {
                let cell = &entry.cells[index];
                let group = if entry.key.is_empty() && shown.len() == 1 {
                    String::new()
                } else {
                    format!("{}: ", entry.full_label)
                };
                let total = entry
                    .cumulative
                    .as_ref()
                    .and_then(|cumulative| cumulative[index].known_subtotal.as_ref())
                    .filter(|_| series[index].is_some())
                    .map_or_else(
                        || "no value".to_string(),
                        |value| amount_text(value, &metric.unit),
                    );
                let this = cell.value.as_ref().map_or_else(
                    || "no value".to_string(),
                    |value| amount_text(value, &metric.unit),
                );
                parts.push(format!(
                    "{group}{total} · this interval {this} · {}",
                    quality_text(cell.quality, so_far(dataset, metric, interval))
                ));
            }
            if shown.len() > MAX_READOUT_GROUPS {
                parts.push(format!(
                    "+{} more in Details",
                    shown.len() - MAX_READOUT_GROUPS
                ));
            }
            parts.join(" · ")
        })
        .collect()
}

fn bar_x_labels(dataset: &ChartDataset, bars: &[Bar], clock: ClockStyle) -> Vec<(f64, String)> {
    let intervals = dataset.intervals();
    let zone = dataset.timezone();
    let daily = intervals
        .iter()
        .all(|interval| interval.seconds() >= 20 * 3_600);
    let picks: Vec<usize> = if intervals.len() <= 3 {
        (0..intervals.len()).collect()
    } else {
        vec![0, intervals.len() / 2, intervals.len() - 1]
    };
    picks
        .into_iter()
        .map(|index| {
            let interval = &intervals[index];
            let mut label = if daily {
                day_label(interval.start, zone)
            } else {
                axis_time_with(interval.start, zone, dataset.range().seconds(), clock)
            };
            if bars[index].so_far {
                label.push('*');
            }
            (((bars[index].x0 + bars[index].x1) / 2.0), label)
        })
        .collect()
}

fn build_bars(
    facts: &CardFacts,
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    clock: ClockStyle,
) -> Built {
    let stacked = facts.intent.stack_by.is_some();
    let shown = shown_entries(facts);
    let headline = time_headline(facts, dataset, metric, clock);
    let axis = TimeAxis::new(dataset.range());
    let mut totals = Vec::new();
    let bars: Vec<Bar> = dataset
        .intervals()
        .iter()
        .enumerate()
        .map(|(index, interval)| {
            let (x0, x1) = axis.span(interval);
            let mut segments = Vec::new();
            let mut quality = Quality::Complete;
            let mut level = 0.0;
            let mut any = false;
            for entry in &shown {
                let cell = &entry.cells[index];
                quality = worst(quality, cell.quality);
                let Some(value) = cell.value.as_ref().map(|value| value.to_f64()) else {
                    continue;
                };
                any = true;
                if !stacked {
                    segments.push(BarSegment {
                        swatch: entry.swatch,
                        low: 0.0,
                        high: value,
                    });
                    totals.push(value);
                } else {
                    segments.push(BarSegment {
                        swatch: entry.swatch,
                        low: level,
                        high: level + value,
                    });
                    level += value;
                }
            }
            if stacked && any {
                totals.push(level);
            }
            if !any {
                segments.clear();
            }
            Bar {
                index,
                x0,
                x1,
                segments,
                quality,
                so_far: so_far(dataset, metric, interval),
            }
        })
        .collect();
    let kind = scale_kind(facts.intent.bounded_percent, is_signed(facts));
    let rows = table_rows(facts, dataset, metric, clock);
    let Some(scale) = value_scale(&totals, kind) else {
        return Built {
            headline,
            message: message_of(&Outcome::NoKnownValues),
            rows,
            badges: badges_for(facts),
            ..Built::default()
        };
    };
    let x_labels = bar_x_labels(dataset, &bars, clock);
    let axes = axes_for(dataset, metric, scale, &totals, x_labels);
    Built {
        headline,
        plot: Some(PlotModel::Bars { bars, axes }),
        legend: if stacked {
            legend_of(&shown)
        } else {
            Vec::new()
        },
        rows,
        readouts: selection_readouts(dataset, metric, &shown, clock),
        badges: badges_for(facts),
        footnote: None,
        message: None,
        running_total: false,
    }
}

fn is_stale_observation(entry: &Entry) -> bool {
    matches!(entry.observed, Some((_, false)))
}

fn build_ranked(
    facts: &CardFacts,
    dataset: &ChartDataset,
    metric: &MetricDescriptor,
    clock: ClockStyle,
) -> Built {
    let shown = shown_entries(facts);
    let summary = facts.intent.summary.unwrap_or(Reduction::Sum);
    let negative = is_signed(facts);
    let subtotal = facts.summary.as_ref();
    let share_base = (!negative && summary == Reduction::Sum)
        .then(|| {
            subtotal
                .and_then(|subtotal| subtotal.known_subtotal.as_ref())
                .map(|known| known.to_f64())
        })
        .flatten()
        .filter(|base| *base > 0.0);
    let current = facts
        .intervals
        .as_ref()
        .is_some_and(|intervals| intervals.open_right_edge);
    let zone = dataset.timezone();
    let rows: Vec<RankedRow> = shown
        .iter()
        .map(|entry| RankedRow {
            label: entry.label.clone(),
            full_label: entry.full_label.clone(),
            swatch: entry.swatch,
            kind: entry.kind,
            value: entry.value.as_ref().map(|value| value.to_f64()),
            value_text: match &entry.value {
                Some(value) => format!(
                    "{}{}{}",
                    amount_text(value, &metric.unit),
                    if entry.quality == Quality::Complete {
                        ""
                    } else {
                        "*"
                    },
                    if is_stale_observation(entry) {
                        " · last known"
                    } else {
                        ""
                    }
                ),
                None => "no known value".to_string(),
            },
            share: share_base.and_then(|base| {
                entry
                    .value
                    .as_ref()
                    .map(|value| share_text(value.to_f64() / base))
            }),
            quality: entry.quality,
        })
        .collect();
    let values: Vec<f64> = rows.iter().filter_map(|row| row.value).collect();
    let kind = scale_kind(facts.intent.bounded_percent, negative);
    let table = table_rows(facts, dataset, metric, clock);
    let readouts = rows
        .iter()
        .zip(&shown)
        .map(|(row, entry)| {
            let value = entry.value.as_ref().map_or_else(
                || "no known value".to_string(),
                |value| join_unit(&exact_text(value), &metric.unit),
            );
            let share = row
                .share
                .as_ref()
                .map(|share| format!(" · {share} of known subtotal"))
                .unwrap_or_default();
            format!(
                "{}: {value} · {}{}{share}",
                entry.full_label,
                quality_text(entry.quality, false),
                match entry.observed {
                    Some((index, false)) => format!(
                        " · last known, observed {}",
                        if metric.sampled {
                            instant_text_with(dataset.intervals()[index].start, zone, clock)
                        } else {
                            interval_text_with(&dataset.intervals()[index], zone, clock)
                        }
                    ),
                    _ => String::new(),
                }
            )
        })
        .collect();
    let headline = subtotal.map(|subtotal| {
        let mut headline = sum_headline(
            subtotal.known_subtotal.as_ref(),
            subtotal.quality,
            metric,
            (current && summary == Reduction::Sum).then(|| OPEN_INTERVAL_NOTE.to_string()),
        );
        if headline.label == "Total" {
            headline.label = "Known subtotal".to_string();
        }
        headline
    });
    let mut notes = Vec::new();
    if rows.iter().any(|row| row.quality != Quality::Complete) {
        notes.push("* incomplete: known amount only");
    }
    if share_base.is_some() {
        notes.push("shares use known amounts, not unknown remainders");
    }
    let footnote = (!notes.is_empty()).then(|| notes.join(" · "));
    let Some(scale) = value_scale(&values, kind) else {
        return Built {
            headline,
            message: message_of(&Outcome::NoKnownValues),
            rows: table,
            ..Built::default()
        };
    };
    Built {
        headline,
        plot: Some(PlotModel::Ranked { rows, scale }),
        legend: Vec::new(),
        rows: table,
        readouts,
        badges: badges_for(facts),
        footnote,
        message: None,
        running_total: false,
    }
}
