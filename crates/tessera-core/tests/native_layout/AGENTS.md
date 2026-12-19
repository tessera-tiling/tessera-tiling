# crates/tessera-core/tests/native_layout

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Geometry invariants every layout must satisfy: area conservation, bounds, non-overlap, rounding, padding and margin symmetry, determinism and degenerate inputs. One file per invariant.

## Key Files
| File | Description |
|---|---|
| `geometry.rs`, `audit_layout_math.rs`, `full_identity.rs` | Layout geometry audits. |
| `rect_*.rs`, `translate_frame.rs` | `Rect` operations. |
| `placement_*.rs`, `placements_immutability.rs`, `area_conservation.rs`, `overflow_safety.rs` | Placement bounds, non-overlap, ids and determinism. |
| `native_equal_margin_symmetry.rs`, `native_equal_padding_symmetry.rs`, `padding_*.rs`, `zero_*.rs`, `work_area_offsets.rs` | Margins and padding. |
| `degenerate_work_area.rs`, `split_ratio_extremes.rs`, `large_window_count.rs`, `layout_count_scaling.rs` | Extreme inputs. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_geometry` (this directory is module `native_layout` of that target, declared in `tests/native_layout.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/native_layout.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
