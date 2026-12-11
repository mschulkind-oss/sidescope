//! Pure per-core CPU presentation: view choice, heatmap geometry, heat steps,
//! caption and description.

use sidescope::CoreReading;
use sidescope::CpuCores;
use sidescope::cpu_cores::*;

fn reading(core: usize, percent: Option<u8>) -> CoreReading {
    CoreReading { core, percent }
}

#[test]
fn auto_is_grid_up_to_eight_cores_and_heatmap_above() {
    assert_eq!(core_view(CpuCores::Auto, 8), CoreView::Grid);
    assert_eq!(core_view(CpuCores::Auto, 9), CoreView::Heatmap);
    assert_eq!(core_view(CpuCores::Auto, 32), CoreView::Heatmap);
    assert_eq!(core_view(CpuCores::Grid, 32), CoreView::Grid);
    assert_eq!(core_view(CpuCores::Heatmap, 2), CoreView::Heatmap);
    assert_eq!(core_view(CpuCores::Hidden, 32), CoreView::Hidden);
}

#[test]
fn thirty_two_cores_take_one_row_at_640_and_two_balanced_rows_at_378() {
    let wide = heatmap_shape(32, 616);
    assert_eq!((wide.rows, wide.per_row), (1, 32));
    assert!(wide.cell >= 16 && wide.cell * 32 + 2 * 31 <= 616);
    let narrow = heatmap_shape(32, 354);
    assert_eq!((narrow.rows, narrow.per_row), (2, 16));
    assert!(narrow.cell >= 16 && narrow.cell * 16 + 2 * 15 <= 354);
}

#[test]
fn other_counts_have_the_fewest_rows() {
    assert_eq!(heatmap_shape(1, 354).rows, 1);
    assert_eq!(heatmap_shape(9, 354).rows, 1);
    let thirty_three = heatmap_shape(33, 354);
    assert_eq!((thirty_three.rows, thirty_three.per_row), (2, 17));
    assert_eq!(heatmap_shape(0, 354).rows, 0);
}

#[test]
fn unsampled_differs_from_observed_zero() {
    assert_eq!(heat_step(None, 5), None);
    assert_eq!(heat_step(Some(0), 5), Some(0));
    assert_eq!(heat_step(Some(100), 5), Some(4));
    assert_ne!(heat_step(None, 5), heat_step(Some(0), 5));
}

#[test]
fn caption_names_the_busiest_with_the_lowest_index_on_a_tie() {
    let cores = [
        reading(0, Some(10)),
        reading(1, Some(92)),
        reading(2, Some(92)),
        reading(3, None),
    ];
    assert_eq!(
        heatmap_caption(&cores, None),
        "Logical cores · 0–100% · busiest Core 1 92%"
    );
    assert_eq!(
        heatmap_caption(&cores, Some(0)),
        "Logical cores · 0–100% · Core 0 · 10%"
    );
    assert_eq!(
        heatmap_caption(&cores, Some(3)),
        "Logical cores · 0–100% · Core 3 · —"
    );
    let none = [reading(0, None)];
    assert_eq!(
        heatmap_caption(&none, None),
        "Logical cores · 0–100% · busiest —"
    );
}

#[test]
fn description_states_count_busiest_unsampled_and_every_reading() {
    let cores = [reading(0, Some(10)), reading(1, Some(92)), reading(2, None)];
    let text = heatmap_description(&cores);
    assert!(
        text.contains("3 logical cores") && text.contains("busiest Core 1 at 92%"),
        "{text}"
    );
    assert!(text.contains("1 unsampled"), "{text}");
    assert!(
        text.contains("Core 0 10%") && text.contains("Core 2 unsampled"),
        "{text}"
    );
}
