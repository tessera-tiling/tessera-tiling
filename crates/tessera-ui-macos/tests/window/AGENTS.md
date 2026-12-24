# crates/tessera-ui-macos/tests/window

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Preferences window behavior.

## Key Files
| File | Description |
|---|---|
| `accent_well_click.rs` | A click on the accent well, sent inside the process, opens the colour panel; a picked colour reaches the settings. |
| `dock_while_prefs.rs` | App is regular (Dock, Cmd-Tab) while Preferences is on screen. |
| `header_unreadable_refresh.rs` | Unreadable-windows warning follows the session. |
| `invisible_windows.rs` | A hidden window that takes the real mouse fails the run. |
| `preferences_open_failures.rs` | Open actions report failures. Own target `preferences_open_failures`. |
| `preferences_rebuild_collapse.rs, preferences_rebuild_collapse_support.rs` | Rebuild with a different set of rows. |
| `preferences_scroll_overflow.rs` | Scrollable area measured on live views. |
| `preferences_sheet_reload.rs` | Reload waits for open sheets. |
| `preferences_surface.rs` | Card and page surfaces. |
| `preferences_window_frame.rs, preferences_window_frame_support_1.rs, preferences_window_frame_support_2.rs` | Large realistic session and frame. |
| `preferences_window_stacking.rs` | Stacks like any other window; HUD above. |
| `prefs_idle_layout.rs` | Unchanged session does not touch the page. |
| `prefs_single_window.rs` | One window while open. |
| `shell_from_core_tree.rs` | Shows state of `ShellState`. |
| `window_contract.rs` | The native window obeys the window contract of the kit as the reference does. |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos --test preferences_open_failures`; the others are cases of `native_views` (`tests/native_views.rs`, `harness = false`, `test = false`).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
