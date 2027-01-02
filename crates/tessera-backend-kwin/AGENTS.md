# tessera-backend-kwin

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-backend-kwin` is the opt-in KWin Wayland mechanism adapter and D-Bus IPC service (`#![cfg(target_os = "linux")]`, `#![forbid(unsafe_code)]`). It implements `request(op)` and `observe()` for KDE Plasma Wayland by hosting the session-bus service `app.tesseratiling.Tessera.KWin` (`OBJECT_PATH = "/app/tesseratiling/Tessera/KWin"`) that the user-installed KWin script (rendered by `src/package.rs` from `script/body.js`) calls through `callDBus` (`Hello`, `Poll`, `Push`).

Integration is strictly opt-in. The user explicitly installs and enables the KWin script, or approves the consent flow in `tessera-app`. While the script is absent, disabled, unverified, or disconnected, this crate fails closed: every mutating operation returns `OperationResult::Unsupported` with `DiagnosticCode::CapabilityUnavailable` and never claims `OperationResult::Applied`.

This crate must obey `tessera-backend`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

|File|Responsibility|
|---|---|
|`Cargo.toml`|Package manifest: the `test-doubles` feature and the test targets.|
|`src/lib.rs`|Crate entry. Declares the modules below.|
|`src/protocol.rs`|Versioned wire DTOs and the closed command enum.|
|`src/error.rs`|`KWinIpcError` and its `BackendError` mapping (`snapshot_error`, `hotkey_error`, `protocol_error`).|
|`src/adapter.rs`|`KWinWaylandAdapter` (`KWIN_WAYLAND_SLUG`): the `BackendFactory`, its probe and the sessions it opens.|
|`src/origin.rs`|Peer attestation: only the process that owns `org.kde.KWin` may speak.|
|`src/service.rs`, `src/service/`|D-Bus service `Hello`, `Poll`, `Push` (`interface.rs`); epoch rotation and session state (`state.rs`); peer checks (`peer.rs`); command dispatch.|
|`src/client/`|Daemon-side facade: `src/client.rs`, `snapshot.rs` (page decoding), `submit.rs` (operations), `pick.rs` (click pick), `endpoint.rs` (the served bus connection, served again after a loss), `bridge.rs` (`KwinBridgeClient`, the bridge client and window operations).|
|`src/session.rs`, `src/session/`|`KwinPlatform` and `KWinSessionDriver`: the `CompositorPlatform` (`platform.rs`), resync, atomic confirmations.|
|`src/inspection.rs`|Read-only inspection from the latest snapshot.|
|`src/package.rs`|Renders the shipped script package from `protocol.rs` and `script/body.js`.|
|`src/integrity.rs`|Read-only SHA-256 drift check of the installed script.|
|`src/bin/tessera-kwin-package.rs`|Writes the script package into a directory.|
|`script/body.js`|KWin script logic (observation, mutations, long poll).|
|`tests/kwin_contracts/`|Contract tests of handshake, probe, snapshot, events, geometry, operations.|
|`tests/js/`, `tests/script_contract.rs`|Node tests of the script against a fake KWin.|
|`tests/smoke_kwin.rs`, `tests/smoke_kwin_restart.rs`, `tests/smoke_kwin/kwin_live.rs`|Live tests on a KDE Plasma session.|

## Subdirectories

| Directory | Purpose |
|---|---|
| `script/` | Logic of the opt-in KWin script, `body.js` (see `script/AGENTS.md`) |
| `src/` | D-Bus service, client, session driver, package renderer (see `src/AGENTS.md`) |
| `tests/` | Contract, Node-script and live tests (see `tests/AGENTS.md`) |

## Owns

- `src/protocol.rs`: versioned wire DTOs (`PROTOCOL_VERSION`, `BUS_NAME`, `OBJECT_PATH`, `SCRIPT_PLUGIN_ID`), 1-based wire desktop conversion (`workspace_from_wire`, `workspace_to_wire`), closed command enum (`KWinCommand`, `CommandKind`), `KWinResponse`, and `KWinSnapshotPage`; `src/error.rs` holds `KWinIpcError`. Arbitrary JavaScript evaluation, shell commands, and filesystem paths do not exist in the protocol.
- `src/origin.rs`: compositor peer attestation (`OwnerProcessOrigin`, `PeerOrigin`, `PeerProcess`, `PidResolver`, `ExeStatter`). It verifies that the D-Bus caller owns `org.kde.KWin`.
- `src/service.rs` and `src/service/`: D-Bus interface server (`Hello`, `Poll`, `Push`), session epoch rotation, 1 MiB frame size enforcement, in-band `HelloRefusal` notices (`HelloRefusalNotice`, `HelloRefusalSink`), and long-poll command dispatch.
- `src/client/`: `KWinIpcClient`, snapshot page assembly (capped at 256 windows per page), sequence-gap gating, output geometry records (`KWinOutputGeometry`), and interactive window pick state.
- `src/adapter.rs`, `src/session.rs`, `src/session/` and `src/inspection.rs`: `KWinWaylandAdapter`, `KWinSessionDriver`, `ResyncTracker` recovery after `SessionInvalidation::IntegrationLost`, and atomic capability facets.
- `src/package.rs`, `script/body.js`, and `src/integrity.rs`: the shipped package is rendered, never copied by hand: `package::main_js()` is a constants block generated from `src/protocol.rs` (version, plugin id, bus names, denial reasons, operation list) followed by `script/body.js` (logic only), and `package::metadata_json()` is the KWin 6 `metadata.json`. `integrity::installed_main_js` and read-only SHA-256 script drift detection (`ScriptInstall`) compare an installed script with `package::main_js()`. `src/bin/tessera-kwin-package.rs` writes the package where the user points it.
- Atomic facet confirmations: commands reach the KWin script only as replies to parked `Poll` calls under the current epoch, and mutating operations report `OperationResult::Applied` only when the script returns a confirmed `Observation` frame.

## Must not

- Install, enable, disable or remove the integration without an explicit request confirmed in the application or command line. Only the installer may change desktop settings.
- Evaluate arbitrary JavaScript strings, run shell commands, or accept filesystem paths over D-Bus.
- Admit a `Hello`, `Poll`, or `Push` from a D-Bus peer that is not proven to own `org.kde.KWin`.
- Claim `OperationResult::Applied` without a confirmed `Observation` from the active session epoch, or replay a timed-out command.
- Hold tiling policy, deadline classification, backoff math, or window float verdicts (`is_floating` belongs to `tessera-core`).
- Depend on `tessera-config`, `tessera-ui*`, `tessera-i18n`, or `tessera-app`.

## Error model

- `KWinIpcError` (`src/error.rs`, `#[derive(thiserror::Error)]`): the one error enum of the adapter. It wraps shared `tessera_backend::IpcFault` (`#[from]`). It reports `Timeout`, `Bus`, `NameTaken`, and `WakePipe`. It also reports pre-session and frame validation failures (`UnverifiableOrigin`, `PeerNotOwner`, `ProcessLookup`, `ProcessAttestation`, `OwnerQuery`, `StaleOwnerQuery`, `NoOwner`, `FrameTooLarge`, `MalformedFrame`).
- Domain refusal and integrity types: `HelloRefusal` (`Incompatible`, `Unverified` in `src/service.rs`) and `ScriptInstall` (`Matches`, `Missing`, `Drifted`, `Unreadable` in `src/integrity.rs`).
- Adapter boundary: maps `KWinIpcError` into `tessera_backend::BackendError` and `OperationResult`. Never name `AppError` or return `Result<_, String>`. `tessera-app` converts `BackendError` into `AppError` and logs `HelloRefusalNotice` through `tessera-i18n`.

## Where new code goes

- KWin D-Bus service methods, compositor origin attestation, wire DTOs, `ScriptInstall` integrity, the package renderer, and `script/body.js`: here. A wire constant of the script is added to `src/package.rs`, never typed into `script/body.js`.
- Node behavioral tests for `main.js` (`tests/script_settle.rs` and `tests/script_contract.rs` driving `tests/js/*.js`): here.
- Writing, enabling and removing the KWin script: `src/install.rs`, here. User consent flow: `tessera-app`.
- Shared confirmation driver, pick state machine, and capability contracts: `tessera-backend`.
- Window eligibility verdicts and tiling policy: `tessera-core`.

## Allowed dependencies

- Workspace: `tessera-backend`, `tessera-backend-bridge`, `tessera-core`
- External: `async-channel`, `async-io`, `futures-lite`, `rustix`, `serde`, `serde_json`, `sha2`, `thiserror`, `tracing`, `zbus`, `tempfile`

## Testing and focal commands

- Verify KWin adapter and script behavior through private D-Bus sessions and the Node JS harness, never by scanning README prose or source text.
- Unit tests and Node script harness tests run without a compositor:
  `cargo nextest run --locked -p tessera-backend-kwin --lib --test kwin_behavior`
- Private D-Bus contract tests run inside a private session bus:
  the `x11` live session runs `cargo nextest run --locked -p tessera-backend-kwin --test contract --test conformance_contract --test kwin_behavior`
- Live KWin Wayland compositor tests MUST run inside the isolated `kwin-wayland` container profile:
  the `kwin-wayland` live session runs `cargo nextest run --locked -p tessera-backend-kwin --test smoke_kwin --test smoke_kwin_restart --run-ignored only` (`smoke_kwin_restart` replaces the compositor, so it stays its own binary and runs last)

## Known deviations

- `src/client/bridge.rs`, `src/client/wake.rs` and `src/session/platform.rs` still judge a slow snapshot walk, a late key press and a lost link. These rules belong in `tessera-backend`. Their durations come from `tessera_backend::timing`. The pace of serving a lost endpoint again is `tessera_backend::link::RedialPace`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
