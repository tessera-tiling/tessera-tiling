# crates/tessera-app/tests/minimize_effect

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Minimize and iconify effects of the session. Own target (`main.rs`, Unix only).

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root. |
| `iconify.rs, window_limit.rs` | Test modules. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands minimize_effect::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
