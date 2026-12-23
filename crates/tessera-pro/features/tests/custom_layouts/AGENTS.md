# crates/tessera-pro/features/tests/custom_layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `custom_layouts` target: the engine behind the custom-layout port and the session that drives it.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; `extends` runs only on Unix |
| `custom_layout_status.rs` | Whether each script loads, as the Layouts page shows it |
| `dispatch.rs` | Custom layouts through session commands, tray and licence |
| `engine.rs` | Script discovery and the inputs a layout receives |
| `errors.rs` | Failures as the user reads them, and worker problems as command detail |
| `extends.rs` | The `extends` contract from a `.js` file to window geometry, with the real worker engine and no IPC |
| `per_monitor.rs` | A separate script and state for each monitor |
| `relayout.rs` | Relayout after a tick without inventory or after a script edit |
| `scaffold.rs` | `layout new` writes a script that `layout check` accepts |
| `script_selection.rs` | Selection of scripts by key and refusal of bad keys; there is no Scripts preferences section |
| `startup.rs` | Discovery when a session opens and the choice kept across a restart |
| `wakeup.rs` | What the controller loop sleeps on while an evaluation runs |

## For AI Agents
- `cargo nextest run --locked -p tessera-pro --test custom_layouts`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
