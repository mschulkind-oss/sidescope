---
title: "Plan: Remaining sidebar product slices (card ordering, opt-in layer-shell, email glance card)"
date: 2026-12-10
status: accepted
stage: DECIDED
planning-actions: none
depends-on:
  - sidebar.md
next: "Task s1: add card-order and visibility config and pure planner in src/lib.rs"
---

# Plan: Remaining sidebar product slices

**Status:** 2026-12-10. Completed against the tree, written against `360bb59`.
**Design:** [`sidebar.md`](sidebar.md).
Precedence: the design wins on behavior, the tree wins on fact (cosmetic drift only — stop and report on non-cosmetic drift), this file is advice and is the first thing to be wrong.

Stop and report without committing if: a predicted red test passes or fails for a different reason, a named file is dirty with unrelated work, a named symbol is missing, the change requires touching a file outside the task fence, or a gate fails outside the task scope.

Core slices (system telemetry, hardware sensors, seven AI providers, explicit-location weather/air quality, 21 themes, Screen-fit density, and command-driven charts) are already built. This plan covers the in-tree product slices settled in [`sidebar.md`](sidebar.md): user-configurable card order/visibility with a zero-card empty state (`s1`–`s2`) and optional opt-in layer-shell edge panel mode (`s3`–`s4`, [OQ-SS2](sidebar.md#decision-ledger)). **The opt-in email glance card (`s5`–`s6`, [OQ-SS3](sidebar.md#decision-ledger)) is iceboxed / deferred by owner decision (2026-12-11).** Host-only resource benchmarks, the host-font/screen-reader accessibility audit, and live remote email provider selection remain gated on host access as noted in [`sidebar.md`](sidebar.md#what-is-deliberately-unresolved).

## Map

| Path | Change |
| :--- | :--- |
| `src/lib.rs` | Add `cards`, `window`, and `email` config fields to `AppConfig`; validate in `parse_config_detailed`; add pure card-order/visibility planner and unit tests |
| `src/layer_shell.rs` | **new** — closed `[window]` config types, pure placement/fallback policy, and feature-gated `gtk4-layer-shell` surface binding isolated from the portable core |
| `src/email.rs` | **new** — opt-in email glance card config, unread-only `EmailSummary` model, `EmailSource` trait, bounded refresh/backoff state machine, and unit tests |
| `src/main.rs` | Apply card order/visibility and zero-card empty state in `render_dashboard`; call `layer_shell::configure_window` before `window.present()`; wire `DashboardData.email` and synthetic visual scenarios |
| `src/cli.rs` | Document `cards`, `[window]`, and `[email]` in `help_text()`; report layer-shell support in `run_doctor()`; update CLI schema tests |
| `Cargo.toml` | Add optional `layer-shell` feature and `gtk4-layer-shell` dependency (default off so portable builds remain unaffected) |
| `flake.nix` | Add `pkgs.gtk4-layer-shell` to `packages.default` and `devShells.default` `buildInputs` so `./scripts/native-env.sh` unconditionally provides it |
| `scripts/doctor.sh` | Report optional `gtk4-layer-shell-0` availability without failing standard tiled builds |
| `scripts/visual-test.sh` | Add `empty-cards` (s2) and `email-glance` (s6) to the headless Sway scenario loop (`:300`) and narrow 378 px capture list (`:386`) |
| `scripts/visual-layer-shell.sh` | **new** — headless Sway verification script for `--features layer-shell` edge reservation, tiled-placeholder shift, and PNG capture |
| `config.example.toml` | Document commented `cards`, `[window]` (opt-in layer-shell), and `[email]` blocks |
| `docs/guide.md` | Document card ordering/empty state, opt-in layer-shell mode with tiled fallback, and opt-in email glance card privacy bounds |

## Reuse

- `src/lib.rs:143` (`AppConfig`) and `src/lib.rs:173` (`parse_config_detailed`) — single closed-schema validation entry point (`#[serde(deny_unknown_fields)]`, `plain` error wrapper).
- `src/sensors.rs:7-78` (`SensorConfig`) — sibling pattern for `Option<Vec<_>>` where omitted = default and `Some(vec![])` = intentional empty selection, plus label length/control-char validation.
- `src/dashboard.rs:235, 248` (`card`, `unavailable`) — standard `Card` constructors for built-in and opt-in cards.
- `src/density.rs:30` (`density::plan`) — already accepts `cpu: Option<usize>` and empty `&[]` heights (`src/density.rs:127`).
- `src/main.rs:2341` (`render_dashboard`) and `src/main.rs:2606` (`merge_remote`) — existing card assembly, incremental subtree reconciliation, and stale-retention pattern.
- `src/main.rs:1461` (`visual_scenario`) — existing synthetic visual-test hook (`SIDESCOPE_VISUAL_SCENARIO`) driven by `scripts/visual-test.sh:300`.
- `scripts/visual-test.sh:1-80` — private D-Bus session, Nix GSettings schema lookup, and headless Sway startup harness to mirror in `scripts/visual-layer-shell.sh`.

## House style

- **Closed config tables:** Every deserialized config struct uses `#[serde(deny_unknown_fields)]`; unknown keys or invalid values fail startup (`src/lib.rs:173`).
- **Pure planning separated from GTK effects:** Keep card ordering, layer-shell fallback decisions, and email freshness/backoff transitions in pure functions under `src/lib.rs`, `src/layer_shell.rs`, and `src/email.rs` so they run under `cargo test --lib` without a display.
- **No runtime config writes:** Never write to `config.toml` from UI controls ([`sidebar.md`](./sidebar.md#non-goals)).

## Traps

- **`RENDER_CACHE` (`src/main.rs:41, 2359-2366`) skips full rebuilds only when the card ID sequence is unchanged.** Changing card order/visibility or dropping to zero cards must rebuild the non-chart children while preserving `chart-section` (`src/main.rs:2391`) when charts remain enabled.
- **`src/main.rs:2395` appends a `"No AI providers shown..."` footnote whenever `data.providers.is_empty()`.** In the zero-card empty state (`cards = []`), suppress that footnote so the user sees only the intentional zero-card empty state, not both messages stacked.
- **`fit_cards_layout` (`src/main.rs:2452`) looks up `"cpu"` by ID.** When `"cpu"` is hidden via `cards`, `cpu_index` is `None`; do not assume `"cpu"` is always present or non-empty.
- **`gtk4-layer-shell` must initialize before surface realization.** **Constraint:** call `init_layer_shell(&window)` before `window.present()` in `src/main.rs:445-560`, and check `gtk4_layer_shell::is_supported()` first so compositors without `wlr-layer-shell` (e.g. GNOME) fall back cleanly to an ordinary tiled window without warnings or panics.
- **Layer surfaces default to `KeyboardMode::None`.** Without `KeyboardMode::OnDemand`, keyboard shortcuts (`?`, `R`, `D`, `[`/`]`, `J`/`K` in `src/main.rs:253`) stop working in panel mode.
- **Email privacy boundary ([OQ-SS3](sidebar.md#decision-ledger)).** **Constraint:** `EmailSummary` and `CardMetric` must carry only `account_label`, `unread_count`, freshness/timestamp, and classified error state — never sender, subject, snippet, or credential fields.

## Tasks

### Task s1: Add card-order and visibility config and pure planner

- **After:** none
- **Seat:** build
- **Waits on questions:** none
- **Criteria:**
  - **c1:** `AppConfig` parses optional top-level `cards: Option<Vec<String>>` (`#[serde(deny_unknown_fields)]`), defaulting to `None` when omitted and `Some(vec![])` when empty. Unprefixed tokens must belong to the closed built-in/family set (`ai`, `cpu`, `ram`, `network`, `disk`, `sensors`, `weather`, `air`, `email`, `charts`); explicit AI provider entries use the `provider:<id>` prefix with a non-empty, non-whitespace-padded `<id>`. `parse_config_detailed` rejects empty/whitespace strings, duplicates, empty `provider:` IDs, and any unknown unprefixed token.
  - **c2:** Pure `order_and_filter_cards(providers: &[Card], local: &[Card], remote: &[Card], selection: Option<&[String]>) -> Vec<Card>` preserves the default order (`providers`, `local`, `remote`) when `selection` is `None`, returns an empty `Vec` when `selection` is `Some(&[])`, resolves built-in IDs (`cpu`, `ram`, `network`, `disk`, `sensors`, `weather`, `air`, `email`) from `local`/`remote`, resolves `provider:<id>` to matching `providers` cards (`card.id == id`), and expands `"ai"` to all remaining `providers` cards in their existing order without duplicating cards already emitted via `provider:<id>`. Pure `charts_visible(selection: Option<&[String]>) -> bool` returns `true` when `selection` is `None` or contains `"charts"`.
  - **c3:** Unit test `card_order_config_and_planner_filter_and_empty_state` in `src/lib.rs` and `./scripts/native-env.sh cargo clippy --all-targets -- -D warnings` pass.

- **Settled (do not re-open):**
  - Adjustable card order and visibility across built-in and opt-in families live in `config.toml`; invalid keys or values fail startup.
  - Omitting `cards` preserves the current default visibility and order (`providers`, `local`, `remote`, then `charts`).
  - `cards = []` is valid and selects zero cards (driving the intentional empty state in Task s2).
  - Existing `enabled` continues to filter/order AI provider cards; in `cards`, unprefixed tokens are strictly built-in/family IDs while explicit provider overrides use `provider:<id>` so unknown built-in tokens fail startup unambiguously.
- **Preconditions:** `git status --short` is clean; `./scripts/native-env.sh cargo test --lib config` passes on base.
- **Tests first:** Add to `src/lib.rs` (`mod tests` near `:1382`) and run `./scripts/native-env.sh cargo test --lib card_order_config` (red: `no field cards on type AppConfig`):

```rust
#[test]
fn card_order_config_and_planner_filter_and_empty_state() {
    assert!(parse_config("").unwrap().cards.is_none());
    assert_eq!(parse_config("cards = []").unwrap().cards.unwrap().len(), 0);

    let cfg = parse_config(
        r#"cards = ["weather", "provider:openai", "cpu", "ai", "disk", "charts"]"#,
    )
    .unwrap();
    assert_eq!(
        cfg.cards.as_deref(),
        Some(&[
            "weather".to_string(),
            "provider:openai".to_string(),
            "cpu".to_string(),
            "ai".to_string(),
            "disk".to_string(),
            "charts".to_string(),
        ][..])
    );

    for bad in [
        r#"cards = [""]"#,
        r#"cards = ["cpu", "cpu"]"#,
        r#"cards = ["cpu", "   "]"#,
        r#"cards = ["bogus"]"#,
        r#"cards = ["provider:"]"#,
        r#"cards = ["provider:   "]"#,
        r#"cards = ["provider: openai"]"#,
    ] {
        assert!(parse_config(bad).is_err(), "expected error for {bad}");
    }

    let providers = vec![
        dashboard::card("anthropic", "Claude", "", vec![]),
        dashboard::card("openai", "Codex", "", vec![]),
    ];
    let local = vec![
        dashboard::card("cpu", "CPU", "", vec![]),
        dashboard::card("disk", "Disk", "", vec![]),
    ];
    let remote = vec![dashboard::card("weather", "Weather", "", vec![])];

    let default_ids: Vec<_> =
        order_and_filter_cards(&providers, &local, &remote, None)
            .into_iter()
            .map(|c| c.id)
            .collect();
    assert_eq!(default_ids, vec!["anthropic", "openai", "cpu", "disk", "weather"]);
    assert!(charts_visible(None));

    let custom_ids: Vec<_> =
        order_and_filter_cards(&providers, &local, &remote, cfg.cards.as_deref())
            .into_iter()
            .map(|c| c.id)
            .collect();
    assert_eq!(custom_ids, vec!["weather", "openai", "cpu", "anthropic", "disk"]);
    assert!(charts_visible(cfg.cards.as_deref()));

    assert!(order_and_filter_cards(&providers, &local, &remote, Some(&[])).is_empty());
    assert!(!charts_visible(Some(&[])));
}
```

- **Change:**
  - `src/lib.rs:143` (`AppConfig`): add `pub cards: Option<Vec<String>>`.
  - `src/lib.rs:173` (`parse_config_detailed`): validate `config.cards` against the closed built-in/family set (`ai`, `cpu`, `ram`, `network`, `disk`, `sensors`, `weather`, `air`, `email`, `charts`) or `provider:<id>` (non-empty `<id>` with `id.trim() == id`), rejecting empty/whitespace entries, duplicates, and unknown tokens.
  - `src/lib.rs`: add `pub fn order_and_filter_cards(providers: &[Card], local: &[Card], remote: &[Card], selection: Option<&[String]>) -> Vec<Card>` and `pub fn charts_visible(selection: Option<&[String]>) -> bool`. Cheap and yours: exact error message strings in `parse_config_detailed`.
- **Gates:** `./scripts/native-env.sh cargo test --lib card_order_config` and `./scripts/native-env.sh cargo clippy --all-targets -- -D warnings`.
- **Fences:** Touch only `src/lib.rs` (tier-3 rule).
- **Commit message:** `feat(config): add card order and visibility selection planner`
- **Report:** Red test output, green gate outputs, and any cosmetic line drift.

### Task s2: Wire card ordering, visibility, and zero-card empty state into UI and docs

- **After:** s1
- **Seat:** build
- **Waits on questions:** none
- **Criteria:**
  - **c1:** `render_dashboard` (`src/main.rs:2341`) uses `order_and_filter_cards` with `config.cards`, hides `chart-section` when `!charts_visible(config.cards.as_deref())`, suppresses the `"No AI providers shown..."` footnote when zero cards are enabled, and renders an accessible zero-card empty state (`widget_name == "empty-dashboard-state"`) with `config.toml` guidance whenever zero cards (and zero visible charts) are enabled.
  - **c2:** Synthetic visual scenario `empty-cards` is wired in `visual_scenario` (`src/main.rs:1461`) and added to both the scenario loop (`scripts/visual-test.sh:300`) and the narrow 378 px capture list (`scripts/visual-test.sh:386`), rendering cleanly at 640 px and 378 px without GTK/Adwaita warnings.
  - **c3:** `src/cli.rs` (`help_text`), `config.example.toml`, and `docs/guide.md` document `cards` (built-in tokens, `provider:<id>`, and `cards = []`); `just check-ci` and `just test-visual` (capturing `empty-cards` at 640 px and 378 px, with direct PNG inspection) pass.

- **Settled (do not re-open):**
  - When zero cards are enabled, show an intentional empty state with configuration guidance pointing to `config.toml`, not a blank scroll pane or error banner.
  - Updating `cards` never writes to `config.toml` at runtime.
  - Omitted `cards` leaves existing layout and visual captures unchanged.
- **Preconditions:** Task s1 committed; `./scripts/native-env.sh cargo test --lib help_text_documents_config_path_and_schema` passes.
- **Tests first:** Update `help_text_documents_config_path_and_schema` (`src/cli.rs:330`) to assert `help.contains("cards")` and `help.contains("provider:")`, and add a unit test in `src/main.rs` asserting `DashboardData` with `card_order = Some(vec![])` produces the zero-card empty-state predicate (`true` when both ordered cards and visible charts are empty). Run `./scripts/native-env.sh cargo test --lib help_text_documents_config_path_and_schema` (red: missing `"cards"`).
- **Change:**
  - `src/main.rs:1452` (`DashboardData`): store `card_order: Option<Vec<String>>` populated from `config.cards.clone()`.
  - `src/main.rs:2341` (`render_dashboard`): replace the fixed `providers.chain(local).chain(remote)` with `order_and_filter_cards`; gate `sync_chart_section` on `charts_visible(data.card_order.as_deref())`; when `cards.is_empty()` and no chart cards are visible, skip the `"No AI providers shown..."` footnote and append an accessible empty-state `gtk::Box` (widget name `"empty-dashboard-state"`) naming `config.toml` and `cards`.
  - `src/main.rs:1461` (`visual_scenario`): add `"empty-cards"` clearing providers/local/remote/charts and setting `card_order = Some(vec![])`.
  - `scripts/visual-test.sh:300,386`: add `empty-cards` to the `for scenario in ...` loop (`:300`) and to the 378 px narrow-capture condition (`:386`).
  - `src/cli.rs:93` (`help_text`), `config.example.toml`, and `docs/guide.md`: document `cards` ordering/visibility, `provider:<id>`, and `cards = []`.
- **Gates:** `just check-ci`, plus `just test-visual` and inspect the generated `*-scenario-empty-cards-wide.png` and `*-scenario-empty-cards-narrow.png` PNGs directly to verify default captures are unchanged and `empty-cards` renders cleanly.
- **Fences:** Touch only `src/main.rs`, `src/cli.rs`, `scripts/visual-test.sh`, `config.example.toml`, and `docs/guide.md` (tier-3 rule).
- **Commit message:** `feat(ui): wire card ordering, visibility, and zero-card empty state`
- **Report:** Red test output, `just check-ci` output, and visual PNG inspection summary for `empty-cards` at 640 px and 378 px.

### Task s3: Add opt-in layer-shell window config and pure placement policy

- **After:** s1
- **Seat:** build
- **Waits on questions:** none
- **Criteria:**
  - **c1:** `AppConfig` parses optional `[window]` (`WindowConfig` in `src/layer_shell.rs`, `#[serde(deny_unknown_fields)]`) with `mode = "tiled"` (default) or `"layer-shell"`, `edge = "left" | "right"` (default `"left"`), `width` (default `640`, bounded `320..=1600`), and `exclusive_zone` (default `true`).
  - **c2:** Pure `resolve_window_mode(config: &WindowConfig, protocol_supported: bool) -> ResolvedWindowMode` always returns `Tiled` when `mode == WindowMode::Tiled` (including omitted `[window]`), returns `LayerShell { edge, width, exclusive_zone }` only when explicitly opted in and `protocol_supported == true`, and returns `TiledFallback { reason }` when opted in on an unsupported compositor.
  - **c3:** Unit test `window_config_defaults_to_tiled_and_validates_layer_shell_opt_in` in `src/lib.rs` and `./scripts/native-env.sh cargo clippy --all-targets -- -D warnings` pass.

- **Settled (do not re-open):**
  - Per [OQ-SS2](sidebar.md#decision-ledger), ordinary tiled Wayland window mode is the default; leaving `[window]` unset always launches an ordinary tiled window.
  - Layer-shell edge reservation is enabled only when explicitly opted in (`mode = "layer-shell"`), and falls back to ordinary tiled mode when the compositor does not support `wlr-layer-shell`.
  - Layer-shell policy stays isolated in `src/layer_shell.rs` so the portable core never depends on compositor-specific APIs.
- **Preconditions:** Task s1 committed; `./scripts/native-env.sh cargo test --lib config` passes.
- **Tests first:** Add to `src/lib.rs` (`mod tests`) and run `./scripts/native-env.sh cargo test --lib window_config` (red: `layer_shell` module and `AppConfig.window` undefined):

```rust
#[test]
fn window_config_defaults_to_tiled_and_validates_layer_shell_opt_in() {
    let default_cfg = parse_config("").unwrap();
    assert_eq!(default_cfg.window.mode, layer_shell::WindowMode::Tiled);
    assert_eq!(
        layer_shell::resolve_window_mode(&default_cfg.window, true),
        layer_shell::ResolvedWindowMode::Tiled
    );

    let panel_cfg = parse_config(
        r#"
        [window]
        mode = "layer-shell"
        edge = "right"
        width = 520
        exclusive_zone = true
        "#,
    )
    .unwrap();
    assert_eq!(
        layer_shell::resolve_window_mode(&panel_cfg.window, true),
        layer_shell::ResolvedWindowMode::LayerShell {
            edge: layer_shell::PanelEdge::Right,
            width: 520,
            exclusive_zone: true,
        }
    );
    assert!(matches!(
        layer_shell::resolve_window_mode(&panel_cfg.window, false),
        layer_shell::ResolvedWindowMode::TiledFallback { .. }
    ));

    for bad in [
        "[window]\nmode = \"floating\"",
        "[window]\nmode = \"layer-shell\"\nedge = \"top\"",
        "[window]\nmode = \"layer-shell\"\nwidth = 120",
        "[window]\nmode = \"layer-shell\"\nwidth = 4000",
        "[window]\nunknown = true",
    ] {
        assert!(parse_config(bad).is_err(), "expected error for {bad}");
    }
}
```

- **Change:**
  - `src/layer_shell.rs` (new): define `WindowMode`, `PanelEdge`, `WindowConfig`, `ResolvedWindowMode`, `WindowConfig::validate()`, and `resolve_window_mode()`.
  - `src/lib.rs`: export `pub mod layer_shell;`, add `#[serde(default)] pub window: layer_shell::WindowConfig` to `AppConfig`, and validate `config.window.validate()` in `parse_config_detailed`.
- **Gates:** `./scripts/native-env.sh cargo test --lib window_config` and `./scripts/native-env.sh cargo clippy --all-targets -- -D warnings`.
- **Fences:** Touch only `src/layer_shell.rs` and `src/lib.rs` (tier-3 rule).
- **Commit message:** `feat(window): add opt-in layer-shell config and fallback policy`
- **Report:** Red test output and green gate outputs.

### Task s4: Wire isolated gtk4-layer-shell opt-in mode, fallback, runtime test, and docs

- **After:** s3
- **Seat:** build
- **Waits on questions:** none
- **Criteria:**
  - **c1:** `Cargo.toml` adds an optional `layer-shell` feature with `gtk4-layer-shell`, and `flake.nix` adds `pkgs.gtk4-layer-shell` to `packages.default.buildInputs` and `devShells.default.buildInputs`. `src/layer_shell.rs` exposes `configure_window(window: &adw::ApplicationWindow, config: &WindowConfig) -> ResolvedWindowMode` that initializes layer-shell (edge anchors, `KeyboardMode::OnDemand`, namespace `"sidescope"`, exclusive zone via `auto_exclusive_zone_enable()` when `exclusive_zone == true` or `set_exclusive_zone(0)` when `false`) before `window.present()` only when opted in and supported, and logs a clear stderr notice on fallback.
  - **c2:** `src/main.rs` calls `layer_shell::configure_window(&window, &config.window)` before `window.present()`; default builds and omitted `[window]` keep ordinary tiled behavior unchanged.
  - **c3:** `scripts/visual-layer-shell.sh` launches the `--features layer-shell` binary under headless Sway with `[window]\nmode = "layer-shell"\nedge = "left"\nwidth = 640\nexclusive_zone = true` beside a tiled placeholder window, verifying zero GTK/Adwaita warnings, no tiled `Sidescope` tree node, tiled placeholder shifted to `x == 640` by the exclusive zone, and capturing `screenshots/layer-shell-left.png` for direct inspection.
  - **c4:** `src/cli.rs` (`help_text`, `run_doctor`), `scripts/doctor.sh`, `config.example.toml`, and `docs/guide.md` document `[window]` and optional layer-shell support; all default-feature and `--features layer-shell` gates pass unconditionally.

- **Settled (do not re-open):**
  - Layer-shell is strictly opt-in ([OQ-SS2](sidebar.md#decision-ledger)): ordinary tiled windows remain the default and never invoke `init_layer_shell`.
  - When layer-shell is requested on a compositor without `wlr-layer-shell` (or in a build without the `layer-shell` feature), Sidescope falls back cleanly to an ordinary tiled window rather than failing startup.
  - Keyboard shortcuts (`?`, `R`, `D`, `[`/`]`, `J`/`K`) remain reachable via `KeyboardMode::OnDemand`.
- **Preconditions:** Task s3 committed; `just check-ci` passes.
- **Tests first:** Update `help_text_documents_config_path_and_schema` (`src/cli.rs:330`) to assert `help.contains("[window]")` and `help.contains("layer-shell")`; add a unit test in `src/layer_shell.rs` verifying `resolve_window_mode` and the compiled-feature capability helper (`is_feature_enabled()`) return `TiledFallback` when layer-shell is unavailable and `LayerShell` when opted in and supported. Run `./scripts/native-env.sh cargo test --lib help_text_documents_config_path_and_schema` (red: missing `[window]`).
- **Change:**
  - `Cargo.toml`: add optional `gtk4-layer-shell` dependency behind `[features] layer-shell = ["dep:gtk4-layer-shell"]` (matching `gtk4 = "0.11"`).
  - `flake.nix`: add `pkgs.gtk4-layer-shell` to `buildInputs` in `packages.default` (`:16`) and `devShells.default` (`:40`) so `./scripts/native-env.sh` unconditionally provides `gtk4-layer-shell-0`.
  - `src/layer_shell.rs`: add `pub fn configure_window(window: &adw::ApplicationWindow, config: &WindowConfig) -> ResolvedWindowMode` with `#[cfg(feature = "layer-shell")]` calling `gtk4_layer_shell::is_supported()`, `init_layer_shell`, `set_namespace("sidescope")`, `set_layer(Layer::Top)`, `set_keyboard_mode(KeyboardMode::OnDemand)`, top/bottom + chosen left/right anchors, `set_default_width(width)`, and `auto_exclusive_zone_enable()` / `set_exclusive_zone(0)`.
  - `src/main.rs:445-560`: invoke `layer_shell::configure_window(&window, &config.window)` right after building `window` and before `window.present()`.
  - `scripts/visual-layer-shell.sh` (new): mirror `scripts/visual-test.sh:1-80` private D-Bus + headless Sway setup; write `[window]\nmode = "layer-shell"\nedge = "left"\nwidth = 640\nexclusive_zone = true\n` to `$XDG_CONFIG_HOME/sidescope/config.toml`; launch `"$BIN" --report "$ROOT/tests/fixtures/usage.json"` plus a tiled placeholder window; assert zero `panicked|CRITICAL|Gtk-WARNING|Adwaita-WARNING` lines, zero tiled `Sidescope` nodes in `swaymsg -t get_tree`, placeholder `.rect.x == 640`, and capture `screenshots/layer-shell-left.png` with `grim`.
  - `src/cli.rs`, `scripts/doctor.sh`, `config.example.toml`, and `docs/guide.md`: document `[window]` opt-in, compositor caveats (output-scoped vs workspace-scoped), and GNOME tiled fallback.
- **Gates:**
  - `just check-ci` (default features without `layer-shell`)
  - `./scripts/native-env.sh cargo clippy --all-targets --features layer-shell -- -D warnings`
  - `./scripts/native-env.sh cargo test --features layer-shell`
  - `./scripts/native-env.sh cargo build --features layer-shell && ./scripts/native-env.sh bash scripts/visual-layer-shell.sh` (and inspect `screenshots/layer-shell-left.png` directly)
  - `just test-visual` (default tiled mode unchanged)
- **Fences:** Touch only `Cargo.toml`, `Cargo.lock`, `flake.nix`, `src/layer_shell.rs`, `src/main.rs`, `src/cli.rs`, `scripts/doctor.sh`, `scripts/visual-layer-shell.sh`, `config.example.toml`, and `docs/guide.md` (tier-3 rule).
- **Commit message:** `feat(wayland): add opt-in gtk4-layer-shell edge panel mode with tiled fallback`
- **Report:** Red test output, `just check-ci` output, `--features layer-shell` clippy/test/visual outputs, and direct PNG inspection summary.

### Task s5: Add opt-in email glance card model, privacy boundary, and refresh state machine

- **After:** s3
- **Seat:** build
- **Waits on questions:** none
- **Criteria:**
  - **c1:** `AppConfig` parses optional `[email]` (`EmailConfig` in `src/email.rs`, `#[serde(deny_unknown_fields)]`) with `accounts: Vec<EmailAccountConfig>` (`label` non-empty <= 80 chars, no control chars; `refresh_seconds` default `300`, minimum `60`), rejecting any credential-like keys (`password`, `token`, `secret`, `oauth`) via `deny_unknown_fields`.
  - **c2:** `EmailSummary` stores only `account_label: String`, `unread_count: u64`, and `fetched_at_unix: i64`; `EmailTracker::apply_sample` enforces explicit error classification (`AuthFailed`, `PermissionDenied`, `RateLimited`, `Offline`, `ParseError`), retains the last successful unread count as `CardState::Stale` on failure, and applies bounded exponential backoff without hammering a failing source.
  - **c3:** Unit test `email_config_and_state_machine_enforce_unread_only_privacy_and_stale_retention` in `src/lib.rs` and `./scripts/native-env.sh cargo clippy --all-targets -- -D warnings` pass.

- **Settled (do not re-open):**
  - Per [OQ-SS3](sidebar.md#decision-ledger), the email card displays **account label and unread count only** — never sender, subject, or message previews.
  - Email is opt-in and inactive when `[email]` is omitted.
  - No credentials in `config.toml`, logs, fixtures, or card output (`P5`).
  - Failed refreshes retain the last successful unread count labeled stale; auth/permission/rate-limit/offline/parse failures stay distinguishable; minimum refresh interval prevents hammering a provider ([`sidebar.md`](./sidebar.md#state-ownership-and-refresh-cadences)).
- **Preconditions:** Task s3 committed; `./scripts/native-env.sh cargo test --lib config` passes.
- **Tests first:** Add to `src/lib.rs` (`mod tests`) and run `./scripts/native-env.sh cargo test --lib email_config` (red: `email` module and `AppConfig.email` undefined):

```rust
#[test]
fn email_config_and_state_machine_enforce_unread_only_privacy_and_stale_retention() {
    assert!(parse_config("").unwrap().email.is_none());

    let cfg = parse_config(
        r#"
        [email]
        refresh_seconds = 300
        accounts = [
          { label = "Work" },
          { label = "Personal" },
        ]
        "#,
    )
    .unwrap();
    let email_cfg = cfg.email.as_ref().unwrap();
    assert_eq!(email_cfg.accounts.len(), 2);
    assert_eq!(email_cfg.refresh_seconds, 300);

    for bad in [
        "[email]\nrefresh_seconds = 10\naccounts = [{ label = \"Work\" }]",
        "[email]\naccounts = [{ label = \"\" }]",
        "[email]\naccounts = [{ label = \"Work\" }, { label = \"Work\" }]",
        "[email]\naccounts = [{ label = \"Work\", password = \"secret\" }]",
        "[email]\naccounts = [{ label = \"Work\", token = \"abc\" }]",
    ] {
        assert!(parse_config(bad).is_err(), "expected error for {bad}");
    }

    let mut state = email::EmailTracker::new(email_cfg);
    let ok_card = state.apply_sample(
        vec![
            Ok(email::EmailSummary {
                account_label: "Work".into(),
                unread_count: 4,
                fetched_at_unix: 1_700_000_000,
            }),
            Ok(email::EmailSummary {
                account_label: "Personal".into(),
                unread_count: 0,
                fetched_at_unix: 1_700_000_000,
            }),
        ],
        1_700_000_000,
    );
    assert_eq!(ok_card.id, "email");
    assert_eq!(ok_card.state, CardState::Ready);
    assert_eq!(ok_card.metrics.len(), 2);
    assert_eq!(ok_card.metrics[0].label, "Work");
    assert_eq!(ok_card.metrics[0].value, "4 unread");
    assert_eq!(ok_card.metrics[1].value, "0 unread");

    let stale_card = state.apply_sample(
        vec![
            Err(email::EmailError::AuthFailed),
            Ok(email::EmailSummary {
                account_label: "Personal".into(),
                unread_count: 1,
                fetched_at_unix: 1_700_000_300,
            }),
        ],
        1_700_000_300,
    );
    assert_eq!(stale_card.state, CardState::Stale);
    assert_eq!(stale_card.metrics[0].value, "4 unread (stale)");
    assert!(stale_card.note.contains("Authentication"));
    assert_eq!(stale_card.metrics[1].value, "1 unread");
}
```

- **Change:**
  - `src/email.rs` (new): define `EmailConfig`, `EmailAccountConfig`, `EmailSummary`, `EmailError`, `EmailSource` trait (`fn fetch(&self, account: &EmailAccountConfig) -> Result<EmailSummary, EmailError>`), `EmailTracker` (per-account stale retention, `next_refresh_delay` with bounded backoff capped at 3600 s, and `demo_card()` for synthetic captures).
  - `src/lib.rs`: export `pub mod email;`, add `pub email: Option<email::EmailConfig>` to `AppConfig`, and validate `email.validate()` in `parse_config_detailed`.
- **Gates:** `./scripts/native-env.sh cargo test --lib email_config` and `./scripts/native-env.sh cargo clippy --all-targets -- -D warnings`.
- **Fences:** Touch only `src/email.rs` and `src/lib.rs` (tier-3 rule).
- **Commit message:** `feat(email): add unread-only glance card model and refresh state machine`
- **Report:** Red test output and green gate outputs.

### Task s6: Wire opt-in email glance card into dashboard UI, synthetic demo, and docs

- **After:** s2, s5
- **Seat:** build
- **Waits on questions:** none
- **Criteria:**
  - **c1:** `src/main.rs` wires optional `config.email` into `DashboardData.remote` (showing an explicit unavailable state noting no provider backend is connected yet when `[email]` is configured without a live backend, and showing nothing when `[email]` is omitted).
  - **c2:** Synthetic visual scenario `email-glance` is wired in `visual_scenario` (`src/main.rs:1461`) and added to both the scenario loop (`scripts/visual-test.sh:300`) and the narrow 378 px capture list (`scripts/visual-test.sh:386`), rendering `email::demo_card()` (account label + unread count only) cleanly at 640 px and 378 px without GTK/Adwaita warnings.
  - **c3:** `src/cli.rs` (`help_text`), `config.example.toml`, and `docs/guide.md` document `[email]` and its unread-only privacy boundary; `just check-ci` and `just test-visual` (capturing `email-glance` at 640 px and 378 px, with direct PNG inspection) pass.

- **Settled (do not re-open):**
  - Omitted `[email]` produces no email card and no network/credential activity.
  - Only account label, unread count, freshness, and classified error state ever render on the card ([OQ-SS3](sidebar.md#decision-ledger)).
  - Live remote email transport (IMAP/JMAP/OAuth/credential store) is **not** wired here; it waits on the provider investigation and threat review recorded in [`sidebar.md`](sidebar.md#what-is-deliberately-unresolved).
- **Preconditions:** Tasks s2 and s5 committed; `just check-ci` passes.
- **Tests first:** Update `help_text_documents_config_path_and_schema` (`src/cli.rs:330`) to assert `help.contains("[email]")` and add a unit test in `src/email.rs` verifying `demo_card()` has `id == "email"` and contains only unread counts with no sender/subject strings. Run `./scripts/native-env.sh cargo test --lib help_text_documents_config_path_and_schema` (red: missing `[email]`).
- **Change:**
  - `src/main.rs:664-682`: when `config.email.is_some()` in live mode, append an explicit `Unavailable` `"email"` card stating that `[email]` is configured and awaiting a verified provider backend; when `None`, emit nothing.
  - `src/main.rs:1461` (`visual_scenario`): add `"email-glance"` appending `email::demo_card()` to `data.remote`.
  - `scripts/visual-test.sh:300,386`: add `email-glance` to the `for scenario in ...` loop (`:300`) and to the 378 px narrow-capture condition (`:386`).
  - `src/cli.rs:123` (`help_text`), `config.example.toml`, and `docs/guide.md`: document `[email]`, the unread-only privacy contract, and that credentials never belong in `config.toml`.
- **Gates:** `just check-ci`, plus `just test-visual` and inspect the generated `*-scenario-email-glance-wide.png` and `*-scenario-email-glance-narrow.png` PNGs directly to verify `email-glance` renders cleanly without clipping or GTK warnings.
- **Fences:** Touch only `src/main.rs`, `src/email.rs`, `src/cli.rs`, `scripts/visual-test.sh`, `config.example.toml`, and `docs/guide.md` (tier-3 rule).
- **Commit message:** `feat(email): wire opt-in email glance card UI, demo scenario, and docs`
- **Report:** Red test output, `just check-ci` output, and visual PNG inspection summary for `email-glance` at 640 px and 378 px.

## Ships with

- **Unit tests:**
  - `src/lib.rs`: `card_order_config_and_planner_filter_and_empty_state`, `window_config_defaults_to_tiled_and_validates_layer_shell_opt_in`, `email_config_and_state_machine_enforce_unread_only_privacy_and_stale_retention`.
  - `src/layer_shell.rs`: `resolve_window_mode` across tiled default, opt-in supported, and opt-in unsupported fallback, plus compiled-feature checks run under both default features and `--features layer-shell`.
  - `src/email.rs`: `EmailTracker` stale retention, backoff cap, and `demo_card()` privacy invariant.
  - `src/cli.rs`: `help_text_documents_config_path_and_schema` updated for `cards`, `[window]`, and `[email]`.
- **Visual / UI integration:**
  - `just test-visual` in headless Sway covering default captures plus `empty-cards` and `email-glance` scenarios at 640 px and 378 px; inspect the generated PNGs directly.
  - `./scripts/native-env.sh cargo build --features layer-shell && ./scripts/native-env.sh bash scripts/visual-layer-shell.sh` in headless Sway verifying opt-in layer-shell edge reservation and `screenshots/layer-shell-left.png`.
- **Docs and schema surfaces:** `src/cli.rs` (`help_text`, `run_doctor`), `scripts/doctor.sh`, `config.example.toml`, and `docs/guide.md`.
- **Norms:** `just check-ci` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `scripts/test-*.sh`).
- **Cheap and yours:** exact empty-state copy pointing to `config.toml`, exact validation error strings, and synthetic account labels/counts in `email::demo_card()`.
- **Stop and ask:**
  - Selecting a concrete remote email transport (IMAP/JMAP/OAuth/Maildir) or platform credential store — requires the provider investigation and threat review in [`sidebar.md`](sidebar.md#what-is-deliberately-unresolved).
  - Running host-desktop PSS/CPU benchmarks and host-font/screen-reader accessibility audits — requires the owner's host Sway workstation outside this jail.
  - Making layer-shell the default mode or adding Sway IPC workspace-tracking — contradicts [OQ-SS2](sidebar.md#decision-ledger) and `P6`.

## Don't

- Don't add a runtime `config.toml` writer or settings dialog that mutates user config ([`sidebar.md`](./sidebar.md#non-goals)).
- Don't make `gtk4-layer-shell` a mandatory runtime link for tiled users or call `init_layer_shell` when `[window].mode` is unset ([OQ-SS2](sidebar.md#decision-ledger)).
- Don't add sender, subject, snippet, or credential fields to `EmailConfig`, `EmailSummary`, logs, or fixtures ([OQ-SS3](sidebar.md#decision-ledger), `P5`).
- Don't claim host memory superiority or host accessibility compliance from headless Sway captures ([`sidebar.md`](./sidebar.md#risks-and-evidence-gates)).
