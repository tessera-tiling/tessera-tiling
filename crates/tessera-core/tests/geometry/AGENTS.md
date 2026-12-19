# crates/tessera-core/tests/geometry

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Tests of geometry primitives, coordinate spaces, output scale, HUD origin and window frame margins.

## Key Files
| File | Description |
|---|---|
| `primitives.rs` | `Rect`, `Point`, `Size` primitives. |
| `coordinate_space_contract.rs`, `scale_consumer.rs`, `hud_origin.rs` | Coordinate space and output scale contracts. |
| `window_frame_margins_geometry.rs`, `window_frame_margins_state.rs` | Window frame margins in geometry and session state. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_geometry` (this directory is module `geometry` of that target, declared in `tests/geometry.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/geometry.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
