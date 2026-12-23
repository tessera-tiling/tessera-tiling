# crates/tessera-config/src/layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Layout data stored in the configuration: named presets, discovery of the user's custom layout scripts, and layouts remembered per output and per workspace.

## Key Files
| File | Description |
|---|---|
| `../layouts.rs` | Module root and `discover_custom_layouts`: safe discovery of custom layout script paths. |
| `presets.rs` | Named layout preset persistence under the `PRESETS_KEY` key. |
| `workspace_layouts.rs` | Root of `workspace_layouts/`: the errors for unreadable entries, which no writer replaces or removes. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `workspace_layouts/` | Layouts remembered per output and per workspace (see `workspace_layouts/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Discovery only lists script paths in a caller-supplied directory; running scripts belongs to the extension that runs them, not here.
- Malformed stored entries are reported and kept, not discarded.

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior workspaces::` and `cargo nextest run --locked -p tessera-config --test config_behavior persistence::`

## Dependencies

### Internal
`tessera-core`, `crate::raw`, `crate::AppConfig`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
