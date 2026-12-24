# crates/tessera-backend-x11/tests/src_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `src_units` target: session internals against a scripted X server.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Declares the modules. |
| `scripted_x.rs` | Uses `tessera_backend_x11::scripted_x` and adds a hand-advanced clock and the ordinary window state. |
| `session_drain.rs`, `session_settle.rs`, `session_sticky.rs` | Check the event drain, the settle of requests in flight and sticky requests. |
| `session_inspect.rs`, `session_output_cache.rs`, `session_randr.rs` | Check the inspection dump, the output cache wiring and the RandR read path. |
| `keymap_claim.rs`, `worker.rs` | Check the shortcut worker. |
| `unread_shortcut_list.rs` | Checks that the keys are taken also when the desktop's shortcuts cannot be read. |

## For AI Agents

### Working In This Directory
`scripted_x.rs` is also compiled into the `contract` target. No display is needed.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --test src_units`

## Manual Notes
