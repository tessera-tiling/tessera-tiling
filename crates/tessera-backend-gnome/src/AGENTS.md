# crates/tessera-backend-gnome/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The GNOME Shell Wayland adapter: IPC over a local Unix socket to the user-installed extension, the session driver with its facets, hotkeys, the indicator channel and the extension drift check. `lib.rs` is gated by `#![cfg(target_os = "linux")]`.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Lints, Linux gate, module list |
| `protocol.rs` | Versioned wire DTOs (`PROTOCOL_VERSION`), `GnomeCommand`, handshake; `protocol/policy.rs` (extension policy) and `protocol/events.rs` (`GnomeEvent`) |
| `error.rs` | `GnomeIpcError`, `GnomeBridgeError` and their `BackendError` mappings |
| `adapter.rs` | `GnomeWaylandAdapter`: the `BackendFactory` and its probe |
| `transport.rs` | `UnixTransport`, `SO_PEERCRED` same-UID check, frame cap |
| `connector.rs` | One dial: connect, authenticate, first snapshot |
| `client.rs` | `GnomeIpcClient`: wake pipe, output records, sequence gaps, correlation |
| `session.rs` | `GnomePlatform`, `GnomeSessionDriver`; `session/platform.rs` holds its `CompositorPlatform` |
| `contracts.rs` | `tessera-backend` contract implementations |
| `reads.rs`, `inspection.rs` | Workspace, inspection and pointer reads |
| `hotkeys.rs` | Global hotkey registration and collision reporting |
| `indicator.rs` | `GnomeIndicatorChannel` byte-level channel and limits |
| `extension.rs` | Where the extension files live under the user data directory, how they are written and compared, and the `gnome-extensions` / `gsettings` helpers |
| `integrity.rs` | Read-only drift check (`ExtensionIntegrity`, `IntegrityFault`) |
| `doubles/` (declared inline in `lib.rs`) | Extension doubles behind the non-default `test-doubles` feature |
| `protocol/events.rs` | `GnomeEvent`: the events the extension pushes, with the sequence number and effect of each |
| `protocol/policy.rs` | The operations, limits and window types the Shell extension is generated with (`extension_policy`, `extension_policy_module`) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `doubles/` | Extension doubles behind the `test-doubles` feature (see `doubles/AGENTS.md`) |
| `protocol/` | Parts of the wire protocol beside `protocol.rs`: pushed events and the extension policy |
| `client/` | Link, snapshot, submission, bridge client, hotkey and indicator exchanges (see `client/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Fail closed while the extension is absent, disabled, disconnected or of a protocol outside `ACCEPTED_PROTOCOL_VERSIONS`; an extension that only differs from the shipped one is degraded, not refused; `Applied` only after the settled observation under the active epoch and token.
- Never read `std::env` for peer-admission decisions; never install or enable the extension.
- `Redialer` (`connector.rs`) holds the pace of the reconnect retry over `tessera_core::backoff::Backoff`, and `GnomePlatform::tick` (`session/platform.rs`) calls it (known deviation, see the crate charter).
- `protocol/`: `../extension/policy.js` is generated from this policy; do not edit that block by hand. The `js_ops` tests keep the two equal. Tests: `cargo nextest run --locked -p tessera-backend-gnome --test gnome_behavior js_` (needs `node`).

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --lib`; more targets in `../AGENTS.md`.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-bridge`, `tessera-core`, `tessera-frame`.

### External
`rustix`, `serde`, `serde_json`, `thiserror`, `tracing`, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
