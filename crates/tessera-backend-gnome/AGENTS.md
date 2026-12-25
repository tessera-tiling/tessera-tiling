# tessera-backend-gnome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Responsibility

`tessera-backend-gnome` is the opt-in GNOME Shell Wayland mechanism adapter and IPC client (`#![cfg(target_os = "linux")]`, `#![forbid(unsafe_code)]`). It implements `request(op)` and `observe()` over a local Unix domain socket to the user-installed GNOME Shell extension (`tessera-integration@tesseratiling.app`).

Integration is strictly opt-in. The user explicitly installs and enables the extension, or approves the consent flow in `tessera-app`. An installed extension that differs from the shipped one keeps its operations while it speaks one of `ACCEPTED_PROTOCOL_VERSIONS`, reported as degraded. While the extension is absent, disabled, disconnected, or of another protocol, this crate fails closed: every mutating operation returns `OperationResult::Unsupported` with `DiagnosticCode::CapabilityUnavailable` and never claims `OperationResult::Applied`.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|Crate entry. Declares the modules below.|
|`src/protocol.rs`, `src/protocol/`|Versioned wire DTOs, closed command enum, handshake; the extension policy (`policy.rs`) and `GnomeEvent` (`events.rs`).|
|`src/error.rs`|`GnomeIpcError`, `GnomeBridgeError` and their `BackendError` mappings.|
|`src/adapter.rs`|`GnomeWaylandAdapter` (`GNOME_WAYLAND_SLUG`): the `BackendFactory` and its probe.|
|`src/transport.rs`|Unix socket transport, `SO_PEERCRED` same-UID check, frame size cap.|
|`src/connector.rs`|One dial to the extension socket: connect, authenticate, first snapshot.|
|`src/client.rs`|`GnomeIpcClient`: wake pipe, output records, sequence gaps, request-response correlation.|
|`src/client/hotkey_exchange.rs`, `indicator_exchange.rs`|Hotkey and indicator commands of the client (the indicator payload is opaque JSON).|
|`src/client/link.rs`, `snapshot.rs`, `submit.rs`, `bridge.rs`|The reader thread and exchange; snapshot paging and outputs; operation submission; `GnomeBridgeClient` for the bridge driver.|
|`src/session.rs`, `src/session/`|`GnomePlatform` and `GnomeSessionDriver`: the `CompositorPlatform` (`platform.rs`), resync, atomic confirmations.|
|`src/reads.rs`, `src/inspection.rs`|Workspace, inspection and pointer reads.|
|`src/hotkeys.rs`|Global hotkey registration and collision reporting.|
|`src/indicator.rs`|Byte-level channel to the extension's panel indicator (`GnomeIndicatorChannel`) and its error type; the indicator limits belong to `tessera-backend`. The indicator's menu model belongs to `tessera-ui-platform-freedesktop`.|
|`src/integrity.rs`|Read-only drift check of the installed extension files.|
|`src/doubles/` (declared inline in `src/lib.rs`)|Fake shell, scripted peers, wire-DTO builders, the bridge-transport helper `doubles::transport::submitted` and the nested-shell live helper, compiled only with the non-default `test-doubles` feature; no shipped target enables it. The module allows `clippy::disallowed_methods` because the live helper reads the environment the test harness sets.|
|`extension/`|Shipped GNOME Shell extension (`extension.js`, `mutations.js`, `inspection.js`, `hotkeys.js`, `indicator.js`, `transport.js`, `policy.js`, `metadata.json`).|
|`tests/gnome/`|Contract tests of handshake, snapshot, events, state operations, integrity.|
|`tests/js/`, `tests/js_*.rs`, `tests/ops.mjs`|Node tests of the extension against a fake GI.|
|`tests/smoke_gnome.rs`, `tests/smoke_gnome/`|Live tests on a GNOME Shell session.|
|`Cargo.toml`|Package manifest; `test-doubles` is not a default feature.|

## Subdirectories

| Directory | Purpose |
|---|---|
| `extension/` | Shipped GNOME Shell extension (see `extension/AGENTS.md`) |
| `src/` | IPC client, session driver, integrity check (see `src/AGENTS.md`) |
| `tests/` | Fake-socket, Node and live tests (see `tests/AGENTS.md`) |

## Owns

- `src/protocol.rs`: versioned wire DTOs (`PROTOCOL_VERSION = 5`), closed command enum (`GnomeCommand`, `CommandKind`), `HandshakePayload`, `HandshakeRole`, and session token binding; `src/error.rs` holds `GnomeIpcError`. Arbitrary JavaScript evaluation, shell commands, and filesystem paths do not exist in the protocol.
- `src/transport.rs` and `src/connector.rs`: Unix domain socket transport (`UnixTransport`), `SO_PEERCRED` same-UID verification (`PeerCredentials`), owner-only socket mode checks (`0o600`), 1 MiB frame size cap, and session reconnection (`Redialer`).
- `src/client.rs` and `src/client/` (`link.rs`, `snapshot.rs`, `submit.rs`, `bridge.rs`, `hotkey_exchange.rs`, `indicator_exchange.rs`): single-owner background socket reader thread, wake self-pipe notifications, 256-window snapshot paging, sequence-gap detection, and request-response correlation.
- `src/adapter.rs`, `src/session.rs`, `src/session/` and `src/reads.rs`: `GnomeWaylandAdapter`, `GnomeSessionDriver`, resync gating after `SessionInvalidation::IntegrationLost` or sequence gaps, and atomic facet implementations.
- `src/hotkeys.rs`, `src/indicator.rs`, and `src/inspection.rs`: global hotkey registration and collision reporting (`GnomeHotkeyRefusal`), the byte-level indicator channel (`GnomeIndicatorChannel`, `IndicatorChannelError`), and window inspection reads.
- `src/integrity.rs` and `extension/`: `SHIPPED_EXTENSION_JS`, `SHIPPED_METADATA`, `SHIPPED_EXTENSION_FILES` (the extension split into ES modules), and the single read-only drift check (`ExtensionIntegrity`, `IntegrityFault`).
- Atomic facet confirmations: the extension answers a mutating operation at once with the Shell's raw read; the daemon waits for the settled observation under the active session epoch and token, up to the shared deadline, before it reports `OperationResult::Applied`.

## Must not

- Install, enable, disable or remove the integration without an explicit request confirmed in the application or command line. Only the installer may change desktop settings.
- Evaluate arbitrary JavaScript strings, run shell commands, or accept filesystem paths over IPC.
- Claim `OperationResult::Applied` when the extension is absent, disconnected, in a sequence gap, or in a stale epoch, or before the settled state is observed.
- Hold a second extension-drift policy, tiling policy, deadline classification, backoff math, or float verdict (`is_floating` rules belong to `tessera-core`).
- Read `std::env` or `GLib.getenv` to make security or peer-admission decisions.
- Depend on `tessera-config`, `tessera-ui*`, `tessera-i18n`, or `tessera-app`.

## Error model

- `GnomeIpcError` (`src/error.rs`, `#[derive(thiserror::Error)]`): wraps shared `tessera_backend_bridge::IpcFault` (`#[from]`) and reports `UnauthorizedPeer`, `PeerCredentialsUnavailable`, `Io`, `WakePipe`, `SocketUnavailable`, `InsecureSocket`, `Timeout`, `InterleavedEventLimit`, `UnexpectedResponse`, `NoValidMonitor`, `ControllerBusy`, `MissingSessionToken`, and `Refused`.
- `IndicatorChannelError` (`src/indicator.rs`, `#[derive(thiserror::Error)]`): reports `Unsupported`, `Malformed`, `Refused`, `Unconfirmed`, and `Connection(#[from] GnomeIpcError)`.
- Domain fault and refusal enums: `IntegrityFault` (`Missing`, `Drifted`, `Unreadable` in `src/integrity.rs`) and `GnomeHotkeyRefusal` (`Occupied`, `Grabbed`, `UnmodifiedTextKey` in `src/hotkeys.rs`).
- Adapter boundary: maps IPC and integrity failures into `tessera_backend::BackendError` and `OperationResult`. Never name `AppError` or return `Result<_, String>`. `tessera-app` converts `BackendError` into `AppError`.

## Where new code goes

- GNOME extension wire DTOs, socket transport, peer credential checks, and `ExtensionIntegrity`: here.
- Packaged GNOME Shell extension code (`extension/extension.js`) and its Node behavioral tests (`tests/js_*.rs` driving `tests/js/*.mjs`): here.
- Extension installation and user consent flow: `tessera-app`.
- Shared compositor bridge faults, confirmation driver, backoff, and capability rules: `tessera-backend`.
- Window eligibility verdicts and tiling policy: `tessera-core`.

## Allowed dependencies

- Workspace: `tessera-backend`, `tessera-backend-bridge`, `tessera-core`
- External: `rustix`, `serde`, `serde_json`, `thiserror`, `tracing`, `tempfile`

## Testing and focal commands

- Test adapter and extension behavior through fake sockets and the Node JS harness, never by scraping source text or README prose.
- Contract and fake-socket tests run directly on Linux:
  `cargo nextest run --locked -p tessera-backend-gnome --lib --test contract --test gnome_behavior`
- Packaged JavaScript behavioral tests (Rust driving Node on `tests/js/*.mjs`) run with:
  `cargo nextest run --locked -p tessera-backend-gnome --test gnome_behavior --run-ignored only js_` (the `js_*` modules need `node`)
- Live GNOME Shell Wayland session tests MUST run through the isolated container profile:
  the `gnome-wayland` live session runs `cargo nextest run --locked -p tessera-backend-gnome --test smoke_gnome --test smoke_gnome_driver_restart --test smoke_gnome_restart --run-ignored only` (the two restart binaries replace the Shell and run last)

## Known deviations

- `tessera-app/src/cli/gnome_extension.rs` still keeps a second drift check and root-level GNOME installer helpers. Delete the duplicate drift check in `tessera-app` and call `ExtensionIntegrity` from this crate.
- The policy block in `extension/policy.js` is generated from `protocol::extension_policy()`. The `js_ops` test `the_extension_enforces_the_policy_rust_owns` keeps the two equal. Do not edit the block by hand.
- `src/client.rs` uses its deadline (`IPC_COMMAND_DEADLINE`) and `InterleavedEventLimit` instead of using the `tessera-backend` driver. Reconnecting is not local policy any more: the connector dials once per call and reports the result, and the retry lives in `GnomeSessionDriver::tick` over `tessera_core::backoff::Backoff`.
- The adapter emits no `BackendEvent::PointerEntered`: the extension observes no pointer entry into a window (it only answers `request_pointer` reads), so focus-follows-mouse stays undeclared on GNOME.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
