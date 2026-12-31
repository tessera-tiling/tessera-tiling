# tessera-backend-macos

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

The macOS Accessibility (`AXUIElement`) and CoreGraphics (`CGWindowList`) adapter. It provides mechanism only and implements `request(op)` and `observe()` under Transparency, Consent, and Control (TCC) trust (`AXIsProcessTrusted`).

- Checks attribute settability (`AXUIElementIsAttributeSettable`) before every write. Confirms geometry and focus changes through AX read-back.
- Reports Spaces operations (`WorkspaceEnumerate`, `WorkspaceObserve`, `WorkspaceActivate`, `WindowWorkspaceMove`) and maximize operations (`WindowMaximize`, `WindowUnmaximize`) as unavailable (`UnsupportedReason`) because macOS offers no public API for them.
- For every run that uses macOS Accessibility, package with `TESSERA_BUNDLE_ID=app.tesseratiling.Smoke` and `TESSERA_CODESIGN_IDENTITY="Tessera Local Signing"`, and launch with `open -n --env …` under `lockf -k /tmp/tessera-mac-ax.lock`. Runs that test the untrusted state use `app.tesseratiling.SmokeNoGrant`.

This crate must obey `tessera-backend`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|Crate entry. Declares the modules below.|
|`src/adapter.rs`|`MacOsAxFactory`: capability construction and TCC revalidation.|
|`src/session.rs`|`MacOsAxSession` driver and facet wiring.|
|`src/session/write.rs`|Mutating operations with attribute-settable check and read-back.|
|`src/session/inventory.rs`, `events.rs`, `hover.rs`|Window inventory, AX event intake and the pointer hit-test (`HoverTracker`).|
|`src/session/outputs.rs`, `pointer.rs`, `hotkeys.rs`, `inspection.rs`|Output, pointer, hotkey and inspection facets.|
|`src/registry.rs`|Stable window ids.|
|`src/contracts.rs`|`MacOsKeymap` (`ProtocolKeymap`) and the geometry `Mechanism`.|
|`src/client.rs`, `src/client/model.rs`|`AxClient` trait seam and the values it reports.|
|`src/client/system.rs`, `system/attributes.rs`, `snapshot.rs`, `ax.rs`, `tracking.rs`|`SystemAxClient`: real AX and CoreGraphics calls; attribute reads, the window snapshot, the `AxClient` impl and the per-window read bookkeeping (`LastKnown`, `RetryBudget`; known deviation: these rules belong in `tessera-backend`).|
|`src/client/system/observer.rs`, `observer/`, `pick.rs`|`AXObserver` event producers (per-application context in `app.rs`, notifications and mouse monitors in `monitors.rs`) and the click-pick overlay.|
|`src/client/hotkey.rs`, `keyboard.rs`|Carbon hotkey registration and symbolic keyboard layout.|
|`src/error.rs`|`AxError`, `DisplayReadError` and mapping to `BackendError`.|
|`src/mock.rs`, `src/mock/`|`MockAxClient`, `AxWriteAction`, `ax_window`: the in-memory `AxClient` test double, compiled only with the non-default `test-doubles` feature; no shipped target enables it.|
|`tests/contract/`|Shared contract tests: capabilities, permissions, geometry, outputs, drag.|
|`tests/smoke_macos/`, `tests/smoke_macos_live/`|Live tests that need Accessibility trust.|
|`Cargo.toml`|Manifest: the `test-doubles` feature and the test targets (`contract`, `macos_behavior`, `smoke_macos`, `src_units`, `macos_live`).|

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Adapter, session, `AxClient` seam and system client (see `src/AGENTS.md`) |
| `tests/` | Mock-client contract tests and signed-bundle live tests (see `tests/AGENTS.md`) |

## Owns

- `adapter.rs`, `session/`, and `registry.rs`: `MacOsAxFactory`, `MacOsAxSession` (`session.rs`), capability reporting with runtime TCC revalidation, and window ID bookkeeping.
- `client.rs` and `client/`: the `AxClient` trait seam, `SystemAxClient` (`#[cfg(target_os = "macos")]`), `AXObserver` notifications, and interactive window picking. Production `unsafe` is denied by `src/lib.rs` except in `client/system`, `client/hotkey`, and `client/keyboard`; the `macos_live` runner (`tests/smoke_macos_live/`) also opts into `unsafe`.
- `hotkeys.rs`: pure chord-to-Carbon keycode translation and the hotkey client seam types. `client/hotkey.rs` registers through Carbon `RegisterEventHotKey`.
- `error.rs`: `AxError` and `DisplayReadError` mapping to `BackendError`.
- Thread-safety invariants: `AxClient` implementations are `Send + Sync`. `AXObserver` and `CFRunLoop` sources run on their dedicated observation run loop.
- Coordinate and DPI/scale handling: converts between Cocoa bottom-left screen coordinates and CoreGraphics top-left coordinates. Validates display backing scales as exact `RationalScale` values on the `1/120` or `1/1000` grid and never substitutes a fallback scale.

## Must not

- Call private `CGS*` or SkyLight CoreGraphics SPIs, or any undocumented macOS framework symbol.
- Run bare `cargo test` or example binaries, per-run bundle IDs, or ad-hoc signed bundles that trigger macOS Accessibility prompts.
- Call `AXUIElement` APIs from background threads without run-loop handling, or mix Cocoa bottom-left and CoreGraphics top-left coordinates.
- Decide presentation, such as if a UI control is visible. Pass capability facts to `tessera-ui` through the composition root.
- Hold policy: deadline classification, event-queue policy, backoff, thresholds, or tiling decisions.
- Read `std::env` or depend on `tessera-config` or `tessera-ui*`.

## Error model

- Defines `AxError` and `DisplayReadError` (`src/error.rs`) and `HotkeyError` (`src/hotkeys.rs`). Each type derives `thiserror::Error`.
- Translates adapter errors into `tessera_backend::BackendError` (`map_ax_error_to_backend_error`, `map_display_error`).

## Where new code goes

- `AXUIElement`, `CGWindowList`, Carbon hotkey calls, and TCC permission state: here.
- Shared operation driver, tracker state machine, or a rule every backend obeys: `tessera-backend`.
- Protocol-neutral window eligibility verdicts or tiling policy: `tessera-core`.

## Testing and focal command

- Cross-platform unit and contract tests run against `MockAxClient` on any host.
- Live Accessibility tests (`macos_displays_live`, `macos_screen_windows_live`, `macos_fullscreen_live`, `macos_input_source_live`, `macos_client_limits` and `macos_reconcile_probe`, the cases of the one `macos_live` runner binary; `macos_active_window_live`, `macos_hotkeys_live`) run only on macOS inside the signed `app.tesseratiling.Smoke` bundle under `lockf -k /tmp/tessera-mac-ax.lock`.
- Never write tests that check host macOS version and hardware strings.
- Focal command: `cargo nextest run --locked -p tessera-backend-macos`
- Cross-target lint: `cargo clippy --target aarch64-apple-darwin -p tessera-backend-macos -- -D warnings`

## Allowed dependencies

- Workspace: `tessera-backend`, `tessera-core`
- External (AppKit family, only here and in tessera-ui-macos): `block2`, `objc2`, `objc2-app-kit`, `objc2-application-services`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-foundation`
- External: `libc` (macOS only), `thiserror`, `tracing`; `tracing-subscriber` (dev only)

## Known deviations

- `src/client/system/observer.rs` keeps its own warm-up and resync loop. That rule belongs in `tessera_backend::tracker`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
