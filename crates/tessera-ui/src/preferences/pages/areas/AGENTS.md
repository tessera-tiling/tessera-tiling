# crates/tessera-ui/src/preferences/pages/areas

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the Areas and windows page tree (`../areas.rs`).

## Key Files
| File | Description |
|---|---|
| `area_cards.rs` | The area cards: names, destinations and miniatures |
| `board.rs` | The board of areas and its layout |
| `monitors.rs` | The monitor tabs and selector |
| `windows.rs` | The list of windows |
| `moves.rs` | The selection bar, moving windows between areas and the toast that follows |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_areas::/)) or (binary(=ui_c) and test(/^pages_areas_state::/))'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
