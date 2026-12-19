# crates/tessera-app/src/wiring/placement

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Where a window or the HUD sits.

## Key Files
| File | Description |
|---|---|
| `open_windows.rs` | The open windows the rule editors offer (`open_windows_model`) and the wording of a backend error the editors show. |

## For AI Agents

### Working In This Directory
HUD geometry is computed in `tessera-core`; keep only the call here.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test preferences ui_and_parity::` (`hud_placement`, `hud_place_wm`, `hud_window_count`); `cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`open_windows_model`).

## Dependencies

### Internal
`tessera_core`, `tessera_backend`, `super` (the session).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
