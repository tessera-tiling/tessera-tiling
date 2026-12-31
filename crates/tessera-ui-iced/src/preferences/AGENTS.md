# crates/tessera-ui-iced/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Parts of the Preferences window host (`../preferences.rs`).

## Key Files
| File | Description |
|---|---|
| `measure.rs` | The size each node draws at, given to the solver before iced lays out. |
| `search.rs` | The keys that start the search and the result Return opens. |
| `integration.rs` | The integration change that runs beside the open window, and the turn of the loop that reads it. |
| `sheet.rs` | The dialog window: a question of the core or the sheet of the page. |
| `snapshot.rs` | Renders the window off-screen with tiny-skia, without a display, and checks the pixels. Test builds only. |
| `tests.rs` | Tests of measuring and of the drawn window shell, sidebar and rows. |
| `shell.rs` | The tree of the window shell and the search options |
| `welcome.rs` | The Welcome window |
| `snapshot/agents.rs` | Off-screen check of the AI agents page |

## For AI Agents
- `cargo nextest run --locked -p tessera-ui-iced preferences`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
