//! Native chart cards: a pure, display-free model built from a source
//! snapshot, Cairo drawing that renders into any surface, and thin GTK widgets
//! over both. Nothing here starts work, runs commands or knows what a source
//! measures; every label comes from the dataset and the card configuration.

mod a11y;
mod draw;
mod format;
mod model;
mod palette;
mod rank;
mod widget;

pub use draw::{
    LabelBox, PlotStyle, axis_label_layout, draw_plot, hit_test, plot_frame, plot_frame_for,
};
pub use format::{
    amount_text, axis_time, axis_time_with, group_digits, instant_text, instant_text_with,
    interval_text, interval_text_with, local_text, local_text_with, range_text, range_text_with,
    tick_text, tick_text_with_unit, unit_symbol,
};
pub use model::{
    Bar, BarSegment, ChartCardModel, Headline, HeadlineMark, LegendEntry, LineSeries, PlotModel,
    PlotPoint, QualityGlyph, RankedRow, RowKind, TemporalWord, build_model, build_model_with,
    present_card, present_card_with,
};
pub use palette::{CATEGORY_COUNT, ChartPalette, Swatch, css, swatch_for};
pub use widget::{CardLayout, card_widget, update_card_widget};
