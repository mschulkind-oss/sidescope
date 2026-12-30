//! Display-dependent ownership regression; run with `just test-visual lifecycle`.
#[path = "../src/cpu_heatmap.rs"]
mod cpu_heatmap;

use gtk::glib;
use gtk::prelude::*;
use sidescope::chart::config::resolve_request;
use sidescope::chart::dataset::parse_native_snapshot;
use sidescope::chart::state::{SourceInfo, SourceSnapshot};
use sidescope::chart::time::parse_instant;
use sidescope::chart_view::{
    CardLayout, ChartPalette, build_model, card_widget, update_card_widget,
};
use sidescope::theme::THEMES;
use std::sync::Arc;

fn descendants(widget: &gtk::Widget, refs: &mut Vec<(String, glib::WeakRef<gtk::Widget>)>) {
    refs.push((widget.widget_name().to_string(), widget.downgrade()));
    let mut child = widget.first_child();
    while let Some(widget) = child {
        descendants(&widget, refs);
        child = widget.next_sibling();
    }
}

fn interact(widget: &gtk::Widget) {
    if let Ok(plot) = widget.clone().downcast::<gtk::DrawingArea>() {
        let controllers = plot.observe_controllers();
        for i in 0..controllers.n_items() {
            let controller = controllers.item(i).unwrap();
            if let Some(motion) = controller.downcast_ref::<gtk::EventControllerMotion>() {
                motion.emit_by_name::<()>("motion", &[&5.0_f64, &5.0_f64]);
                motion.emit_by_name::<()>("leave", &[]);
            }
            if let Some(click) = controller.downcast_ref::<gtk::GestureClick>() {
                click.emit_by_name::<()>("pressed", &[&1_i32, &5.0_f64, &5.0_f64]);
            }
            if let Some(keys) = controller.downcast_ref::<gtk::EventControllerKey>() {
                for key in [
                    gtk::gdk::Key::Right,
                    gtk::gdk::Key::End,
                    gtk::gdk::Key::Escape,
                ] {
                    keys.emit_by_name::<bool>(
                        "key-pressed",
                        &[&key, &0_u32, &gtk::gdk::ModifierType::empty()],
                    );
                }
            }
        }
    }
    if let Some(button) = widget.downcast_ref::<gtk::MenuButton>() {
        button.popup();
        button.popdown();
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        interact(&widget);
        child = widget.next_sibling();
    }
}

fn settle() {
    let context = glib::MainContext::default();
    // Include frame-clock redraws and popover transitions, not just idle work.
    let until = std::time::Instant::now() + std::time::Duration::from_millis(80);
    while std::time::Instant::now() < until {
        while context.pending() {
            context.iteration(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
#[ignore = "requires headless Wayland: just test-visual lifecycle"]
fn heatmap_and_chart_replacements_release_roots_and_descendants() {
    gtk::init().unwrap();
    let now = parse_instant("2026-11-20T12:00:00Z").unwrap();
    let mut config = sidescope::parse_config(
        r#"
[[chart_sources]]
id = "example-metrics"
command = ["example-chart-data"]
format = "sidescope-chart-v1"
window = "3h"
timezone = "UTC"
[[chart_cards]]
id = "card"
source = "example-metrics"
kind = "time-series"
metric = "requests"
"#,
    )
    .unwrap();
    let request = resolve_request(&config.chart_sources[0], now, 1).unwrap();
    let dataset = parse_native_snapshot(
        include_str!("fixtures/charts/native/minimal.json"),
        &request,
    )
    .unwrap();
    let snapshot = SourceSnapshot {
        source_id: "example-metrics".into(),
        dataset: Some(Arc::new(dataset)),
        last_error: None,
        stderr_excerpt: None,
        info: SourceInfo {
            executable: "example-chart-data".into(),
            last_attempt: Some(now),
            last_success: Some(now),
            next_retry: None,
            latency_ms: Some(1),
            revision: 1,
            retry_suspended: false,
            request_window: None,
            timezone: "UTC".into(),
            stale_after_seconds: 90,
        },
    };
    let palette = ChartPalette::from_theme(&THEMES[0]);
    let window = gtk::Window::new();
    let host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.set_child(Some(&host));
    window.present();
    let mut refs = Vec::new();
    for iteration in 0..112 {
        let root = match iteration % 3 {
            0 => cpu_heatmap::heatmap_widget(
                &(0..if iteration % 2 == 0 { 12 } else { 32 })
                    .map(|core| sidescope::CoreReading {
                        core,
                        percent: Some(42),
                    })
                    .collect::<Vec<_>>(),
                354,
                &THEMES[0],
            ),
            style => {
                config.chart_cards[0].style = if style == 1 {
                    sidescope::CardStyle::Full
                } else {
                    sidescope::CardStyle::Compact
                };
                let model = build_model(&config.chart_cards[0], &snapshot, now);
                let root = card_widget(
                    &model,
                    &palette,
                    if iteration % 2 == 0 {
                        CardLayout::Wide
                    } else {
                        CardLayout::Narrow
                    },
                );
                assert!(update_card_widget(&root, &model, &palette));
                root
            }
        };
        if iteration < 16 {
            host.append(&root);
            settle();
            interact(&root);
            settle();
        }
        descendants(&root, &mut refs);
        if iteration < 16 {
            host.remove(&root);
        }
        drop(root);
        if iteration < 16 {
            settle();
        }
    }
    window.destroy();
    drop(host);
    drop(window);
    settle();
    let retained: Vec<_> = refs
        .iter()
        .filter(|(_, weak)| weak.upgrade().is_some())
        .map(|(name, _)| name.as_str())
        .collect();
    assert!(
        retained.is_empty(),
        "retained widgets after replacement: {retained:?}"
    );
}
