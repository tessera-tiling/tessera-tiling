# tessera-backend

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-backend` is the contract between `tessera-core` and every window-manager adapter (`tessera-backend-*`). It defines what an adapter can do (capability facets and values), how a request is sent and judged (`SessionDriver`, `drive`), and which events an adapter reports (bounded queue, snapshot cache). It does not talk to any window manager, does not know any concrete adapter, does not choose which adapters are compiled in (its `BackendRegistry` only holds the factories the composition root registers), and holds no tiling policy.

`tessera-backend` decides and every `tessera-backend-*` adapter obeys: see "The neutral crates decide, the adapters obey" in the root `AGENTS.md`.

## Main files

| File | Responsibility |
|---|---|
| `src/lib.rs` | Module list, crate lints, and the public re-exports. |
| `Cargo.toml` | Manifest; `autotests = false`, so every test target is declared here. |
| `src/limits.rs` | IPC frame, paging, rate, trace, and wake-pipe resource bounds. |
| `src/capabilities/operation.rs` | `BackendOperation` and the `OperationSet` bitset. |
| `src/capabilities/report.rs` | `Availability`, `CapabilityReport`, and the tiling-minimum check. |
| `src/facets/` | One file per atomic capability trait (`focus.rs`, `geometry.rs`, `outputs.rs` with the pointer read, `workspace.rs`, `shortcuts.rs` and `shortcuts/`, `picker.rs`, `decorations.rs`, `above.rs`, `background.rs`) and the inventory types with the application name (`inventory.rs`). |
| `src/desktop_name.rs` | Linux FreeDesktop localized application-name lookup shared by backend adapters. |
| `src/session.rs` | `SessionDriver`, the contract an adapter implements. |
| `src/session/facets.rs` | The facet table that maps each `Facet` to its operations. |
| `src/session/lifecycle.rs` | `BackendSession`: the observation tick, failures. |
| `src/registry.rs` | Selection traits and types (`BackendFactory`, `BackendSlug`, `SessionFacts`, `Probe`); the compiled-in `BackendRegistry` and the session opening live in `src/registry/backend_registry.rs`; each factory declares its aliases. |
| `src/operation.rs` | `OperationResult`, `OperationId`, `DiagnosticCode`, the `Clock` trait and `SystemClock`. |
| `src/driver.rs` | `drive`: the request, observe and judge template for synchronous mutating operations (one write, one reread). |
| `src/confirm.rs` | The confirmation engine for asynchronous in-flight frame requests: the frame ports, the `Observation` policies, and the `request_frame`/`settle_pending` cycle; `src/confirm/ledger.rs` holds `FrameRequestLedger` and the hold and refusal rules. |
| `src/error.rs` | `BackendError`, the reason enums, and the helpers adapters use to build them. |
| `src/events.rs` | `BackendEvent`, `DropTarget`, `SessionInvalidation`, and `TrustWatch`. |
| `src/events/queue.rs` | The bounded `EventQueue` and its overflow and resync rules. |
| `src/events/gate.rs` | `EventGate`: ordered intake for bridge events. |
| `src/events/drag.rs` | Drag following: which window a drag holds and when it ends. |
| `src/events/drop_hold.rs` | `DropHold`: a drop held while the system tiler places the window. |
| `src/inventory.rs` | `inventory_events`: diffs two inventories into events. |
| `src/snapshot_cache.rs` | `SnapshotCache`: event-invalidated snapshot cache for bridge and IPC drivers. |
| `src/tracker.rs` | `TopLevelTracker` and `Heartbeat`: shared window bookkeeping and resync timing. |
| `src/inspection.rs` | Debug models (`WindowDebugInfo`, `AppDebugInfo`, ...) and `group_apps`. |
| `src/wake/` | `WakePipe`, `WakeSender`, and the Windows `WakeDescriptor`; the `wake` module is declared inline in `src/lib.rs`. |
| `tests/` | Behaviour tests for the registry, driver, queue, tracker, and capability rules (for example `driver.rs`, `event_queue_contract.rs`, the `port_units/` target, `backend_registry.rs`, `tracker_state.rs`). |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | The port: facets, capabilities, driver, confirmation engine, events, session contract (see `src/AGENTS.md`) |

## 2. Owns

- **Key modules:**
  - `capabilities`: `BackendOperation`, `CapabilityReport`, `Availability`, `OperationSet`, and `TILING_REQUIRED`.
  - `facets`: atomic capability traits and outcomes (`WindowFocusRead`, `WindowFocusRequest`, `GeometrySubmit`, `OutputEnumeration`, `OutputGeometry`, `WorkspaceEnumeration`, `WorkspaceActivation`, `WindowWorkspaceMove`, `WindowMinimize`, `WindowMaximize`, `DecorationFacet`, `WindowAbove`, `WindowBackground`, `WindowSticky`, `PickerFacet`, `GlobalHotkeyRegister`, `GlobalHotkeyUnregister`, `InspectionFacet`, `ScreenSpace`, `PointerPosition`, the optional atomic pointer read behind `BackendOperation::PointerRead`; a backend that cannot answer reports unsupported, never a fake point).
  - Selection primitives (`src/registry.rs`): `BackendFactory` (slug, aliases, `SupportTier`), `BackendSlug`, `SessionFacts`, `Probe`, and the generic `BackendRegistry` (`src/registry/backend_registry.rs`); the compiled-in set lives in `tessera-app`.
  - `session`: `SessionDriver`, `BackendSession`, `Facet`, `FACET_OPERATIONS`, and `WakeDescriptor`.
  - `operation`: `OperationId`, `OperationResult` (`Applied`, `PendingConfirmation`, `Denied`, `Unsupported`, `Partial`), `DiagnosticCode`, `Clock` and `SystemClock`. `DEFAULT_CONFIRMATION_TIMEOUT` is in `timing`; `FakeClock` is in `tessera-backend-test-support`.
  - `events` (`events::queue`, `events::gate`): `BackendEvent`, `DropTarget`, `SessionInvalidation`, `EventQueue`, `Eviction`, `ResyncTracker`, `EventGate`, and `SequencedEvent`.
  - `events::drop_hold`: `DropHold`, the drop held while the system's tiler places the window.
  - `inventory`, `snapshot_cache`: `SnapshotCache` and `inventory_events`; `Snapshot` itself is in `facets/inventory.rs`.
  - `inspection`: `EnvironmentDebugInfo`, `WindowDebugInfo`, `MonitorDebugInfo`, `AppDebugInfo`, `REDACTED_TITLE`, and `group_apps`.
  - `wake::pipe`, `wake::descriptor`: `WakePipe` and `WakeSender` wakeup primitives.
- **Invariants:**
  - Enforces `#![forbid(unsafe_code)]` and `#![cfg_attr(not(test), deny(clippy::disallowed_methods))]`.
  - The compiled-in backend set lives in `tessera-app` (`NativePlatform::compiled_backends`), never in `tessera-backend`. This crate knows no concrete adapter and identifies backends only by `BackendSlug`.
  - Never list concrete backends, and never load a backend as a dynamic plugin.
  - Reports capabilities per atomic `BackendOperation`. An unimplemented operation returns `UnsupportedReason`, never a silent no-op.
  - A delivered request is not an applied change. A mutation counts as `Applied` only after observed state confirms the change.
- **Allowed dependencies:**
  - Workspace: `tessera-core`.
- External: `freedesktop-desktop-entry` (Linux only), `strum`, `thiserror`, `tracing`.
  - Dev-dependencies: `tessera-backend-test-support`, `rstest`, `tempfile`, `serde_json`, `tracing-subscriber`.

## 3. Must not

- List the compiled-in backends, name a concrete adapter (`Xfwm4`, `Gnome`, `KWin`, `Macos`, `Windows`), or depend on `tessera-backend-*`, `tessera-config`, `tessera-settings`, `tessera-i18n`, `tessera-ui*`, or `tessera-app`.
- Expose OS, display-server, or toolkit handles (`x11rb::*`, `zbus::*`, `HWND`, `AXUIElement`, `gtk::*`) in facet signatures.
- Add platform `cfg` attributes only in the `WakeDescriptor`, `WakePipe` and Linux `desktop_name` exceptions recorded in this charter (`src/lib.rs`, `src/desktop_name.rs`, `src/session.rs`, `src/wake/pipe.rs`, `src/wake/descriptor.rs`).
- Declare a backend's operation set by hand: derive it from the facets it serves (`OperationSet::serving`, or `OperationSet::announced` for a peer's names). `clippy.toml` bans `OperationSet::from_slice` outside tests in every backend crate.
- Read process environment variables (`std::env::var`, `var_os`, `vars`, `vars_os`, `home_dir`). `tessera-app` reads the environment and passes `SessionFacts` down as values.

## 4. Error Model

- **Error types (all derive `thiserror::Error`):**
  - `BackendError`, `UnavailableReason`, `DegradedReason`, `UnsupportedReason`, `ExtensionIntegrityFault`, `IntegrationKind` (`src/error.rs`)
  - `DecorationRefusal` (`src/facets/decorations.rs`)
- **Conversion rules:**
  - `BackendError::code()` maps every error variant to a stable `DiagnosticCode`.
  - Adapters convert protocol failures into `BackendError` or `OperationResult`.
  - `tessera-app` converts `BackendError` into `AppError` and maps reasons to `tessera-i18n` catalog keys.
- **Bans:** Never define or return `AppError`, never return `Result<_, String>`, and never hand-write `Display` or `std::error::Error` for an error type; the reviewer checks this in the diff, no test reads source code as text.

## 5. Where new code goes

| Change | Target location |
|---|---|
| Atomic capability trait or operation outcome type | `crates/tessera-backend/src/facets/`, `src/capabilities/` and `src/operation.rs` |
| Request-observe-judge operation driver or clock rule | `crates/tessera-backend/src/driver.rs` and `src/operation.rs` |
| Event deduplication, queue overflow, or resync rule | `crates/tessera-backend/src/events/queue.rs` and `src/events/gate.rs` |
| Shared semantic contract test for all adapters | `crates/tessera-backend-test-support/src/contract/` |
| Protocol call, IPC socket, or OS handle logic | `crates/tessera-backend-<name>` |
| Pure tiling layout or window-rule decision | `crates/tessera-core` |
| Compiled-in backend set or environment variable read | `crates/tessera-app/src/platform.rs` and `src/platform/<os>.rs` |

## 6. Testing & Focal Command

- Write behavioural tests in `crates/tessera-backend/tests/` using `FakeClock` and reference drivers to verify outcome classification (`Applied`, `PendingConfirmation`, `Denied`, `Unsupported`, `Partial`), queue overflow (`Eviction`), and capability gating.
- Do not write unit tests that only check that a mock returns what the test told it to return. Do not call `thread::sleep` in tests. Advance `FakeClock` instead.
- Never test live window managers, host packages, shell scripts, or source text here.
- **Focal command:** `cargo nextest run --locked -p tessera-backend --all-targets`.

## 7. Known deviations

- Top-level window seed/tombstone tracking lives in `tessera-backend::TopLevelTracker` (`src/tracker.rs`) and `tessera-backend-macos` and `tessera-backend-windows` (through `EventSink`) use it.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
