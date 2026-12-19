# crates/tessera-ui-windows/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Integration tests of the WinUI provider. Two kinds: host-neutral tests (pure peers, page layout, contracts) that run on any host, and live-window tests that open the real WinUI window, tray popup or HUD and need a Windows desktop session. Live files start with `#![cfg(windows)]`, so they are empty (UNRUN) elsewhere.

## Key Files
| File | Description |
|---|---|
| `peer_factory.rs` | Control class per node kind, peer conformance, and (Windows only) every swept page against the layout invariants. |
| `winui_provider_contract.rs`, `winui_dialogs.rs`, `winui_pages.rs`, `winui_rows_conform.rs`, `winui_rules_switch.rs`, `winui_autostart_switch.rs` | Host-neutral: control class per node kind, provider contract, dialogs as `ContentDialog`, page trees. |
| `page_paint.rs`, `headings_uia.rs`, `missing_capabilities.rs`, `windows_saved_toast.rs`, `no_preferences_window.rs` | Host-neutral: page layouts, heading levels, About-only capability reasons, the "Saved." toast, no legacy Preferences window. |
| `prefs_metrics.rs` | The row title weight of `PrefsMetrics`. |
| `winui_smoke.rs`, `winui_chrome.rs`, `winui_about.rs`, `winui_banner.rs`, `winui_notices.rs`, `winui_content_dialog.rs`, `winui_rule_dialog_focus.rs`, `winui_mouse_link.rs`, `winui_nav_badge.rs`, `winui_headings.rs`, `winui_row_spacing.rs`, `winui_reload_live.rs`, `winui_reorder_live.rs` | Live window tests (`cfg(windows)`), driven through UI Automation. |
| `winui_areas_compact.rs`, `winui_areas_window_row.rs`, `winui_layouts_main_size.rs`, `winui_layouts_matrix.rs`, `winui_min_width_longest_locale.rs`, `narrow_winui.rs` | Live layout and size tests (`cfg(windows)`). |
| `tray_popup_menu.rs`, `tray_accent_capture.rs`, `surface_hud_stacking.rs`, `hud_card_core.rs`, `wake_registration.rs`, `winui_toast_native.rs` | Live tray, HUD, wake trigger and toast tests (`cfg(windows)`). |
| `provider_core_values.rs` | Provider conformance against the core's decisions, cycle rows included; `cfg(windows)`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `common/` | Shared fixtures, included with `mod common;` (see `common/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Tests check behaviour of Tessera's own code, not documentation, packaging or source text.
- A test that needs a desktop must be `#![cfg(windows)]` and state in its header that off Windows it is UNRUN; do not mark it passing elsewhere.
- Each top-level `*.rs` here is its own test target.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-windows` (host-neutral part on any host). A single target: `cargo nextest run --locked -p tessera-ui-windows --test <file-stem>`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support` (conformance), `tessera-ui-platform-windows`, `tessera-ui-tables`, `tessera-core`, `tessera-i18n`, `tessera-settings`.

### External
`windows` (live tests).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
