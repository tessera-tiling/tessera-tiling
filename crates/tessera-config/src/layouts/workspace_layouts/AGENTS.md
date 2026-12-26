# crates/tessera-config/src/layouts/workspace_layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Layouts remembered per output and per global workspace, stored in an extension of the configuration, with BSP split positions and line weights.

## Key Files
| File | Description |
|---|---|
| `../workspace_layouts.rs` | Module root; `MalformedExtension`, `LayoutReason`, `LayoutProblem` error types. |
| `entries.rs` | Layout and layout options remembered per global workspace and per output. |
| `output.rs` | Layouts remembered per output, outside any workspace. |
| `bsp.rs` | BSP split positions, their flips and line weights remembered per output. |
| `decode.rs` | Reads stored layout entries and their options. |
| `desktops.rs` | The workspace number of each desktop, for a system that names its desktops (Windows). |
| `monitors.rs` | Gives the key of a connected monitor what the file has under its other names. |
| `renumber.rs` | Moves what is stored for a workspace whose number changes. |
| `encode.rs` | Writes layout entries back and the one descent every in-place edit uses. |
| `validate.rs` | Judges stored entries for the load diagnostic. |

## For AI Agents

### Working In This Directory
- A malformed extension is reported and left in the file; edits go through `encode.rs` so unknown content is preserved.
- Extension keys are constants in `lib.rs` (`WORKSPACE_LAYOUTS_KEY`, `OUTPUT_LAYOUTS_KEY`, `DESKTOPS_KEY`, `SPANNING_OUTPUTS_KEY`).

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior workspaces::` (`workspace_layouts.rs`, `output_layouts.rs`, `bsp_splits_persistence.rs`) and `--test config_behavior persistence::` (`malformed_layout.rs`).

## Dependencies

### Internal
`tessera-core`, `crate::raw`, `crate::store::preserve`.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
