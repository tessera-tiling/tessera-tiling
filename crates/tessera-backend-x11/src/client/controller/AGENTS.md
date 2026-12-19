# crates/tessera-backend-x11/src/client/controller

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The X side of geometry requests and window lifecycle: it supplies observed extents and instants to the shared frame ledger in `tessera-backend` and debounces map/unmap.

## Key Files
| File | Description |
|---|---|
| `../controller.rs` | Module root and the map/unmap debounce deciding whether a window appeared or left |
| `geometry_controller.rs` | Geometry request and frame-extents reconciliation |

## For AI Agents

### Working In This Directory
Timing constants and the frame verdict live in `tessera_backend::timing` and `tessera_backend::FrameRequestLedger`; do not add local copies here.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib` and, under the X harness, `--test smoke_x11 frame_request_settle:: -- --ignored` and `--test x11_behavior window_lifecycle::`.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`x11rb`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
