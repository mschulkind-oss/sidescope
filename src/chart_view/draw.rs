//! Display-free Cairo drawing and hit testing. Incomplete data carries
//! non-color cues (hatching, hollow markers, dashed outlines, footnote
//! asterisks) so nothing depends on color alone.

use super::model::{Axes, Bar, ChartCardModel, LineSeries, PlotModel, RankedRow, RowKind};
use super::palette::ChartPalette;
use crate::CardStyle;
use crate::chart::dataset::Quality;
use crate::theme::Color;
use gtk::cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};

const LEFT: f64 = 34.0;
const MAX_LEFT: f64 = 56.0;
const RIGHT: f64 = 6.0;
const MAX_MARKED_POINTS: usize = 48;
const MIN_LABEL_GAP: f64 = 6.0;

/// Drawing measures derived from the card style alone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotStyle {
    pub font_size: f64,
    pub top: f64,
    pub bottom: f64,
    pub ranked_row: f64,
    pub ranked_row_limit: f64,
    /// The selection readout is drawn in the top margin.
    pub readout_in_plot: bool,
}

impl PlotStyle {
    pub const FULL: PlotStyle = PlotStyle {
        font_size: 10.0,
        top: 6.0,
        bottom: 18.0,
        ranked_row: 22.0,
        ranked_row_limit: 28.0,
        readout_in_plot: false,
    };
    pub const COMPACT: PlotStyle = PlotStyle {
        font_size: 12.0,
        top: 20.0,
        bottom: 22.0,
        ranked_row: 26.0,
        ranked_row_limit: 32.0,
        readout_in_plot: true,
    };
    pub fn of(style: CardStyle) -> PlotStyle {
        match style {
            CardStyle::Full => PlotStyle::FULL,
            CardStyle::Compact => PlotStyle::COMPACT,
        }
    }
}

/// One axis label's rectangle in widget pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// A drawing context on a scratch surface, for measuring text only.
fn measuring(font: &str, size: f64) -> Option<Context> {
    let surface = ImageSurface::create(Format::ARgb32, 1, 1).ok()?;
    let cr = Context::new(&surface).ok()?;
    cr.select_font_face(font, FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(size);
    Some(cr)
}

fn paint(cr: &Context, color: Color, alpha: f64) {
    cr.set_source_rgba(color.0, color.1, color.2, color.3 * alpha);
}

fn text_width(cr: &Context, text: &str) -> f64 {
    cr.text_extents(text)
        .map_or(0.0, |extents| extents.x_advance())
}

fn ellipsize(cr: &Context, text: &str, max: f64) -> String {
    if text_width(cr, text) <= max {
        return text.to_string();
    }
    let mut kept: String = text.to_string();
    while !kept.is_empty() && text_width(cr, &format!("{kept}…")) > max {
        kept.pop();
    }
    format!("{kept}…")
}

fn show(cr: &Context, text: &str, x: f64, y: f64) {
    cr.move_to(x, y);
    let _ = cr.show_text(text);
}

/// Diagonal hatch over a rectangle in a contrasting color.
fn hatch(cr: &Context, x: f64, y: f64, w: f64, h: f64, color: Color) {
    let _ = cr.save();
    cr.rectangle(x, y, w, h);
    cr.clip();
    paint(cr, color, 0.9);
    cr.set_line_width(1.0);
    let mut offset = -h;
    while offset < w {
        cr.move_to(x + offset, y + h);
        cr.line_to(x + offset + h, y);
        offset += 4.0;
    }
    let _ = cr.stroke();
    let _ = cr.restore();
}

fn marked(quality: Quality) -> bool {
    quality != Quality::Complete
}

struct Frame {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Frame {
    /// The left margin is the widest value-tick label, clamped to 56 px and
    /// never narrower than the full style's 34 px.
    fn of(model: &ChartCardModel, font: &str, width: f64, height: f64) -> Frame {
        let style = PlotStyle::of(model.style());
        let widest = match (model.plot(), measuring(font, style.font_size)) {
            (PlotModel::Lines { axes, .. } | PlotModel::Bars { axes, .. }, Some(cr)) => axes
                .y_labels
                .iter()
                .map(|label| text_width(&cr, label))
                .fold(0.0, f64::max),
            _ => 0.0,
        };
        let left = (widest + 8.0).clamp(LEFT, MAX_LEFT);
        Frame {
            x: left,
            y: style.top,
            w: (width - left - RIGHT).max(1.0),
            h: (height - style.top - style.bottom).max(1.0),
        }
    }
    fn px(&self, fraction: f64) -> f64 {
        self.x + fraction * self.w
    }
    fn py(&self, axes_scale: &crate::chart::geometry::ValueScale, value: f64) -> f64 {
        self.y + self.h * (1.0 - axes_scale.fraction(value))
    }
}

fn draw_axes(
    cr: &Context,
    axes: &Axes,
    palette: &ChartPalette,
    frame: &Frame,
    width: f64,
    height: f64,
) {
    cr.set_line_width(0.8);
    for (tick, label) in axes.scale.ticks().iter().zip(&axes.y_labels) {
        let y = frame.py(&axes.scale, *tick);
        paint(cr, palette.grid, 1.0);
        cr.move_to(frame.x, y);
        cr.line_to(frame.x + frame.w, y);
        let _ = cr.stroke();
        paint(cr, palette.muted, 1.0);
        let label_width = text_width(cr, label);
        show(cr, label, frame.x - 4.0 - label_width, y + 3.5);
    }
    if axes.scale.min <= 0.0 && axes.scale.max >= 0.0 {
        let y = frame.py(&axes.scale, 0.0);
        paint(cr, palette.baseline, 1.0);
        cr.set_line_width(1.2);
        cr.move_to(frame.x, y);
        cr.line_to(frame.x + frame.w, y);
        let _ = cr.stroke();
    }
    paint(cr, palette.muted, 1.0);
    let _ = width;
    for (label, placed) in thinned_labels(cr, axes, frame, height) {
        show(cr, label, placed.x, height - 4.0);
    }
}

/// X labels kept so neighbors are at least 6 px apart, each inside the plot;
/// the first and last labels are preferred over the ones between.
fn thinned_labels<'a>(
    cr: &Context,
    axes: &'a Axes,
    frame: &Frame,
    height: f64,
) -> Vec<(&'a str, LabelBox)> {
    let size = cr.font_extents().map_or(10.0, |extents| extents.height());
    let placed: Vec<(&str, LabelBox)> = axes
        .x_labels
        .iter()
        .map(|(fraction, label)| {
            let w = text_width(cr, label);
            let x = (frame.px(*fraction) - w / 2.0)
                .clamp(frame.x, (frame.x + frame.w - w).max(frame.x));
            (
                label.as_str(),
                LabelBox {
                    x,
                    y: height - 4.0 - size,
                    w,
                    h: size,
                },
            )
        })
        .collect();
    let mut kept: Vec<(&str, LabelBox)> = Vec::new();
    let last = placed.len().saturating_sub(1);
    for (index, item) in placed.iter().enumerate() {
        let clear = kept
            .last()
            .is_none_or(|(_, previous)| item.1.x >= previous.x + previous.w + MIN_LABEL_GAP);
        if index == last && !clear {
            while kept.len() > 1
                && kept
                    .last()
                    .is_some_and(|(_, previous)| item.1.x < previous.x + previous.w + MIN_LABEL_GAP)
            {
                kept.pop();
            }
            let fits = kept
                .last()
                .is_none_or(|(_, previous)| item.1.x >= previous.x + previous.w + MIN_LABEL_GAP);
            if fits {
                kept.push(*item);
            }
        } else if clear {
            kept.push(*item);
        }
    }
    kept
}

/// The rectangles of the time-axis labels as drawn at `width` pixels, after
/// thinning; public so tests can check overlap and bounds.
pub fn axis_label_layout(
    model: &ChartCardModel,
    palette: &ChartPalette,
    width: f64,
    height: f64,
) -> Vec<LabelBox> {
    let style = PlotStyle::of(model.style());
    let Some(cr) = measuring(&palette.font, style.font_size) else {
        return Vec::new();
    };
    match model.plot() {
        PlotModel::Lines { axes, .. } | PlotModel::Bars { axes, .. } => {
            let frame = Frame::of(model, &palette.font, width, height);
            thinned_labels(&cr, axes, &frame, height)
                .into_iter()
                .map(|(_, placed)| placed)
                .collect()
        }
        _ => Vec::new(),
    }
}

fn draw_lines(
    cr: &Context,
    series: &[LineSeries],
    axes: &Axes,
    palette: &ChartPalette,
    frame: &Frame,
) {
    for line in series {
        draw_gaps(cr, line, palette, frame);
        let color = palette.color(line.swatch);
        let points: usize = line.segments.iter().map(Vec::len).sum();
        paint(cr, color, 1.0);
        cr.set_line_width(1.5);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        for segment in &line.segments {
            if segment.len() < 2 {
                continue;
            }
            if segment.iter().any(|point| point.dashed) {
                for pair in segment.windows(2) {
                    let (from, to) = (&pair[0], &pair[1]);
                    if to.dashed {
                        cr.set_dash(&[4.0, 3.0], 0.0);
                    } else {
                        cr.set_dash(&[], 0.0);
                    }
                    cr.move_to(frame.px(from.x), frame.py(&axes.scale, from.value));
                    cr.line_to(frame.px(to.x), frame.py(&axes.scale, to.value));
                    let _ = cr.stroke();
                }
                cr.set_dash(&[], 0.0);
                continue;
            }
            for (index, point) in segment.iter().enumerate() {
                let (x, y) = (frame.px(point.x), frame.py(&axes.scale, point.value));
                if index == 0 {
                    cr.move_to(x, y);
                } else {
                    cr.line_to(x, y);
                }
            }
            let _ = cr.stroke();
        }
        for segment in &line.segments {
            for point in segment {
                let (x, y) = (frame.px(point.x), frame.py(&axes.scale, point.value));
                if marked(point.quality) {
                    cr.arc(x, y, 3.2, 0.0, std::f64::consts::TAU);
                    paint(cr, palette.background, 1.0);
                    let _ = cr.fill_preserve();
                    paint(cr, color, 1.0);
                    cr.set_line_width(1.5);
                    let _ = cr.stroke();
                } else if segment.len() == 1 {
                    cr.arc(x, y, 3.0, 0.0, std::f64::consts::TAU);
                    paint(cr, color, 1.0);
                    let _ = cr.fill();
                } else if points <= MAX_MARKED_POINTS {
                    cr.arc(x, y, 1.8, 0.0, std::f64::consts::TAU);
                    paint(cr, color, 1.0);
                    let _ = cr.fill();
                }
            }
        }
    }
}

/// A small cross on the baseline where a cumulative line has no value.
fn draw_gaps(cr: &Context, line: &LineSeries, palette: &ChartPalette, frame: &Frame) {
    let y = frame.y + frame.h - 4.0;
    paint(cr, palette.text, 0.9);
    cr.set_line_width(1.4);
    for gap in &line.gaps {
        let x = frame.px(*gap);
        cr.move_to(x - 3.0, y - 3.0);
        cr.line_to(x + 3.0, y + 3.0);
        cr.move_to(x - 3.0, y + 3.0);
        cr.line_to(x + 3.0, y - 3.0);
        let _ = cr.stroke();
    }
}

fn draw_bars(
    cr: &Context,
    bars: &[Bar],
    axes: &Axes,
    palette: &ChartPalette,
    frame: &Frame,
    selected: Option<usize>,
) {
    for bar in bars {
        let x0 = frame.px(bar.x0) + 1.0;
        let x1 = (frame.px(bar.x1) - 1.0).max(x0 + 1.5);
        let mut top = f64::MAX;
        let mut bottom = f64::MIN;
        for segment in &bar.segments {
            let (a, b) = (
                frame.py(&axes.scale, segment.low),
                frame.py(&axes.scale, segment.high),
            );
            let (y, h) = (a.min(b), (a - b).abs().max(1.0));
            paint(cr, palette.color(segment.swatch), 1.0);
            cr.rectangle(x0, y, x1 - x0, h);
            let _ = cr.fill();
            top = top.min(y);
            bottom = bottom.max(y + h);
        }
        if bar.segments.is_empty() {
            continue;
        }
        if marked(bar.quality) {
            hatch(cr, x0, top, x1 - x0, bottom - top, palette.background);
            paint(cr, palette.text, 0.9);
            cr.set_line_width(1.0);
            cr.set_dash(&[3.0, 2.0], 0.0);
            cr.rectangle(
                x0 + 0.5,
                top + 0.5,
                (x1 - x0 - 1.0).max(0.5),
                (bottom - top - 1.0).max(0.5),
            );
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
        }
    }
    if let Some(bar) = selected.and_then(|index| bars.get(index)) {
        paint(cr, palette.text, 0.9);
        cr.set_line_width(1.5);
        cr.rectangle(
            frame.px(bar.x0) + 0.5,
            frame.y,
            (frame.px(bar.x1) - frame.px(bar.x0) - 1.0).max(1.0),
            frame.h,
        );
        let _ = cr.stroke();
    }
}

fn rounded_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, radius: f64) {
    let r = radius.min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        cr.rectangle(x, y, w, h);
        return;
    }
    let half_pi = std::f64::consts::FRAC_PI_2;
    let pi = std::f64::consts::PI;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -half_pi, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, half_pi);
    cr.arc(x + r, y + h - r, r, half_pi, pi);
    cr.arc(x + r, y + r, r, pi, 3.0 * half_pi);
    cr.close_path();
}

fn ranked_row_height(style: PlotStyle, rows: usize, height: f64) -> f64 {
    (height / rows.max(1) as f64).min(style.ranked_row_limit)
}

fn row_value_text(row: &RankedRow) -> String {
    match &row.share {
        Some(share) => format!("{}  {share}", row.value_text),
        None => row.value_text.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ranked(
    cr: &Context,
    rows: &[RankedRow],
    scale: &crate::chart::geometry::ValueScale,
    palette: &ChartPalette,
    width: f64,
    height: f64,
    selected: Option<usize>,
    style: PlotStyle,
) {
    let row_h = ranked_row_height(style, rows.len(), height);
    let baseline = style.font_size * 0.35;
    // Value and share are always whole; the label gives way first.
    let value_w = rows
        .iter()
        .map(|row| text_width(cr, &row_value_text(row)))
        .fold(0.0, f64::max)
        .min(width * 0.7);
    let label_w = (width * 0.3)
        .clamp(48.0, 140.0)
        .min((width - value_w - 72.0).max(24.0));
    let bar_x = label_w + 8.0;
    let bar_w = (width - bar_x - value_w - 10.0).max(12.0);
    let zero_x = bar_x + scale.fraction(0.0) * bar_w;
    for (index, row) in rows.iter().enumerate() {
        let top = index as f64 * row_h;
        let middle = top + row_h / 2.0;
        if selected == Some(index) {
            paint(cr, palette.text, 0.14);
            cr.rectangle(0.0, top, width, row_h);
            let _ = cr.fill();
        }
        paint(cr, palette.text, 1.0);
        let label = ellipsize(cr, &row.label, label_w);
        show(cr, &label, 0.0, middle + baseline);
        if let Some(value) = row.value {
            let end = bar_x + scale.fraction(value) * bar_w;
            let (x, w) = (zero_x.min(end), (end - zero_x).abs().max(1.5));
            let (y, h) = (top + row_h * 0.2, row_h * 0.6);
            if scale.min >= 0.0 {
                paint(cr, palette.track, 1.0);
                rounded_rect(cr, bar_x, y, bar_w, h, palette.bar_radius);
                let _ = cr.fill();
            }
            let fill = match row.kind {
                RowKind::Named => palette.accent,
                RowKind::Other => palette.other,
                RowKind::Unknown => palette.unknown,
            };
            paint(cr, fill, 1.0);
            rounded_rect(cr, x, y, w, h, palette.bar_radius);
            let _ = cr.fill();
            if marked(row.quality) {
                let _ = cr.save();
                rounded_rect(cr, x, y, w, h, palette.bar_radius);
                cr.clip();
                hatch(cr, x, y, w, h, palette.background);
                let _ = cr.restore();
            }
            if marked(row.quality) || row.kind == RowKind::Unknown {
                paint(cr, palette.text, 0.9);
                cr.set_line_width(1.0);
                cr.set_dash(&[3.0, 2.0], 0.0);
                rounded_rect(
                    cr,
                    x + 0.5,
                    y + 0.5,
                    (w - 1.0).max(0.5),
                    (h - 1.0).max(0.5),
                    (palette.bar_radius - 0.5).max(0.0),
                );
                let _ = cr.stroke();
                cr.set_dash(&[], 0.0);
            }
        }
        paint(cr, palette.text, 1.0);
        let text = row_value_text(row);
        let w = text_width(cr, &text);
        show(cr, &text, width - w, middle + baseline);
    }
    if scale.min < 0.0 {
        paint(cr, palette.baseline, 1.0);
        cr.set_line_width(1.2);
        cr.move_to(zero_x, 0.0);
        cr.line_to(zero_x, rows.len() as f64 * row_h);
        let _ = cr.stroke();
    }
}

fn setup_text(cr: &Context, palette: &ChartPalette, size: f64) {
    cr.select_font_face(&palette.font, FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(size);
}

/// Cairo drawing is display-free so tests render to an ImageSurface.
pub fn draw_plot(
    cr: &Context,
    model: &ChartCardModel,
    palette: &ChartPalette,
    width: f64,
    height: f64,
    selected: Option<usize>,
) {
    let _ = cr.save();
    let style = PlotStyle::of(model.style());
    setup_text(cr, palette, style.font_size);
    match model.plot() {
        PlotModel::Empty => {}
        PlotModel::Lines { series, axes } => {
            let frame = Frame::of(model, &palette.font, width, height);
            draw_axes(cr, axes, palette, &frame, width, height);
            draw_lines(cr, series, axes, palette, &frame);
            if let Some(center) = selected.and_then(|index| axes.centers.get(index)) {
                paint(cr, palette.text, 0.6);
                cr.set_line_width(1.0);
                cr.move_to(frame.px(*center), frame.y);
                cr.line_to(frame.px(*center), frame.y + frame.h);
                let _ = cr.stroke();
            }
        }
        PlotModel::Bars { bars, axes } => {
            let frame = Frame::of(model, &palette.font, width, height);
            draw_axes(cr, axes, palette, &frame, width, height);
            draw_bars(cr, bars, axes, palette, &frame, selected);
        }
        PlotModel::Ranked { rows, scale } => {
            draw_ranked(cr, rows, scale, palette, width, height, selected, style);
        }
    }
    if style.readout_in_plot
        && !matches!(model.plot(), PlotModel::Ranked { .. } | PlotModel::Empty)
        && let Some(text) = selected.and_then(|index| model.selection_readout(index))
    {
        paint(cr, palette.text, 1.0);
        let shown = ellipsize(cr, text, (width - 8.0).max(16.0));
        show(cr, &shown, 4.0, style.font_size + 2.0);
    }
    let _ = cr.restore();
}

/// The selectable position under a pointer, if any.
pub fn hit_test(model: &ChartCardModel, width: f64, height: f64, x: f64, y: f64) -> Option<usize> {
    match model.plot() {
        PlotModel::Empty => None,
        PlotModel::Lines { axes, .. } | PlotModel::Bars { axes, .. } => {
            let frame = Frame::of(model, "Sans", width, height);
            let fraction = (x - frame.x) / frame.w;
            axes.centers
                .iter()
                .enumerate()
                .min_by(|a, b| (a.1 - fraction).abs().total_cmp(&(b.1 - fraction).abs()))
                .map(|(index, _)| index)
        }
        PlotModel::Ranked { rows, .. } => {
            let row_h = ranked_row_height(PlotStyle::of(model.style()), rows.len(), height);
            let index = (y / row_h).floor();
            (index >= 0.0 && (index as usize) < rows.len()).then_some(index as usize)
        }
    }
}

/// Left, top, width and height of the axis area of time charts, so callers
/// can relate model fractions to pixels.
pub fn plot_frame(width: f64, height: f64) -> (f64, f64, f64, f64) {
    let style = PlotStyle::FULL;
    (
        LEFT,
        style.top,
        (width - LEFT - RIGHT).max(1.0),
        (height - style.top - style.bottom).max(1.0),
    )
}

/// As `plot_frame`, for a card's own style and measured left margin.
pub fn plot_frame_for(
    model: &ChartCardModel,
    palette: &ChartPalette,
    width: f64,
    height: f64,
) -> (f64, f64, f64, f64) {
    let frame = Frame::of(model, &palette.font, width, height);
    (frame.x, frame.y, frame.w, frame.h)
}
