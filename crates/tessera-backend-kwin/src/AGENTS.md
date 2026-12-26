# crates/tessera-backend-kwin/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The KWin Wayland adapter: the session-bus service the KWin script calls, peer attestation, the daemon-side client, the session driver with its facets, and the renderer of the shipped script package. `lib.rs` is gated by `#![cfg(target_os = "linux")]`.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Lints, Linux gate, module list |
| `client.rs` | `KWinIpcClient`, the daemon-side synchronous facade over the D-Bus service |
| `protocol.rs` | Versioned wire DTOs, closed command enum |
| `error.rs` | `KWinIpcError` and its `BackendError` mapping |
| `fake_script.rs` | The fake KWin script and the bus turn the D-Bus contract tests share, behind the non-default `test-doubles` feature; only this crate's dev-dependency on itself enables it |
| `adapter.rs` | `KWinWaylandAdapter`: the `BackendFactory` and its probe |
| `origin.rs` | Peer attestation: only the owner of `org.kde.KWin` may speak |
| `service.rs` | D-Bus `Hello`, `Poll`, `Push`; epoch rotation; command dispatch; hello refusal notices. Children in `service/`: `interface.rs` (the zbus interface), `state.rs` (sessions, wake pipe), `peer.rs` (sender and owner checks) |
| `session.rs` | `KwinPlatform` and `KWinSessionDriver`; `session/platform.rs` holds its `CompositorPlatform` and picker |
| `contracts.rs` | Neutral `tessera-backend` contract implementations for KWin Wayland |
| `hotkeys.rs` | How a Tessera chord is spelled for the script |
| `inspection.rs` | Read-only inspection from the latest snapshot |
| `package.rs` | Renders the script package from `protocol.rs` and `script/body.js` |
| `integrity.rs` | Read-only SHA-256 drift check (`ScriptInstall`) |
| `install.rs` | The package location under the user data directory, how it is written, compared and removed |
| `bin/tessera-kwin-package.rs` | Writes the script package (from `package::main_js()` and `package::metadata_json()`) where the user points it |

## Subdirectories
| Directory | Purpose |
|---|---|
| `service/` | Interface, peer checks and session state (see `service/AGENTS.md`) |
| `session/` | `platform.rs`: the `CompositorPlatform` and picker |
| `bin/` | Binary that writes the rendered KWin script package into a directory the user names |
| `client/` | `KWinIpcClient` split by concern (see `client/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Fail closed: with the script absent, disabled, unverified or disconnected, mutations are `Unsupported` with `DiagnosticCode::CapabilityUnavailable`.
- `Applied` only on a confirmed `Observation` from the active epoch; never replay a timed-out command.
- Admit `Hello`, `Poll` and `Push` only from a peer proven to own `org.kde.KWin`.
- No `AppError`, no `Result<_, String>`; errors are `thiserror` enums.
- `bin/`: It writes only where the user points it; it never enables the script or edits KDE configuration.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-kwin --lib`; private D-Bus contract tests are listed in `../AGENTS.md`.

### Common Patterns
Wire types derive from one versioned protocol module; the script constants are generated from it.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-bridge`, `tessera-core`.

### External
`zbus`, `async-channel`, `async-io`, `futures-lite`, `rustix`, `serde`, `serde_json`, `sha2`, `thiserror`, `tracing`, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
