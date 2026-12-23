# crates/tessera-app/tests/layouts/tiling_geometry/drop_on_monitor

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Window drops between monitors. Included by `../drop_on_monitor.rs`.

## Key Files
| File | Description |
|---|---|
| `bsp.rs` | When the source monitor uses BSP, its tree gives each window exactly one tile. |
| `tiling_off.rs` | With tiling off, a drop is only a move by hand: no window follows it and none returns. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test layouts tiling_geometry::drop_on_monitor::`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
