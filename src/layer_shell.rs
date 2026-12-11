//! Opt-in Wayland layer-shell configuration and pure placement policy.
//!
//! Ordinary tiled Wayland windows remain the default. Layer-shell edge
//! reservation is enabled only when explicitly requested in `[window]` and
//! supported by the active compositor.

use serde::Deserialize;

/// Minimum allowed layer-shell panel width in logical pixels.
pub const MIN_PANEL_WIDTH: u32 = 320;
/// Default layer-shell panel width in logical pixels.
pub const DEFAULT_PANEL_WIDTH: u32 = 640;
/// Maximum allowed layer-shell panel width in logical pixels.
pub const MAX_PANEL_WIDTH: u32 = 1600;

/// Requested window placement mode under `[window]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowMode {
    /// Launch as an ordinary tiled Wayland application window (default).
    #[default]
    Tiled,
    /// Opt in to wlr-layer-shell edge reservation when supported.
    LayerShell,
}

/// Screen edge to anchor a layer-shell panel against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelEdge {
    #[default]
    Left,
    Right,
}

/// Optional `[window]` configuration section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowConfig {
    pub mode: WindowMode,
    pub edge: PanelEdge,
    pub width: u32,
    pub exclusive_zone: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            mode: WindowMode::Tiled,
            edge: PanelEdge::Left,
            width: DEFAULT_PANEL_WIDTH,
            exclusive_zone: true,
        }
    }
}

impl WindowConfig {
    /// Validate `[window]` bounds.
    pub fn validate(&self) -> Result<(), String> {
        if !(MIN_PANEL_WIDTH..=MAX_PANEL_WIDTH).contains(&self.width) {
            return Err(format!(
                "window width {} must be between {MIN_PANEL_WIDTH} and {MAX_PANEL_WIDTH}",
                self.width
            ));
        }
        Ok(())
    }
}

/// Effective window placement policy after checking compositor support.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolvedWindowMode {
    Tiled,
    LayerShell {
        edge: PanelEdge,
        width: u32,
        exclusive_zone: bool,
    },
    TiledFallback {
        reason: String,
    },
}

/// Return whether this binary was compiled with the optional `layer-shell` feature.
pub const fn is_feature_enabled() -> bool {
    cfg!(feature = "layer-shell")
}

/// Resolve the effective window mode from user config and protocol support.
pub fn resolve_window_mode(config: &WindowConfig, protocol_supported: bool) -> ResolvedWindowMode {
    match config.mode {
        WindowMode::Tiled => ResolvedWindowMode::Tiled,
        WindowMode::LayerShell if protocol_supported => ResolvedWindowMode::LayerShell {
            edge: config.edge,
            width: config.width,
            exclusive_zone: config.exclusive_zone,
        },
        WindowMode::LayerShell => ResolvedWindowMode::TiledFallback {
            reason: "compositor does not support wlr-layer-shell".to_string(),
        },
    }
}

/// Configure `window` according to `[window]` before `window.present()`.
///
/// Ordinary tiled mode is the default and never initializes layer-shell.
/// Opt-in layer-shell mode falls back to an ordinary tiled window with a clear
/// stderr notice when compiled without `layer-shell` or when the active
/// compositor does not support `wlr-layer-shell`.
pub fn configure_window(
    window: &adw::ApplicationWindow,
    config: &WindowConfig,
) -> ResolvedWindowMode {
    if config.mode == WindowMode::Tiled {
        return ResolvedWindowMode::Tiled;
    }

    #[cfg(feature = "layer-shell")]
    {
        if gtk4_layer_shell::is_supported() {
            use gtk::prelude::GtkWindowExt;
            use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell as _};

            window.init_layer_shell();
            window.set_namespace(Some("sidescope"));
            window.set_layer(Layer::Top);
            window.set_keyboard_mode(KeyboardMode::OnDemand);
            window.set_anchor(Edge::Top, true);
            window.set_anchor(Edge::Bottom, true);
            match config.edge {
                PanelEdge::Left => {
                    window.set_anchor(Edge::Left, true);
                    window.set_anchor(Edge::Right, false);
                }
                PanelEdge::Right => {
                    window.set_anchor(Edge::Right, true);
                    window.set_anchor(Edge::Left, false);
                }
            }
            window.set_default_width(config.width as i32);
            if config.exclusive_zone {
                window.auto_exclusive_zone_enable();
            } else {
                window.set_exclusive_zone(0);
            }
            return ResolvedWindowMode::LayerShell {
                edge: config.edge,
                width: config.width,
                exclusive_zone: config.exclusive_zone,
            };
        }

        let resolved = resolve_window_mode(config, false);
        eprintln!(
            "sidescope: [window] mode = \"layer-shell\" requested, but compositor does not support wlr-layer-shell; falling back to ordinary tiled window"
        );
        resolved
    }

    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = window;
        eprintln!(
            "sidescope: [window] mode = \"layer-shell\" requested, but this binary was built without the `layer-shell` feature; falling back to ordinary tiled window"
        );
        ResolvedWindowMode::TiledFallback {
            reason: "binary built without the layer-shell feature".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiled_mode_ignores_protocol_support() {
        let cfg = WindowConfig::default();
        assert_eq!(resolve_window_mode(&cfg, false), ResolvedWindowMode::Tiled);
        assert_eq!(resolve_window_mode(&cfg, true), ResolvedWindowMode::Tiled);
    }

    #[test]
    fn width_bounds_accept_endpoints_and_reject_outside() {
        for width in [MIN_PANEL_WIDTH, DEFAULT_PANEL_WIDTH, MAX_PANEL_WIDTH] {
            let cfg = WindowConfig {
                width,
                ..WindowConfig::default()
            };
            assert!(cfg.validate().is_ok(), "width {width} should be valid");
        }
        for width in [MIN_PANEL_WIDTH - 1, MAX_PANEL_WIDTH + 1] {
            let cfg = WindowConfig {
                width,
                ..WindowConfig::default()
            };
            assert!(cfg.validate().is_err(), "width {width} should fail");
        }
    }

    #[test]
    fn capability_helper_and_resolution_respect_opt_in_and_support() {
        assert_eq!(is_feature_enabled(), cfg!(feature = "layer-shell"));
        let panel = WindowConfig {
            mode: WindowMode::LayerShell,
            edge: PanelEdge::Right,
            width: 520,
            exclusive_zone: false,
        };
        assert!(matches!(
            resolve_window_mode(&panel, false),
            ResolvedWindowMode::TiledFallback { .. }
        ));
        assert_eq!(
            resolve_window_mode(&panel, true),
            ResolvedWindowMode::LayerShell {
                edge: PanelEdge::Right,
                width: 520,
                exclusive_zone: false,
            }
        );
    }
}
