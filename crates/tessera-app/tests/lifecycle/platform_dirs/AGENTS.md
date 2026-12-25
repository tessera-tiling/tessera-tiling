# crates/tessera-app/tests/lifecycle/platform_dirs

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The per-user directories: the native folder of each platform, decided from a value, and the one-time move of the configuration out of the former folder. Included by `tests/lifecycle/platform_dirs.rs` (target `lifecycle`).

## Key Files
| File | Description |
|---|---|
| `dirs.rs, migration.rs` | Directory decisions and configuration migration. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test lifecycle platform_dirs::`.

## Dependencies

### Internal
`tessera_app::platform` dirs, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
