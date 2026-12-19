# crates/tessera-ui-platform-freedesktop/src/autostart

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
XDG autostart entry and systemd user unit enabled and disabled as one, behind `AutostartProvider`.

## Key Files
| File | Description |
|---|---|
| `../autostart.rs` | Module root, re-exports and `ServiceError` (`thiserror`). |
| `provider.rs` | `XdgSystemdAutostart` and the FreeDesktop autostart policy: who owns a command line, the state, the edit the entry gets. |
| `entry.rs` | The XDG autostart entry and the application-menu entry copy; `is_managed_autostart_entry`. |
| `systemd.rs` | `systemctl --user` behind the `ServiceManager` seam (`Systemctl`) and the unit Tessera renders. |

## For AI Agents

### Working In This Directory
- Ownership check before any mutation of an entry or unit; foreign files stay untouched.
- `systemctl` is reached only through `ServiceManager`, so tests use `FakeServiceManager` of `tessera-ui-linux-test-support`.
- The FreeDesktop autostart policy (`entry.rs`, `provider.rs`) stays in this crate; the neutral state and port traits are in `tessera-ui`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-freedesktop --test autostart_contract --test autostart_provider --test unit_render --test systemctl` (the first three need `test-support`; they are declared with `required-features`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
