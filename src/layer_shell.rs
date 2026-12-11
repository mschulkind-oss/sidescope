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
}
