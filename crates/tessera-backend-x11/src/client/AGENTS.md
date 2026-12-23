# crates/tessera-backend-x11/src/client

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The two parts of the X client seam declared in `../client.rs`.

## Key Files
| File | Description |
|---|---|
| `batch.rs` | Batched reads of window state. |
| `controller.rs` | The geometry controller and the window lifecycle tracking. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `batch/` | Cookie collection, read cache and transport (see `batch/AGENTS.md`) |
| `controller/` | Geometry reconciliation (see `controller/AGENTS.md`) |

## For AI Agents

### Working In This Directory
A change to a batched read goes to `batch/`. A change to frame reconciliation goes to `controller/`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib --test src_units`

## Manual Notes
