# crates/tessera-backend-windows/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Windows 11 adapter over documented User32, DWM and `IVirtualDesktopManager`. Everything except `system/` compiles on every host and runs over the `Win32Client` trait seam; `system/` (`#[cfg(windows)]`) is the only code with live Win32 FFI.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Lints, module list with platform gates |
| `adapter.rs` | `WindowsUser32Factory`: probe and session creation |
| `error.rs` | `Win32CallError` and its classification |
| `hotkeys.rs` | Chord to `RegisterHotKey` mapping |
| `fake.rs` | `FakeWin32Client`, the `Win32Client` test double, behind the `test-doubles` feature |
| `session.rs` | `WindowsUser32Session`: the session driver and its capability facets |
| `system.rs` | `SystemWin32Client`, the real `Win32Client` (`#[cfg(windows)]`) |
| `client.rs` | `Win32Client` trait seam (`Send + Sync`) |
| `contracts.rs` | Neutral `tessera-backend` contract implementations for User32/DWM |
| `types.rs` | Neutral types, Win32 error codes, desktop GUID newtypes |
| `eligibility.rs` | Window eligibility from the top-level windows Win32 reports |
| `events.rs`, `pump.rs` | Platform-neutral WinEvent production and the pump thread protocol |
| `pick.rs` | Platform-neutral click-pick decoding and the window a click names |

## Subdirectories
| Directory | Purpose |
|---|---|
| `session/` | `WindowsUser32Session` and facets (see `session/AGENTS.md`) |
| `system/` | `SystemWin32Client` over live Win32 (see `system/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Only documented Win32 APIs; no private COM IIDs or `NtUser` syscalls. Workspace operations stay unsupported.
- A UIPI refusal is `OperationResult::Denied` with `DiagnosticCode::PermissionRequired`; check `IsHungAppWindow` before synchronous window calls.
- Keep `FakeWin32Client` deterministic. It models what the real client does (UIPI refusal, hung windows, DPI frame margins), so contract tests run on any host.
- Use `tessera_backend::EventQueue`; keep no local queue.
- Platform-neutral modules must not name a Windows type; those gates belong in `system/`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-windows`; cross-lint `cargo clippy --target x86_64-pc-windows-msvc -p tessera-backend-windows -- -D warnings`.

### Common Patterns
Trait seam with a fake for tests; pure decision modules free of Win32 types.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`windows` (only here and in `tessera-ui-windows`), `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
