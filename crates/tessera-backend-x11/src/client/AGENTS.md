# crates/tessera-backend-x11/src/client

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The two parts of the X client seam declared in `../client.rs`.

## Key Files
| File | Description |
|---|---|
| `batch.rs` | Batched reads of window state. |
| `controller.rs` | The geometry controller and the window lifecycle tracking. |
| `controller/geometry_controller.rs` | Geometry request and frame-extents reconciliation |

## Subdirectories
| Directory | Purpose |
|---|---|
| `batch/` | Cookie collection, read cache and transport (see `batch/AGENTS.md`) |
| `controller/` | The X side of geometry requests and window lifecycle: it supplies observed extents and instants to the shared frame ledger in `tessera-backend`; `../controller.rs` still debounces map/unmap (known deviation: the rule belongs in `tessera-backend`) |

## For AI Agents

### Working In This Directory
- A change to a batched read goes to `batch/`. A change to frame reconciliation goes to `controller/`.
- `controller/`: Timing constants and the frame verdict live in `tessera_backend::timing` and `tessera_backend::FrameRequestLedger`; do not add local copies here.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib --test src_units`

## Manual Notes
