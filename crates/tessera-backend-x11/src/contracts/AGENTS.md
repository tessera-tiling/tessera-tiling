# crates/tessera-backend-x11/src/contracts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The neutral `tessera-backend` facets of `Xfwm4Session`, one file for each facet family. `../contracts.rs` holds the pointer position and size limits facets.

## Key Files
| File | Description |
|---|---|
| `focus.rs` | The focus facet: activation and the pointer warp. |
| `geometry.rs` | The geometry facet: frame requests through the controller, and the maximize, fullscreen and minimize facets. |
| `workspace.rs` | The workspace facet and list, and the move, sticky, above and background facets. |
| `outputs.rs` | RandR monitors, the output cache and the work areas. |
| `picker.rs` | Click-to-pick with an active pointer grab on the root. |

## For AI Agents

### Working In This Directory
Report `Applied` only after the server state is read back.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib --test src_units`

## Manual Notes
