//! Pure per-core CPU presentation: which view, heatmap geometry, heat steps
//! and the caption and description texts. Nothing here draws.

use crate::{CoreReading, CpuCores};

pub const MIN_CELL: u32 = 16;
pub const MAX_CELL: u32 = 24;
pub const CELL_GAP: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreView {
    Grid,
    Heatmap,
    Hidden,
}

/// `auto` is the grid for eight cores or fewer, the heatmap above.
pub fn core_view(mode: CpuCores, core_count: usize) -> CoreView {
    match mode {
        CpuCores::Grid => CoreView::Grid,
        CpuCores::Heatmap => CoreView::Heatmap,
        CpuCores::Hidden => CoreView::Hidden,
        CpuCores::Auto if core_count <= 8 => CoreView::Grid,
        CpuCores::Auto => CoreView::Heatmap,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeatmapShape {
    pub rows: usize,
    pub per_row: usize,
    pub cell: u32,
}

/// Fewest rows that fit `width_px` with cells of at least 16 px and a 2 px
/// gap; cells divide evenly across rows (the last row may be shorter).
pub fn heatmap_shape(core_count: usize, width_px: u32) -> HeatmapShape {
    if core_count == 0 {
        return HeatmapShape {
            rows: 0,
            per_row: 0,
            cell: MIN_CELL,
        };
    }
    let fit = (((width_px + CELL_GAP) / (MIN_CELL + CELL_GAP)) as usize).max(1);
    let rows = core_count.div_ceil(fit);
    let per_row = core_count.div_ceil(rows);
    let gaps = CELL_GAP * (per_row as u32 - 1);
    let cell = (width_px.saturating_sub(gaps) / per_row as u32).clamp(MIN_CELL, MAX_CELL);
    HeatmapShape {
        rows,
        per_row,
        cell,
    }
}

fn busiest(cores: &[CoreReading]) -> Option<(usize, u8)> {
    let mut best: Option<(usize, u8)> = None;
    for reading in cores {
        if let Some(percent) = reading.percent
            && best.is_none_or(|(_, top)| percent > top)
        {
            best = Some((reading.core, percent));
        }
    }
    best
}

/// `Logical cores · 0–100% · busiest Core 7 92%`; a selected core replaces
/// the busiest part with `Core 7 · 12%`.
pub fn heatmap_caption(cores: &[CoreReading], selected: Option<usize>) -> String {
    let tail = match selected.and_then(|index| cores.get(index)) {
        Some(reading) => format!("Core {} · {}", reading.core, percent_text(reading.percent)),
        None => match busiest(cores) {
            Some((core, percent)) => format!("busiest Core {core} {percent}%"),
            None => "busiest —".to_string(),
        },
    };
    format!("Logical cores · 0–100% · {tail}")
}

fn percent_text(percent: Option<u8>) -> String {
    percent.map_or_else(|| "—".to_string(), |value| format!("{value}%"))
}

/// Accessible description: count, busiest, unsampled count, every reading.
pub fn heatmap_description(cores: &[CoreReading]) -> String {
    let unsampled = cores
        .iter()
        .filter(|reading| reading.percent.is_none())
        .count();
    let busiest = match busiest(cores) {
        Some((core, percent)) => format!("busiest Core {core} at {percent}%"),
        None => "busiest none".to_string(),
    };
    let readings = cores
        .iter()
        .map(|reading| match reading.percent {
            Some(percent) => format!("Core {} {percent}%", reading.core),
            None => format!("Core {} unsampled", reading.core),
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} logical cores, {busiest}, {unsampled} unsampled. {readings}",
        cores.len()
    )
}

/// Color step `0..steps`; `None` for an unsampled core, `Some(0)` only for an
/// observed low reading.
pub fn heat_step(percent: Option<u8>, steps: u8) -> Option<u8> {
    let steps = u32::from(steps.max(1));
    percent.map(|value| (u32::from(value.min(100)) * steps / 100).min(steps - 1) as u8)
}
