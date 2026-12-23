# crates/tessera-app/tests/layouts/workspace_layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The workspace layouts as the session keeps them: the per-workspace preference, what reaches the configuration file, and the Layouts tab's workspace controls across a restart. Included by `tests/layouts/workspace_layouts.rs` (target `layouts`).

## Key Files
| File | Description |
|---|---|
| `fixture.rs` | Shared fixture. |
| `flag.rs, persistence.rs, preferences.rs, preferences_persistence.rs` | Test modules. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test layouts workspace_layouts::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
