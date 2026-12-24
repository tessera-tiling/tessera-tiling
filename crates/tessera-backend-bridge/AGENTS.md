# tessera-backend-bridge

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-backend-bridge` is the shared driver of the two compositor-extension backends (GNOME Shell and KWin). It is named like a backend but is not an adapter: it drives no compositor, opens no socket, and registers no backend. It holds what both bridges do the same way, so each adapter supplies only what differs.

- The serde wire types both bridges share: `WireRect`, `WindowStateAction`, `Observation`, `WindowStateDto`, `WireOperationResult`, the typed outcome `OperationReply`, `WireWindowType`.
- The session driver: `BridgeSessionDriver<P: CompositorPlatform>` implements `SessionDriver` and every facet once (`CompositorPlatform` is what a compositor adds; its client carries mutating requests through `BridgeMutationTransport`).
- The paged snapshot, resync, cache and inspection core (`BridgeSessionCore`, `CompositorBridgeClient`).
- The wire policy both scripts enforce (`ExtensionPolicy`): one value, one renderer per artifact (the GNOME `POLICY` block, the KWin script constants).

This crate must obey `tessera-backend`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

| File | Responsibility |
|---|---|
| `src/lib.rs` | Module list and the public re-exports (including `gate`) |
| `Cargo.toml` | Manifest; the conformance kit (`tessera-backend-test-support`) is a dev-dependency only |
| `src/preapply.rs` | Known deviation (the rules belong in `tessera-backend`): geometry rules decided from the last snapshot before a request is sent |
| `src/kernel_edid.rs` | `kernel_edid`: the EDID of a port from `/sys/class/drm`, for both compositors |
| `src/wire.rs` | Wire types, `OperationReply`, `WireRect` conversions |
| `src/driver.rs` | `BridgeSessionDriver` and its `SessionDriver` implementation |
| `src/driver/platform.rs` | `CompositorPlatform`: what a compositor supplies |
| `src/driver/facets.rs` | The facet implementations of `BridgeSessionDriver` |
| `src/session.rs` | `BridgeSessionCore`, `CompositorBridgeClient`, `fault_error` |
| `src/policy.rs` | `ExtensionPolicy` and its two renderers |
| `src/window_type.rs` | `WireWindowType` and its mapping to `tessera-core` |
| `src/transport.rs`, `src/events.rs`, `src/hotkeys.rs`, `src/bridge.rs` | Command transport and judging, event routing, hotkey ids, faults and limits |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Wire types, shared driver, session core, policy (see `src/AGENTS.md`) |
| `tests/` | The `contract` target: the backend conformance kit over `BridgeSessionDriver` and an in-memory `CompositorPlatform`, and the bridge limits; the `src_units` target (see `tests/AGENTS.md`) |

## Owns

- **Invariants:** `#![forbid(unsafe_code)]`; `clippy::disallowed_methods` is denied outside tests. Every wire struct and enum denies unknown fields.
- **Platform `cfg`:** `src/driver.rs` and `src/driver/platform.rs` name `unix` (the wake descriptor); `src/driver.rs` and `src/driver/facets.rs` name `target_os = "linux"` (the application-name provider reads `/proc`). The crate is a backend-family crate, which `AGENTS.md` at the repository root allows.
- **Allowed dependencies:** `serde`, `serde_json`, `tessera-backend`, `tessera-core`, `strum`, `thiserror`, plus neutral leaf crates. Depended on only by `tessera-backend-gnome`, `tessera-backend-kwin` and `tessera-app`; `crates/tessera-backend/tests/dependency_rules.rs` enforces it.

## Must not

- Become an adapter: no I/O except files that the Linux kernel publishes under `/proc` and `/sys`, no `BackendFactory`, no code that talks to a compositor.
- Name a concrete adapter, depend on `tessera-backend-*`, or expose OS, display-server or toolkit handles.
- Let `tessera-backend` depend on this crate.
- Take a third compositor's differences: a platform that differs from GNOME and KWin adds an associated item to `CompositorPlatform`, never a branch on a name.

## Where new code goes

| Change | Target location |
|---|---|
| Behaviour every bridge backend shares (a facet, a mutation, a tick rule) | `src/driver.rs`, `src/driver/facets.rs` |
| What one compositor does differently | that adapter's `CompositorPlatform` implementation |
| A request one bridge client sends | `BridgeMutationTransport` here, implemented in the adapter's client |
| A value both scripts enforce | `src/policy.rs` |
| Wire type used by one bridge | that adapter's protocol module (`crates/tessera-backend-gnome/src/protocol.rs`, `crates/tessera-backend-kwin/src/protocol.rs`) |
| Fault, limit or paging rule | `src/bridge.rs` |

## Testing & Focal Command

- Test the driver against a fake `CompositorPlatform` (`tests/src_units/driver.rs`); write exact JSON bytes for each wire type.
- The `contract` target (`tests/contract/`) runs `conformance::run` of `tessera-backend-test-support` over the driver once; the GNOME and KWin harnesses then prove only their platform binding. `dependency_rules` requires this target (R5).
- **Focal command:** `cargo nextest run --locked -p tessera-backend-bridge`; contract only: `cargo nextest run --locked -p tessera-backend-bridge --test contract`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
