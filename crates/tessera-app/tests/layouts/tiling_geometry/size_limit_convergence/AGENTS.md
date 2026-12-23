# crates/tessera-app/tests/layouts/tiling_geometry/size_limit_convergence

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Window size limits that a monitor cannot hold. Included by `../size_limit_convergence.rs`.

## Key Files
| File | Description |
|---|---|
| `by_height.rs` | Minimum heights that do not fit are handled as minimum widths are: the most constrained window leaves. |
| `layout_not_kept.rs` | A configuration read does not move windows off a monitor for a layout that the monitor does not keep. |
| `provisional_frames.rs` | Built-in frames are provisional until a custom layout script has placed the monitor. |
| `readmission.rs` | A window that Tessera floated for lack of room is tiled again when room opens; one the user floated is not. |
| `refusal_per_monitor.rs` | A layout that one monitor refuses does not stop the other monitors. |
| `refused_command.rs` | A size or layout command that its monitor cannot hold is refused with a notice. |
| `refused_size_per_monitor.rs` | A refused window size is judged by the layout of its own monitor. |
| `reorganize_per_monitor.rs` | "Reorganize windows" works with the layout of each monitor. |
| `start_beside_a_full_monitor.rs` | The window limit holds beside a monitor that is full at the start. |
| `swap_or_flip.rs` | A swap or split flip that does not fit is refused with a notice. |
| `user_tiled.rs` | A window the user tiled keeps its tile when windows do not fit. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test layouts tiling_geometry::size_limit_convergence::`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
