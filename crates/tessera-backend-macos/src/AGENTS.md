# crates/tessera-backend-macos/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The macOS Accessibility and CoreGraphics adapter: factory with TCC revalidation, the session driver and its facets, the `AxClient` seam with a real system client and a mock, window id bookkeeping, hotkey chord translation and the error types.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Lints (`clippy::disallowed_methods`, `disallowed_macros` denied outside tests), module list; `unsafe` denied except in the client modules the charter names |
| `adapter.rs` | `MacOsAxFactory`: capability construction and TCC revalidation |
| `registry.rs` | Stable window ids (dead code allowed off macOS) |
| `error.rs` | `AxError`, `DisplayReadError`, the mapping to `BackendError`, and the poison-tolerant `lock`/`recover` |
| `contracts.rs` | `MacOsKeymap` (`ProtocolKeymap`) and the geometry `Mechanism` |
| `hotkeys.rs` | Pure chord-to-Carbon keycode translation, `HotkeyError`, client seam types |
| `client.rs` | `AxClient` trait seam (values in `client/model.rs`) and its pure helper tests (usable area, scale, CG geometry) |
| `mock.rs`, `mock/` | `MockAxClient`: the in-memory `AxClient` test double, behind the non-default `test-doubles` feature |
| `session.rs` | `MacOsAxSession`: the session driver and facet wiring (submodules in `session/`) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `client/` | `SystemAxClient`, Carbon hotkey, keyboard layout, AX notification names (see `client/AGENTS.md`) |
| `session/` | `MacOsAxSession` and its facets (see `session/AGENTS.md`) |
| `mock/` | Parts of `MockAxClient` (see `mock/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- No private `CGS*` or SkyLight symbols. Never mix Cocoa bottom-left and CoreGraphics top-left coordinates.
- Never read `std::env`. Spaces and maximize operations stay unsupported.
- New `unsafe` only in `client/system`, `client/hotkey` and `client/keyboard`, as the charter allows.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-macos` (mock-based, any host). Live Accessibility runs only in the signed `app.tesseratiling.Smoke` bundle (see `../AGENTS.md`).

### Common Patterns
Trait seam (`AxClient`) with a system implementation under `cfg(target_os = "macos")` and a mock for tests; protocol facts kept free of AppKit so Linux tests them; policy belongs in `tessera-backend`.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`objc2` family, `block2`, `thiserror`, `tracing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
