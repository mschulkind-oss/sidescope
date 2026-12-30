//! Heatmap view of per-core CPU load: one focusable plot of cells in fixed
//! core order, a one-line caption whose height never changes, and the same
//! reading as a tooltip and in the accessible description. Geometry, texts
//! and heat steps come from `sidescope::cpu_cores`; nothing here parses a label.

use adw::prelude::*;
use gtk::glib;
use sidescope::CoreReading;
use sidescope::cpu_cores::{
    CELL_GAP, HeatmapShape, heat_step, heatmap_caption, heatmap_description, heatmap_shape,
};
use sidescope::theme::{Color, Series, Theme};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Widget name of the focusable cell plot.
pub const HEATMAP_NAME: &str = "cpu-heatmap";
const HEAT_STEPS: u8 = 8;

/// A selection key the heatmap understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Left,
    Right,
    Home,
    End,
    Escape,
}

pub fn nav_for_key(key: gtk::gdk::Key) -> Option<Nav> {
    use gtk::gdk::Key;
    match key {
        Key::Left | Key::KP_Left => Some(Nav::Left),
        Key::Right | Key::KP_Right => Some(Nav::Right),
        Key::Home | Key::KP_Home => Some(Nav::Home),
        Key::End | Key::KP_End => Some(Nav::End),
        Key::Escape => Some(Nav::Escape),
        _ => None,
    }
}

/// The selection after `nav`: clamped at both ends, cleared by Escape. With
/// nothing selected, Right and Home pick the first core, Left and End the last.
pub fn navigate(selected: Option<usize>, count: usize, nav: Nav) -> Option<usize> {
    if count == 0 || nav == Nav::Escape {
        return None;
    }
    let last = count - 1;
    Some(match (selected, nav) {
        (_, Nav::Home) | (None, Nav::Right) => 0,
        (_, Nav::End) | (None, Nav::Left) => last,
        (Some(index), Nav::Right) => (index + 1).min(last),
        (Some(index), Nav::Left) => index.saturating_sub(1),
        (_, Nav::Escape) => unreachable!("handled above"),
    })
}

/// Pixel height of the cell plot at `width`.
pub fn plot_height(count: usize, width: u32) -> i32 {
    let shape = heatmap_shape(count, width);
    match shape.rows {
        0 => 0,
        rows => (rows as u32 * shape.cell + (rows as u32 - 1) * CELL_GAP) as i32,
    }
}

/// Top-left corner of cell `index`.
fn cell_origin(shape: HeatmapShape, index: usize) -> (u32, u32) {
    let step = shape.cell + CELL_GAP;
    (
        (index % shape.per_row) as u32 * step,
        (index / shape.per_row) as u32 * step,
    )
}

/// The cell under a point, if any.
fn cell_at(shape: HeatmapShape, count: usize, x: f64, y: f64) -> Option<usize> {
    if x < 0.0 || y < 0.0 || shape.per_row == 0 {
        return None;
    }
    let step = f64::from(shape.cell + CELL_GAP);
    let (column, row) = ((x / step) as usize, (y / step) as usize);
    let inside = x - column as f64 * step < f64::from(shape.cell)
        && y - row as f64 * step < f64::from(shape.cell);
    let index = row * shape.per_row + column;
    (inside && column < shape.per_row && index < count).then_some(index)
}

/// `Core 7 · 12%`, or `Core 7 · —` for an unsampled core.
pub fn cell_text(reading: &CoreReading) -> String {
    match reading.percent {
        Some(percent) => format!("Core {} · {percent}%", reading.core),
        None => format!("Core {} · —", reading.core),
    }
}

fn blend(from: Color, to: Color, amount: f64) -> Color {
    Color(
        from.0 + (to.0 - from.0) * amount,
        from.1 + (to.1 - from.1) * amount,
        from.2 + (to.2 - from.2) * amount,
        1.0,
    )
}

fn heat_color(theme: &Theme, step: u8) -> Color {
    let amount = 0.2 + 0.8 * f64::from(step) / f64::from(HEAT_STEPS - 1);
    blend(theme.card, theme.plot.color(Series::Cpu), amount)
}

struct State {
    cores: Vec<CoreReading>,
    selected: Cell<Option<usize>>,
    hovered: Cell<Option<usize>>,
    caption: gtk::Label,
    // The plot owns callbacks holding State; never own the plot back.
    area: glib::WeakRef<gtk::DrawingArea>,
}

impl State {
    fn shown(&self) -> Option<usize> {
        self.hovered.get().or(self.selected.get())
    }

    fn refresh(&self) {
        self.caption
            .set_text(&heatmap_caption(&self.cores, self.shown()));
        if let Some(area) = self.area.upgrade() {
            area.queue_draw();
        }
    }
}

/// The heatmap for `cores` laid out for a card `width` pixels wide; it
/// re-fits its rows when the real allocation differs.
pub fn heatmap_widget(cores: &[CoreReading], width: u32, theme: &'static Theme) -> gtk::Widget {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let caption = gtk::Label::new(None);
    caption.add_css_class("metric-detail");
    caption.set_xalign(0.0);
    caption.set_wrap(false);
    caption.set_lines(1);
    caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let area = gtk::DrawingArea::new();
    area.set_widget_name(HEATMAP_NAME);
    area.set_hexpand(true);
    area.set_focusable(true);
    area.set_content_height(plot_height(cores.len(), width));
    area.update_property(&[
        gtk::accessible::Property::Label("Per-core CPU load heatmap"),
        gtk::accessible::Property::Description(&heatmap_description(cores)),
    ]);
    let state = Rc::new(State {
        cores: cores.to_vec(),
        selected: Cell::new(None),
        hovered: Cell::new(None),
        caption,
        area: area.downgrade(),
    });
    state.refresh();
    let shape = Rc::new(RefCell::new(heatmap_shape(cores.len(), width)));

    area.set_draw_func({
        let state = state.clone();
        let shape = shape.clone();
        move |_, cr, _, _| {
            let shape = *shape.borrow();
            let shown = state.shown();
            for (index, reading) in state.cores.iter().enumerate() {
                let (x, y) = cell_origin(shape, index);
                let (x, y, size) = (f64::from(x), f64::from(y), f64::from(shape.cell));
                match heat_step(reading.percent, HEAT_STEPS) {
                    Some(step) => {
                        let color = heat_color(theme, step);
                        cr.set_source_rgba(color.0, color.1, color.2, 1.0);
                        cr.rectangle(x, y, size, size);
                        let _ = cr.fill();
                    }
                    None => {
                        // Unsampled: an outlined empty cell, unlike a 0% reading.
                        let color = theme.muted;
                        cr.set_source_rgba(color.0, color.1, color.2, 1.0);
                        cr.set_line_width(1.0);
                        cr.rectangle(x + 0.5, y + 0.5, size - 1.0, size - 1.0);
                        let _ = cr.stroke();
                    }
                }
                if shown == Some(index) {
                    let color = theme.focus;
                    cr.set_source_rgba(color.0, color.1, color.2, 1.0);
                    cr.set_line_width(2.0);
                    cr.rectangle(x + 1.0, y + 1.0, size - 2.0, size - 2.0);
                    let _ = cr.stroke();
                }
            }
        }
    });
    area.connect_resize({
        let shape = shape.clone();
        let count = cores.len();
        move |area, width, _| {
            let fitted = heatmap_shape(count, width.max(1) as u32);
            if *shape.borrow() != fitted {
                *shape.borrow_mut() = fitted;
                area.set_content_height(plot_height(count, width.max(1) as u32));
            }
        }
    });

    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed({
        let state = state.clone();
        move |_, key, _, _| {
            let Some(nav) = nav_for_key(key) else {
                return glib::Propagation::Proceed;
            };
            if nav == Nav::Escape && state.selected.get().is_none() {
                return glib::Propagation::Proceed;
            }
            state
                .selected
                .set(navigate(state.selected.get(), state.cores.len(), nav));
            state.refresh();
            glib::Propagation::Stop
        }
    });
    area.add_controller(keys);

    let motion = gtk::EventControllerMotion::new();
    motion.connect_motion({
        let (state, shape) = (state.clone(), shape.clone());
        move |_, x, y| {
            let hovered = cell_at(*shape.borrow(), state.cores.len(), x, y);
            if hovered != state.hovered.get() {
                state.hovered.set(hovered);
                state.refresh();
            }
        }
    });
    motion.connect_leave({
        let state = state.clone();
        move |_| {
            state.hovered.set(None);
            state.refresh();
        }
    });
    area.add_controller(motion);

    let click = gtk::GestureClick::new();
    click.connect_pressed({
        let (state, shape) = (state.clone(), shape.clone());
        move |_, _, x, y| {
            if let Some(index) = cell_at(*shape.borrow(), state.cores.len(), x, y) {
                state.selected.set(Some(index));
                if let Some(area) = state.area.upgrade() {
                    area.grab_focus();
                }
                state.refresh();
            }
        }
    });
    area.add_controller(click);

    area.set_has_tooltip(true);
    area.connect_query_tooltip({
        let (state, shape) = (state.clone(), shape);
        move |_, x, y, _, tooltip| match cell_at(
            *shape.borrow(),
            state.cores.len(),
            f64::from(x),
            f64::from(y),
        ) {
            Some(index) => {
                tooltip.set_text(Some(&cell_text(&state.cores[index])));
                true
            }
            None => false,
        }
    });

    body.append(&state.caption);
    body.append(&area);
    body.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cores(count: usize) -> Vec<CoreReading> {
        (0..count)
            .map(|core| CoreReading {
                core,
                percent: (core != 3).then_some((core * 3 % 100) as u8),
            })
            .collect()
    }

    #[test]
    fn keys_move_clamp_and_clear_the_selection() {
        assert_eq!(navigate(None, 32, Nav::Right), Some(0));
        assert_eq!(navigate(None, 32, Nav::Left), Some(31));
        assert_eq!(
            navigate(Some(0), 32, Nav::Left),
            Some(0),
            "clamped at start"
        );
        assert_eq!(
            navigate(Some(31), 32, Nav::Right),
            Some(31),
            "clamped at end"
        );
        assert_eq!(navigate(Some(5), 32, Nav::Right), Some(6));
        assert_eq!(navigate(Some(5), 32, Nav::Home), Some(0));
        assert_eq!(navigate(Some(5), 32, Nav::End), Some(31));
        assert_eq!(navigate(Some(5), 32, Nav::Escape), None);
        assert_eq!(navigate(None, 0, Nav::Right), None);
        assert_eq!(nav_for_key(gtk::gdk::Key::Home), Some(Nav::Home));
        assert_eq!(nav_for_key(gtk::gdk::Key::a), None);
    }

    #[test]
    fn drawn_rows_follow_the_shared_shape_at_both_widths() {
        let wide = heatmap_shape(32, 616);
        let narrow = heatmap_shape(32, 354);
        assert_eq!((wide.rows, narrow.rows), (1, 2));
        assert_eq!(plot_height(32, 616), wide.cell as i32);
        assert_eq!(
            plot_height(32, 354),
            (2 * narrow.cell + CELL_GAP) as i32,
            "two rows plus one gap"
        );
        let last = cell_origin(narrow, 31);
        assert_eq!(
            last.1,
            narrow.cell + CELL_GAP,
            "core 31 sits on the second row"
        );
        assert_eq!(plot_height(0, 616), 0);
    }

    #[test]
    fn a_point_resolves_to_its_own_cell_and_not_the_gap() {
        let shape = heatmap_shape(32, 354);
        for index in 0..32 {
            let (x, y) = cell_origin(shape, index);
            let center = f64::from(shape.cell) / 2.0;
            assert_eq!(
                cell_at(shape, 32, f64::from(x) + center, f64::from(y) + center),
                Some(index)
            );
        }
        assert_eq!(
            cell_at(shape, 32, f64::from(shape.cell) + 1.0, 4.0),
            None,
            "gap"
        );
        assert_eq!(
            cell_at(shape, 17, 5.0, f64::from(shape.cell + CELL_GAP) + 5.0),
            Some(16)
        );
        assert_eq!(
            cell_at(shape, 16, 5.0, f64::from(shape.cell + CELL_GAP) + 5.0),
            None
        );
    }

    #[test]
    fn cell_text_matches_the_caption_and_unsampled_reads_a_dash() {
        let cores = cores(9);
        assert_eq!(cell_text(&cores[7]), "Core 7 · 21%");
        assert_eq!(cell_text(&cores[3]), "Core 3 · —");
        assert!(heatmap_caption(&cores, Some(7)).ends_with(&cell_text(&cores[7])));
    }
}
