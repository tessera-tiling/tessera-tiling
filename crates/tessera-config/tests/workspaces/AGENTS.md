# crates/tessera-config/tests/workspaces

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Test target `workspaces`: per-workspace and per-output layout storage and window-to-workspace assignments.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules. |
| `workspace_layouts.rs` | Layouts remembered per workspace (`user-workspace-layouts.yml` fixture). |
| `output_layouts.rs` | `tessera-output-layouts` round-trips. |
| `bsp_splits_persistence.rs` | BSP split positions in the `tessera-workspace-layouts` extension. |
| `workspace_assignments.rs` | Window-to-workspace assignment rules. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior workspaces::`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
