# crates/tessera-ui-platform-windows/src/autostart

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The live Windows Registry backend of the `Run` autostart provider. The provider, the `WindowsRegistryBackend` trait and the in-memory test double live in the parent `../autostart.rs`.

## Key Files
| File | Description |
|---|---|
| `registry.rs` | `NativeWindowsRegistryBackend`: the live `HKCU\...\Run` backend (`windows-registry`), `cfg(windows)`. |

## For AI Agents

### Working In This Directory
- Only the Registry mechanism belongs here; when to enable autostart and which command line is policy from `tessera-ui` / `tessera-app`.
- Do not overwrite a `Run` value Tessera does not own (`is_managed_windows_run_value` in `../autostart.rs` decides).

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-windows --test registry_run_contract` (drives the in-memory backend on any host; needs the `test-support` feature, enabled by the self dev-dependency).

## Dependencies

### External
`windows-registry` (Windows).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
