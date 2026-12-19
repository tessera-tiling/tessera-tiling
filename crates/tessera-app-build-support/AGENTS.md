# tessera-app-build-support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Responsibility

Build-time helpers of `tessera-app` (`publish = false`): code its `build.rs` runs and its tests exercise. It exists so the build script and the tests share one source file instead of including each other's by `#[path]`.

## Main files

| File | Responsibility |
|---|---|
| `src/lib.rs` | Declares the modules |
| `src/winui_runtime.rs` | Stages the pinned self-contained Windows App Runtime beside the built `tessera.exe` and `tessera-gui.exe`; reads `runtime.lock` (`RUNTIME_LOCK_RELATIVE`, relative to the `tessera-app` manifest directory) |

## Owns

- Allowed dependencies: `std` only.

## Must not

- Depend on any `tessera-*` crate or be a normal dependency of a runtime crate: only `tessera-app`'s `[build-dependencies]` and `[dev-dependencies]`.
- Read paths other than those the caller passes in (the caller owns `CARGO_MANIFEST_DIR` and `OUT_DIR`).

## Testing

`cargo nextest run -p tessera-app --test windows_and_platform` (the `winui_runtime_stage` module).
