# crates/tessera-ui-iced/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Integration tests and live session checks of the iced provider.

## Key Files
| File | Description |
|---|---|
| `layout_invariants.rs` | Every Preferences page keeps the layout invariants and reading order; needs no display. |
| `provider_core_values.rs` | The mirror shows the values the core holds, also after a refusal or Escape. |
| `rows_conform.rs` | The iced profile matches the shared rows table. |
| `window_contract.rs` | The window state obeys the core `WindowController`. |
| `a11y_live.rs` | Drives the real window through the OS accessibility API. Exit 0 PASS, 1 FAIL, 3 UNRUN. |
| `preferences_live.rs` | Opens the live Preferences window and holds it for capture. On Linux `--ignored pro_withdrawal` ends Pro behind a window of another process, on a private X11 display with a window manager and `xterm`. |
| `preferences_tour.rs` | Shows every page on the live display and can capture each one. |
| `smoke_hud_live.rs` | The live HUD window has no frame, stays on top, takes no focus and is click-through; a real click beside the card reaches the window below. On Windows `--ignored card_room` clicks over a window of another process. |
| `smoke_tray_live.rs` | Live tray and notifier, read back from the platform registry. On macOS `--ignored app_start` starts as `--preferences` does: the first turn opens the window, and the status item made before the loop is there. |

## For AI Agents
- The live files are `harness = false`, `test = false` custom harnesses; run each with `cargo test --locked -p tessera-ui-iced --test <name>` in a session. UNRUN is never a pass. On macOS each one takes the focus, so it runs only with `TESSERA_DISPOSABLE_DESKTOP=1`, on a desktop where nobody works.
- All other targets run with `cargo nextest run --locked -p tessera-ui-iced`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
