# crates/tessera-ui-windows/tests/smoke_winui

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Live Windows tests of WinUI, UI Automation, HUD and tray. `../smoke_winui.rs` builds them as one binary.

## Key Files
| File | Description |
|---|---|
| `count_live.rs` | The number of main windows under the real pointer and keyboard moves two windows of the test and is saved for the monitor in use |
| `hud_area.rs` | Helper, no tests: finds the HUD card windows of this process |
| `hud_card_core.rs` | The HUD card sits and wraps as the core says |
| `narrow_winui.rs` | Compact navigation on the real window |
| `surface_hud_stacking.rs` | The HUD card is painted, named and stacked as the core says |
| `tray_accent_capture.rs` | Holds the tray popup open for a screen capture |
| `tray_explorer_restart.rs` | The tray icon returns after Explorer restarts |
| `tray_tooltip_locale.rs` | The tray tooltip follows state, layout and language |
| `undo_live.rs` | Undo of the gap puts two windows of the test, the number box and the file back, over the real session |
| `winui_about.rs` | The About card: vertical centering of the copy button, and the application mark |
| `winui_areas_window_row.rs` | Areas page: two-line window rows and wrapped cards when compact, aligned cards of mixed monitors |
| `winui_contrast_theme.rs` | The open window, a new notice and the shortcuts panel follow a contrast theme on and off |
| `winui_headings.rs` | Rules page titles are UI Automation headings |
| `winui_layouts_main_size.rs` | The "Main area size" slider and value |
| `winui_layouts_matrix.rs` | Gallery grid, licence fold and rules verdict in both appearances and widths |
| `winui_layouts_press.rs` | Each layout card control sends its change for the shown monitor |
| `winui_mouse_link.rs` | The "Edit in Shortcuts" link keeps its arrow at narrow width |
| `winui_page_states.rs` | In pt-BR: the window move toast, the sidebar line, the layout cycle hint and the "each side" strip |
| `winui_pages_live.rs` | Compact Shortcuts page, shortcut recorder, theme and accent pickers, and generic row values |
| `winui_radio_help.rs` | Radio help lines align with the radio label |
| `winui_reload_live.rs` | A service reload keeps page, scroll and focus |
| `winui_reorder_live.rs` | A real mouse drag saves the layout cycle order |
| `winui_rules_no_areas.rs` | The Rules page on a system without areas |
| `winui_search_keys.rs` | Ctrl+K and Return in the search field with real keys, wide and narrow, with a recorder and with a question |
| `winui_smoke.rs` | The provider opens the window; close hides it |

## For AI Agents
- Declare a new module in `../smoke_winui.rs`.
- Needs a Windows desktop session: `cargo nextest run --locked --profile tier4 --run-ignored only -p tessera-ui-windows --test smoke_winui`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
