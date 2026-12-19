# crates/tessera-app/tests/service_manager_fake

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
A fake service manager: the autostart paths the service integration tests share. It is a module, not a target; `tests/windows_and_platform.rs` declares it.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Autostart paths for an operation on a unit and executable, using the shipped data and no system-wide autostart directory. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test windows_and_platform`.

## Dependencies

### Internal
`tessera_ui_platform_freedesktop::autostart::AutostartPaths`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
