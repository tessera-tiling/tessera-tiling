# crates/tessera-core/tests/overflow

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Windows that do not fit: minimum-size floors in every layout, overflow policy, natural size and per-output arbitration.

## Key Files
| File | Description |
|---|---|
| `overflow_policy.rs`, `overflow_never_overlaps.rs` | Overflow policy and the guarantee that a window that does not fit never overlaps. |
| `minimum_size_floor_all_layouts.rs` | Minimum size as a solver constraint in every layout. |
| `natural_size.rs` | Natural size memory. |
| `output_arbitration.rs` | Truth tables of per-output custom-layout arbitration. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_geometry` (this directory is module `overflow` of that target, declared in `tests/overflow.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/overflow.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
