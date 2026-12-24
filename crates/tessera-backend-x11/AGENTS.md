# tessera-backend-x11

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-backend-x11` is the Xfwm4 and X11 mechanism adapter (`#![cfg(target_os = "linux")]`, `#![forbid(unsafe_code)]`). It implements `request(op)` and `observe()` against xfwm4 4.20.0 over X11, EWMH, ICCCM, RandR, and XKB through `x11rb`.

It acts as an ordinary X11 client. At `xfwm4-4.20.0` (upstream `main.c:67-77`), the window manager selects `SubstructureRedirectMask | SubstructureNotifyMask` on the root window. This adapter selects only property and notification masks (`SubstructureNotifyMask`, `PropertyChangeMask`, RandR, and XKB events). It never selects `SubstructureRedirectMask`, never claims `WM_Sn`, and never reparents windows.

This crate must obey `tessera-backend`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

|File|Responsibility|
|---|---|
|`Cargo.toml`|Package manifest: the `test-doubles` feature and the test targets.|
|`src/lib.rs`|Crate entry: module declarations and the public re-exports (`registry`, `Xfwm4BackendFactory`, `XFWM4_SLUG`, `SessionOptions`, `TracedSession`, the shortcut ports).|
|`src/adapter.rs`|`Xfwm4BackendFactory`, `XFWM4_SLUG` and `registry()`: probes the X server and opens sessions.|
|`src/session.rs`, `src/session/`|`Xfwm4Session` and its `SessionDriver` (`driver.rs`), the X11 event drain (`drain.rs`), the managed-client inventory (`inventory.rs`) and the focus-follows-mouse filter (`mouse_focus.rs`).|
|`src/client.rs`, `src/client/`|The X client seam: window-handle checks, batched X11 requests (`batch/`) and the geometry controller with the lifecycle debounce (`controller.rs`, `controller/`; known deviation: the debounce rule belongs in `tessera-backend`).|
|`src/contracts.rs`, `src/contracts/`|The neutral `tessera-backend` facets on `Xfwm4Session`: focus and warp, geometry, workspaces, outputs, picker, pointer position and size limits.|
|`src/hotkeys.rs`, `src/hotkeys/`|Global hotkeys: passive key grabs, the `xfconf-query` inventory (`inventory.rs`), the shortcut worker (`worker.rs`) and the lock-modifier masks (`keymap.rs`).|
|`src/error.rs`|X11 fault classification into `BackendError` (`protocol_error`, `malformed`, `window_failure`).|
|`src/xfwm4.rs`, `src/xfwm4/`|The X11 and xfwm4 protocol: EWMH (`ewmh/`), RandR, XKB keyboard, decorations (`decorations.rs`, `decorations/`), debug inspection and the drag filter.|
|`tests/smoke_x11/xfwm4_semantic_contract.rs`|Shared semantic contract against the real `Xfwm4Session`.|
|`tests/contract.rs`, `tests/contract/`|The `contract` target: the backend conformance kit over the production `Xfwm4Session` on the private display; `dependency_rules` requires it (R5).|
|`tests/common/`|Live X server harness for the integration tests.|

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | The adapter roles and the `xfwm4` protocol module (see `src/AGENTS.md`) |
| `tests/` | Pure, fake-transport and live X11 integration tests (see `tests/AGENTS.md`) |

## Owns

- `src/adapter.rs`: `Xfwm4BackendFactory` (`XFWM4_SLUG = "xfwm4"`), session probe and capability declaration; `src/session.rs` and `src/session/driver.rs`: the `SessionDriver` wiring.
- `src/xfwm4/ewmh/`: EWMH and ICCCM atom table (`atoms.rs`), property decoding (`decode.rs`), client frame and Motif hints (`frame.rs`), manageability facts (`manage.rs`), property reads (`read.rs`), and `_NET_WM_STRUT_PARTIAL` work-area reservations (`strut.rs`).
- `src/client/batch/`: pipelined X11 cookie bursts (`collect.rs`), tick-scoped property read cache (`read_cache.rs`), and transport abstraction (`transport.rs`).
- `src/client/controller.rs` and `src/client/controller/`: geometry request and frame-extents reconciliation (`geometry_controller.rs`) and window lifecycle tracking.
- `src/xfwm4/randr.rs` and `src/contracts/outputs.rs`: RandR 1.5 monitor and CRTC enumeration, EDID identity, and output cache invalidation.
- `src/xfwm4/keyboard.rs`, `src/hotkeys.rs` and `src/hotkeys/`: X11 keymap decoding, keysym resolution, passive root key grabs (`GrabKey`), and `xfconf-query` shortcut collision checks.
- `src/contracts/`, `src/xfwm4/decorations.rs`, `src/session/drain.rs`, `src/session/inventory.rs`, `src/xfwm4/mouse_filter.rs` and `src/xfwm4/debug.rs`: atomic capability facets and event drain.
- Atomic facet confirmations: every mutating operation sends the X11 or EWMH request and reads back server state before it reports `OperationResult::Applied`.
- `MouseFocusFilter` and `MouseFocusConfig` (`src/session/mouse_focus.rs`): decide when a hovered window takes focus and when the pointer moves with it, over the durations of `tessera_core::ops`. That is a rule, so it is a known deviation: it belongs in `tessera-backend`. The drag deltas (`RESIZE_MIN_DELTA`, `MOVE_MIN_DELTA`) and the modal/transient hover rule live in `tessera-backend` (`events::drag`). This crate decodes X11 events (button mask, `QueryPointer`, `WM_TRANSIENT_FOR`) and passes window ids and timestamps. Every eligibility verdict (shell component, window type, modal, transient, fixed size) is `tessera_core` `managed_verdict`, and `tessera_core::shell::is_panel_plugin_window` recognizes an Xfce panel plugin; `unmanaged_reason_for` only reduces X11 facts to its inputs. `OutputGeometry::scale` reports a known output as `RationalScale::ONE`, because X11 has no per-output scale.

## Must not

- Select `SubstructureRedirectMask`, claim `WM_Sn`, reparent windows, or compete with xfwm4.
- Claim `OperationResult::Applied` when an X11 request is only sent or flushed. Only observed window, workspace, or focus state confirms an applied outcome.
- Hold tiling policy, deadline classification, event-queue retention policy, backoff math, failure thresholds, or float verdicts.
- Depend on `tessera-config`, `tessera-ui*`, `tessera-i18n`, or `tessera-app`.
- Read `std::env` in production code or hold global mutable state; inject test clocks, inventories, spawners, cache intervals, or observers through `SessionOptions`.

## Error model

- `ChordError` (`tessera_core::actions::chord`, `#[derive(thiserror::Error)]`): reports invalid accelerator syntax, unknown modifiers, unknown keys, or unmapped keysyms.
- `MalformedKeymap` (`src/xfwm4/keyboard.rs`, `#[derive(thiserror::Error)]`): reports a server keymap whose length is not a multiple of `keysyms_per_keycode`.
- `PropertyError` (`src/xfwm4/ewmh/decode.rs`, `#[derive(thiserror::Error)]`): reports `Empty`, `Length`, or `OutOfRange` X11 property payloads.
- Adapter boundary: maps X11 wire and property errors into `tessera_backend::BackendError` (`Protocol`, `Malformed`, `Unsupported`, `Unavailable`) and `OperationResult`. Never name `AppError` or return `Result<_, String>`. `tessera-app` converts `BackendError` into `AppError` and selects the `tessera-i18n` message id.

## Where new code goes

- An X11, EWMH, ICCCM, RandR, XKB, or xfwm4 4.20.0 protocol call, property decoder, or quirk: here, in the matching module under `src/xfwm4/`; a facet in `src/contracts/`, the session loop in `src/session/`.
- A confirmation driver, event queue, or capability rule shared across backends: `tessera-backend`.
- Pure geometry math, strut arithmetic, or window eligibility policy: `tessera-core`.
- Key-name tables and the chord and accelerator grammar: `tessera-core` (`actions::keys`, `actions::chord`).

## Allowed dependencies

- Workspace: `tessera-backend`, `tessera-core`
- External (X11): `x11rb`
- External: `rustix`, `thiserror`, `tracing` (and `gio`, dev only)

Why `gio` is a dev dependency: `tests/smoke_x11/wake_fd_live.rs` (a module of the `smoke_x11` target) proves that handing the wake descriptor to `gio::Socket` leaves the file status flags alone.

## Testing and focal commands

- Pure unit and fake-transport tests run without an X server:
  `cargo nextest run --locked -p tessera-backend-x11 --lib --test src_units`
- Pure integration tests (keymap, chords, codec) run directly:
  `cargo nextest run --locked -p tessera-backend-x11 --test x11_behavior`
- Live X11 and xfwm4 contract tests MUST run inside the isolated display harness, never against the user's display:
  the `x11` live session runs `cargo nextest run --locked -p tessera-backend-x11 --test smoke_x11 --run-ignored only` (add a module filter such as `xfwm4_semantic_contract::` to narrow; `--test smoke_x11_wm_restart` replaces the window manager and runs last)
- The conformance kit runs in its own target on the `x11` or `x11-dummy` live session: `cargo nextest run --locked -p tessera-backend-x11 --test contract --run-ignored only` (elsewhere it prints `UNRUN`).
- Multi-monitor RandR dummy-driver tests run under the `x11-dummy` profile:
  the `x11-dummy` live session runs `cargo nextest run --locked -p tessera-backend-x11 --test smoke_x11 randr_dummy --run-ignored only`

## Known deviations

- Frame-request timing and the frame verdict (`SETTLE_TIMEOUT`, `CSD_LEAVE_HOLD_GRACE`, `CSD_EXTENTS_QUIET`) live in `tessera_backend::timing` and `tessera_backend::FrameRequestLedger`. The X11 controller only supplies the observed extents and instants. The safety-refresh interval of the read cache is `tessera_core::ops::SAFETY_REFRESH`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
