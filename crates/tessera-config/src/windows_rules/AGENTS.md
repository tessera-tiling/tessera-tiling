# crates/tessera-config/src/windows_rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Window rules stored in the configuration: `floating` templates, window-to-workspace assignments, and the undo of a floating-rule removal. Rules are converted to `tessera-core` rule values.

## Key Files
| File | Description |
|---|---|
| `../windows_rules.rs` | Module root and the undo of a floating-rule removal; keeps the original syntax. |
| `floating.rs` | Validated source templates for nested `floating` extensions. |
| `workspace_assignments.rs` | Window-to-workspace assignment rules (`WINDOW_WORKSPACES_KEY`). |

## For AI Agents

### Working In This Directory
- Matching policy (identity, precedence) lives in `tessera-core::rules`; this directory only decodes, validates and stores.
- Per-rule `enabled` switch applies to both `floating` and `workspace-assignments`.

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior windows_rules::` and `--test config_behavior workspaces::` (`workspace_assignments.rs`).

## Dependencies

### Internal
`tessera-core` (`WindowRule`, `WorkspaceRule`, identity types), `crate::codec`, `crate::raw`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
