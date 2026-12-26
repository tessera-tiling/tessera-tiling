# crates/tessera-ui-platform-freedesktop/src/autostart

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
XDG autostart entry and systemd user unit enabled and disabled as one, behind `AutostartProvider`.

## Key Files
| File | Description |
|---|---|
| `../autostart.rs` | Module root, re-exports and `ServiceError` (`thiserror`). |
| `provider.rs` | `XdgSystemdAutostart`, and who owns a command line, the state and the edit the entry gets. |
| `entry.rs` | The XDG autostart entry and the application-menu entry copy; `is_managed_autostart_entry`. |
| `systemd.rs` | `systemctl --user` behind the `ServiceManager` seam (`Systemctl`) and the unit Tessera renders. |

## For AI Agents

### Working In This Directory
- Ownership check before any mutation of an entry or unit; foreign files stay untouched.
- `systemctl` is reached only through `ServiceManager`, so tests use `FakeServiceManager` of `tessera-ui-linux-test-support`.
- Known deviation: the autostart rules in `entry.rs` and `provider.rs` belong in `tessera-ui`, beside the neutral state and port traits. Add no new one here.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-freedesktop --test autostart_contract --test autostart_provider --test unit_render --test systemctl`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
