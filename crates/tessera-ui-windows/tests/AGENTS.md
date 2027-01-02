# crates/tessera-ui-windows/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of the WinUI provider. Two kinds: host-neutral tests (pure peers, page layout, contracts) that run on any host, and live-window tests that open the real WinUI window, tray popup or HUD and need a Windows desktop session. Live files start with `#![cfg(windows)]`, so they are empty (UNRUN) elsewhere.

## Key Files
| File | Description |
|---|---|
| `peer_factory.rs` | Control class per node kind, peer conformance, and (Windows only) every swept page against the layout invariants. |
| `winui_provider_contract.rs`, `winui_dialogs.rs`, `winui_pages.rs`, `winui_rows_conform.rs`, `winui_rules_switch.rs`, `winui_autostart_switch.rs` | Host-neutral: control class per node kind, provider contract, dialogs as `ContentDialog`, page trees. |
| `page_paint.rs`, `headings_uia.rs`, `missing_capabilities.rs`, `windows_saved_toast.rs`, `no_preferences_window.rs` | Host-neutral: page layouts, heading levels, About-only capability reasons, the "Saved." toast, no legacy Preferences window. |
| `prefs_metrics.rs` | `PrefsMetrics`: the indents of the radio column and row title. |
| `winui_chrome.rs`, `winui_banner.rs`, `winui_notices.rs`, `winui_content_dialog.rs`, `winui_rule_dialog_focus.rs`, `winui_nav_badge.rs`, `winui_row_spacing.rs` | Live window tests (`cfg(windows)`), driven through UI Automation. |
| `winui_areas_compact.rs`, `winui_min_width_longest_locale.rs` | Live layout and size tests (`cfg(windows)`). |
| `winui_row_spacing/row_lines.rs` | Live: the widths, the gaps and the cards the core gives the parts of a row, included by `winui_row_spacing.rs` (`cfg(windows)`) |
| `tray_popup_menu.rs`, `wake_registration.rs`, `winui_toast_native.rs` | Live tray, wake trigger and toast tests (`cfg(windows)`). |
| `surface_hud_stacking.rs` | Host-neutral: the core stacks the HUD above other windows and Preferences normally. |
| `provider_core_values.rs` | Provider conformance against the core's decisions, cycle rows included; `cfg(windows)`. |
| `smoke_winui.rs` | Tier 4 binary that declares the live modules in `smoke_winui/` (`cfg(windows)`) |
| `live_winui_contributed_refused.rs` | Live: a refused text on a contributed page keeps the text and focus and is announced (`cfg(windows)`) |
| `winui_autostart_live.rs` | Live "Start at login" switch through UI Automation (`cfg(windows)`) |
| `preview_accent.rs` | The layout picture takes the user accent |
| `window_contract.rs` | The WinUI window host obeys the core `WindowController` |
| `winui_window_controller.rs` | Host-neutral behavior of the `WindowController` integration |

## Subdirectories
| Directory | Purpose |
|---|---|
| `common/` | Fixtures the integration tests share, included by `mod common;` in the test targets under `tests/` (not a test target itself). Each test binary uses a subset, hence `#![allow(dead_code)]`. `witness.rs` (a window of another process in front) is not in `mod.rs`: a binary that needs it includes it by `#[path]` |
| `smoke_winui/` | Live Windows tests of WinUI, UI Automation, HUD, tray and the folder dialog. `smoke_winui.rs` builds them as one binary |
| `peer_factory/` | The languages of the swept pages. `peer_factory.rs` builds it |
| `winui_chrome/` | The painted fills of the first window. `winui_chrome.rs` builds it with its own cases as one binary |
| `winui_nav_badge/` | The painted failure tag of a custom layout, and the badge of the selected row in a window without focus. `winui_nav_badge.rs` builds them with the badge cases as one binary |
| `src_units/` | Test binary for behaviour of the crate modules through its public API |

## For AI Agents

### Working In This Directory
- Tests check behaviour of Tessera's own code, not documentation, packaging or source text.
- A test that needs a desktop must be `#![cfg(windows)]` and state in its header that off Windows it is UNRUN; do not mark it passing elsewhere.
- The test programs have no manifest: a live window needs the Windows App Runtime framework package that `RUNTIME_VERSION` of `windows-reactor-pre` names, or a newer one, installed on the machine. Without it an error box waits and the test hangs; the profile `tier3` stops it after three minutes.
- Each top-level `*.rs` here is its own test target.
- `common/`: Keep Win32 helpers behind `#[cfg(windows)]` in `mod.rs`. Restore any system setting a helper changes (the work area) when the guard drops.
- `smoke_winui/`: Declare a new module in `smoke_winui.rs`. Needs a Windows desktop session: `cargo nextest run --locked --profile tier4 --run-ignored only -p tessera-ui-windows --test smoke_winui`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-windows` (host-neutral part on any host). A single target: `cargo nextest run --locked -p tessera-ui-windows --test <file-stem>`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support` (conformance), `tessera-app-test-support` (the live Undo scenario, `cfg(windows)`), `tessera-ui-platform-windows`, `tessera-ui-tables`, `tessera-core`, `tessera-i18n`, `tessera-settings`.

### External
`windows` (live tests), `windows-reactor` with its `test` feature, `tracing-subscriber`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
