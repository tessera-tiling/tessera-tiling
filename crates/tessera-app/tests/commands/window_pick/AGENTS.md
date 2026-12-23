# crates/tessera-app/tests/commands/window_pick

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The pick by click of the rule editors as the session sees it: `Idle -> Picking -> Picked | Cancelled`, started only through the backend's picker facet. Included by `tests/commands/window_pick.rs` (target `commands`).

## Key Files
| File | Description |
|---|---|
| `fake.rs, session.rs, picker_editors.rs` | Fake picker, session behavior and editor tests. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands window_pick::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
