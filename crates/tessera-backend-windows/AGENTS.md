# tessera-backend-windows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

The Windows 11 window management adapter over documented Win32 (`User32`), Desktop Window Manager (`DWM`), and `IVirtualDesktopManager` APIs. It provides mechanism only and implements `request(op)` and `observe()` behind the `Win32Client` trait seam.

- Never elevates privileges. A User Interface Privilege Isolation (UIPI) refusal (`ERROR_ACCESS_DENIED`) returns `OperationResult::Denied` with `DiagnosticCode::PermissionRequired` and performs no retry or injection.
- Checks `IsHungAppWindow` before each synchronous window call. Known deviation: `src/session.rs` judges the result for a window that does not answer (`Denied` with `RequestFailed`); that judgement belongs in `tessera-backend`.
- Confirms focus changes by re-reading `GetForegroundWindow`.
- Returns `None` for `WorkspaceEnumeration`, `WorkspaceActivation`, and `WindowWorkspaceMove` because `IVirtualDesktopManager::MoveWindowToDesktop` only moves windows owned by the calling process and Tessera never calls undocumented COM interfaces.
- Keeps zero UI toolkit code. Windows UI lives in `tessera-ui-windows` (WinUI 3) and `tessera-ui-platform-windows`.

This crate must obey `tessera-backend`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

|File|Responsibility|
|---|---|
|`Cargo.toml`|Manifest: the Windows-only `windows` features, the `test-doubles` feature and the four test targets.|
|`src/lib.rs`|Crate entry. Declares the modules below.|
|`src/adapter.rs`|`WindowsUser32Factory`: probe and session creation.|
|`src/error.rs`|`Win32CallError` and its classification.|
|`src/hotkeys.rs`|Chord to `RegisterHotKey` mapping.|
|`src/fake.rs`|`FakeWin32Client`, the deterministic `Win32Client` test double, compiled only with the non-default `test-doubles` feature; no shipped target enables it.|
|`src/session.rs`|`WindowsUser32Session` driver.|
|`src/session/{focus,hotkeys,outputs,pick,placement,pointer,window_state,fullscreen}.rs`|One module per operation family.|
|`src/session/snapshot.rs`, `desktops.rs`|Window inventory and virtual-desktop ids.|
|`src/session/geometry.rs`|Monitor lookup, DPI and DWM frame-bound conversion.|
|`src/session/events.rs`|System events mapped to backend events; pick lifecycle.|
|`src/client.rs`|`Win32Client` trait seam.|
|`src/system/`|`SystemWin32Client` over live Win32 (only `unsafe` FFI).|
|`src/events.rs`, `src/pump.rs`|Platform-neutral WinEvent production and pump thread protocol.|
|`src/eligibility.rs`|Window eligibility.|
|`src/pick.rs`|Platform-neutral click-pick decoding and the window a click names.|
|`src/types.rs`|Neutral types, Win32 error codes, desktop GUID newtypes.|
|`tests/contract.rs` (`windows_session_contract.rs`)|Main contract test of the session over the fake client.|

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Factory, session driver, `Win32Client` seam, system client (see `src/AGENTS.md`) |
| `tests/` | Contract tests over `FakeWin32Client` and Windows-only native tests (see `tests/AGENTS.md`) |

## Owns

- `adapter.rs` and `session/`: `WindowsUser32Factory` and `WindowsUser32Session` (`session.rs`), with `desktops.rs`, `events.rs`, `snapshot.rs`, `geometry.rs` and `inspection.rs` per concern, and one facet module per operation family (`focus.rs`, `fullscreen.rs`, `hotkeys.rs`, `outputs.rs`, `pick.rs`, `placement.rs`, `pointer.rs`, `window_state.rs`).
- `client.rs`: the `Win32Client` trait seam (`Send + Sync`); `error.rs`: `Win32CallError`; `hotkeys.rs`: the chord to `RegisterHotKey` mapping. The `FakeWin32Client` double is in `fake.rs`, behind the `test-doubles` feature.
- `system/`: `SystemWin32Client` (`#[cfg(windows)]`), the only module tree that opts in to `unsafe` Win32 FFI (`conv.rs`, `monitors.rs`, `probe.rs`, `pick_hooks.rs`, `pump_thread.rs`).
- `events.rs`, `pump.rs`, `eligibility.rs`, `pick.rs`, and `types.rs`: WinEvent hook integration, dedicated message pump, Z-order and top-level window tracker, eligibility traits, click picker, and Win32 records.
- Thread-safety invariants: `Win32Client` is `Send + Sync`. WinEvent hooks and hotkey registrations run on the dedicated message-pump thread (`src/pump.rs`) with bounded channel handoff.
- DPI and scale handling: compensates for invisible DWM drop-shadow borders (`DWMWA_EXTENDED_FRAME_BOUNDS`) and per-monitor DPI scaling (`Win32_UI_HiDpi`). Places a window a second time when a cross-DPI move changes its frame margins.

## Must not

- Call undocumented `NtUser` syscalls or private/undocumented Virtual Desktop COM IIDs.
- Place windows with raw `GetWindowRect` without adjusting for `DWMWA_EXTENDED_FRAME_BOUNDS`, or call `SetWindowPos` or `ShowWindow` on hung windows without checking `IsHungAppWindow`.
- Hold policy: deadline classification, event-queue policy, backoff, thresholds, or tiling decisions.
- Keep a local event-queue implementation. Use `tessera_backend::EventQueue` (`Eviction`).
- Read `std::env` or depend on `tessera-config`, `tessera-ui*` or WinUI 3.

## Error model

- Defines `Win32CallError` (`src/error.rs`), derived with `thiserror::Error` (`AccessDenied`, `WindowGone`, `Unresponsive`, `ApiError`).
- Maps Win32 and `HRESULT_FROM_WIN32` failures into `tessera_backend::BackendError` or `OperationResult::Denied`. A denial carries a `tessera_backend::DiagnosticCode`. The mapping is `WindowsUser32Session::map_call_error` in `src/session.rs`.

## Where new code goes

- A Win32 (`User32`, `DWM`, `IVirtualDesktopManager`) call, WinEvent hook, DPI or border calculation, or Windows quirk: here.
- Shared operation driver, the top-level tracker state machine (`tessera_backend::TopLevelTracker`), or a rule every backend obeys: `tessera-backend`.
- Protocol-neutral window eligibility verdicts or tiling policy: `tessera-core`.

## Testing and focal command

- Compiles and runs unit and contract tests on Linux, macOS, and Windows over `FakeWin32Client`.
- Never write tests that check host Windows registry build and edition strings.
- Focal command: `cargo nextest run --locked -p tessera-backend-windows`
- Cross-target Windows lint: `cargo clippy --target x86_64-pc-windows-msvc -p tessera-backend-windows -- -D warnings`

## Allowed dependencies

- Workspace: `tessera-backend`, `tessera-core`
- External (Win32): `windows`
- External: `thiserror`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
