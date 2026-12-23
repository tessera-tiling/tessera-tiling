# crates/tessera-app/src/wiring/workspace

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The workspace side of the session.

## Key Files
| File | Description |
|---|---|
| `assignments.rs` | Assignment rules: the workspace a new window belongs to. Unit tests in `assignments/tests/rule.rs`. |

## For AI Agents

### Working In This Directory
Rule sets and `workspace_ref_for` come from `tessera_core::rules`; this directory applies the verdicts through backend facets.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test layouts workspace_layouts::`; `cargo nextest run --locked -p tessera-app --test layouts tiling_geometry::` (`workspace_assignment`, `workspace_return_failure`).

## Dependencies

### Internal
`tessera_core`, `tessera_backend`, `super` (the session).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
