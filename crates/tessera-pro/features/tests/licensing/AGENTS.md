# crates/tessera-pro/features/tests/licensing

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `licensing` target: the Pro licence and its seats, configuration sync and the features they gate.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root |
| `license.rs` | The `tessera license` grammar, key file and printed status |
| `license_file.rs` | Atomic, owner-only I/O of the key file |
| `require.rs` | A locked feature is refused with exit status 4 |
| `wiring_license.rs` | Licence resolution per platform and file; activate and remove rules |
| `wiring_seat.rs` | Activation, renewal and release against a fake issuer |
| `v2_upgrade.rs` | A v2 key waits for online activation and then follows the seat rules |
| `seat_fakes.rs` | Hand-written fake store, clock and issuer |
| `session.rs` | Builds sessions with the sync folder, presets and Pro pages |
| `presets.rs` | Saving and applying presets needs Pro; deleting does not |
| `profiles_page.rs` | The state of the Profiles page and its choice |
| `custom_layout_suspension.rs` | A custom layout is suspended without Pro and resumes with it |
| `control_sync.rs` | Sync requests over the control port |
| `sync_cli.rs` | The `tessera sync` grammar, Pro gate and status |
| `sync_pro_gate.rs` | Requests that write the sync folder need Pro |
| `sync_folder_contract.rs` | The `SyncFolder` folder implementation and the fake answer alike |
| `wiring_sync.rs` | Export, poll, import, merge and conflicts on an injected clock |

## Subdirectories
| Directory | Purpose |
|---|---|
| `wiring_sync/` | Modules of `wiring_sync.rs` (see `wiring_sync/AGENTS.md`) |

## For AI Agents
- `cargo nextest run --locked -p tessera-pro --test licensing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
