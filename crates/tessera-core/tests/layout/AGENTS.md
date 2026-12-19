# crates/tessera-core/tests/layout

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Per-layout semantics: master/stack partition, ratios, split boundaries, layout identity, switching and stress cycles.

## Key Files
| File | Description |
|---|---|
| `ids.rs`, `layout_meta.rs` | Layout identity, keys, selection, rotation, metadata table. |
| `tall.rs`, `wide.rs`, `two_pane.rs`, `column.rs`, `grid.rs`, `grid_layout.rs`, `maximized.rs`, `bsp_state.rs` | Behaviour of individual layouts. |
| `master_slot.rs`, `ratios.rs` | Master slot sizes and main-pane ratios. |
| `switch_no_loss.rs`, `layout_cycle_stress.rs`, `layout_mutation_pins.rs` | Layout switching, cycles, boundary pins. |
| `placements_disjoint.rs`, `multi_output_and_overflow_invariants.rs`, `workspace_memory_and_rotation_invariants.rs`, `focused_application_first.rs`, `layout_windows.rs` | Placement and workspace invariants. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_geometry` (this directory is module `layout` of that target, declared in `tests/layout.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/layout.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
