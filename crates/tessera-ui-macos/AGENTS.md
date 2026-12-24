# tessera-ui-macos

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

The macOS AppKit UI provider (`APPKIT_PROVIDER_ID = "appkit"`). It renders the toolkit-neutral `tessera-ui` model with native AppKit controls (`NSWindow`, source-list sidebar, `NSPanel` HUD, `NSStatusItem`) and owns macOS presentation. The OS services (status item, notifications, autostart, run loop, thumbnails) live in `tessera-ui-platform-macos`.

- Realizes the trees `tessera-ui` declares with native AppKit controls (`AppKitFactory`) and resolves every visible string from `tessera-i18n` across all 10 locales.
- Consumes the macOS services of `tessera-ui-platform-macos` (tray, notification, LaunchAgent autostart, run loop, main menu, thumbnails); it never reimplements them.
- Follows the macOS Accessibility rule of the root `AGENTS.md` for any live run that needs Accessibility trust. Package with `TESSERA_BUNDLE_ID=app.tesseratiling.Smoke` and `TESSERA_CODESIGN_IDENTITY="Tessera Local Signing"`, and launch under `lockf -k /tmp/tessera-mac-ax.lock`.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Owns

- `provider.rs`: `AppKitProviderFactory` and `AppKitUiProvider`; `runtime.rs`: `AppKitRuntimeAdapter`; `hud.rs`: `AppKitHudSurface`; `lib.rs` re-exports them. Surfaces come from the `ToolkitFactory` of `tessera-ui`.
- `preferences.rs`, `preferences/` and `profile.rs`: AppKit Preferences window: the `WindowHost` of the core window controller (`window.rs`, `window/`), the page renderer (`render.rs`), widgets (`widgets/`), layout pictures (`pictures/`), permission panel, toast layer, and the AppKit component profile. The window decides nothing: sections, pages, requests, questions, timers and Escape come from `tessera_ui::preferences::window_controller`.
- `hud.rs`, `hud/`: the borderless `NSPanel` HUD overlay. It realizes the HUD tree with `AppKitFactory`, so it stays with the peers it draws with.
- `platform.rs`, `platform/host_facts.rs` and `platform/thumbnail.rs`: the application catalog, the fatal alert, the host facts and the notice thumbnail (drawn with this provider's colour table, over the primitives of `tessera-ui-platform-macos`). `platform.rs` and `error.rs` name the moved modules and `NativeError` crate-internally so the peers keep their paths.
- `preferences/permission.rs`, `preferences/permission/view.rs`, `announce.rs` and `clipboard.rs`: Accessibility permission guidance views (from capability values), VoiceOver announcements and `NSPasteboard`.
- Thread-safety invariants: AppKit views, `NSWindow`, `NSPanel`, `NSStatusItem`, and `AppKitHudSurface` (`!Send` through `PhantomData`) run only on the main thread (`MainThreadMarker`). Wake triggers signal the main `CFRunLoop`.
- DPI and scale handling: uses AppKit point coordinates, scale-aware `NSImage` and bitmap representations, and `NSScreen` scale factors without hardcoded pixel assumptions.

## `tessera-ui` commands, this crate obeys

Obeys `tessera-ui` (`AGENTS.md`, *UI rules for `tessera-ui` and `tessera-ui-*`*): this crate only picks the native widget that obeys.

- No new visual literal outside the closed list of visual values, and no branch for one page or one control id. Check the diff for both before you commit.

## Must not

- Use private macOS APIs (`CGS*` or undocumented AppKit selectors), or run bare `cargo test` binaries that trigger macOS Accessibility prompts.
- Duplicate section tables, config keys, catalog IDs, offer rules, layout cycle-order splits, or colour palettes from `tessera-ui`.
- Mutate AppKit views off the main thread, or decide appearance from dark-theme string names instead of `tessera-ui` tokens and `NSAppearance`.
- Hold OS services (tray, notification, autostart, run loop): they belong to `tessera-ui-platform-macos`, which no provider reimplements.
- Read `std::env` or depend on `tessera-config` or `tessera-backend*`. Receive values from the composition root.

## Error model

- Defines `PrefsError` (`src/error.rs`), which wraps `NativeError` of `tessera-ui-platform-macos`. It derives `thiserror::Error`.
- Converts failures into `tessera_ui::UiError`, `tessera_ui::AutostartError`, or queued `tessera_ui::UiRuntimeFailure` values drained through `AppLifecycle::take_failures`.
- Never names `AppError`, never implements `Display` or `Error` by hand, and never returns `Result<_, String>` in new functions.

## Where new code goes

- AppKit widget construction, `NSAccessibility` wiring and `NSPasteboard`: here. `CFRunLoop` wakeup, `UNUserNotificationCenter`, `NSStatusItem` and LaunchAgent mechanism: `tessera-ui-platform-macos`.
- Section structure, page planning, control specs, validation rules, localized text keys, or design tokens: `tessera-ui`.

## Testing and focal command

- Cross-platform unit tests run on any host without opening AppKit windows.
- Native main-thread AppKit tests (`harness = false`, `test = false`) are two binaries, `tests/native_views.rs` (windows and views) and `tests/native_loop.rs` (cases that own the `NSApplication` run loop), plus the thin `provider_core_values.rs`. Each lists its cases (one module each, `pub fn run`) for `tessera_backend_test_support::runner::run_cases`, which runs every case in a child process on its own main thread: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact` runs one. They run on macOS in a logged-in GUI session. Runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock`.
- Every harness-less test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`. The helper in `tests/common/mod.rs` gives the adapter a fixed, granted Accessibility probe, so the run never calls `AXIsProcessTrusted`. A test that checks the permission flow itself keeps the real probe and runs under the `app.tesseratiling.Smoke` bundle.
- Peer conformance (`tests/factory/peer_factory.rs`): `assert_peers_conform::<AppKitProfile>` and `peer_violations` read the realized views back (class, accessibility name, frame, state) and compare them with the tree the core declared and the frames `solve` gives with `AppKitTable`; the position tolerance is `1` point (AppKit measures text in fractional points and the read-back rounds each edge; `0` fails 73 nodes) and may never pass `PEER_TOLERANCE_CEILING` (`assert_tolerance_ratchet`). `assert_names_follow_tree` realizes `poisoned(&tree)` and requires the peer names to follow it. Probe (`tests/parts/probe.rs`): the shell and every page of the window, the tray menu and the HUD are realized with `DrawnValues::DEFAULT`, then restructured with `DrawnValues::PROBE`; a node that keeps its place and its drawn values fails. Both run under the `app.tesseratiling.Smoke` bundle.
- Tests check Tessera application behavior only. Never write tests that check CI workflows, shell scripts, package recipes, documentation text, or host macOS hardware and OS strings.
- Focal command: `cargo nextest run --locked -p tessera-ui-macos`
- Cross-target lint: `cargo clippy --target aarch64-apple-darwin -p tessera-ui-macos -- -D warnings`

## Allowed dependencies

- Workspace: `tessera-core`, `tessera-i18n`, `tessera-ui`, `tessera-settings`, `tessera-ui-tables`, `tessera-ui-platform-macos`
- External (AppKit family, here and in tessera-backend-macos): `block2`, `objc2`, `objc2-app-kit`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-foundation`, `objc2-quartz-core`
- External: `thiserror`

## Main files

|File|Responsibility|
|---|---|
|`Cargo.toml`|Manifest: the test targets, the preview example and the macOS-only dependencies.|
|`src/lib.rs`|Module declarations and the public re-exports of the entry points.|
|`src/provider.rs`|`AppKitProviderFactory`, `AppKitUiProvider`: the provider.|
|`src/runtime.rs`|`AppKitRuntimeAdapter`: the AppKit runtime and hosts.|
|`src/peers.rs`, `src/peers/factory.rs`|`AppKitFactory`: one native peer per node of a `tessera-ui` tree.|
|`src/peers/window.rs`|Windows, dialogs, sheets and the surfaces that own one.|
|`src/peers/sidebar.rs`, `src/peers/hud.rs`, `src/peers/tray.rs`|Peers of the source-list sidebar, the HUD tree and the tray menu.|
|`src/profile.rs`|Which native AppKit component realizes each kind of node.|
|`tessera-ui-tables::macos`|The native design values (Apple HIG) live in the `tessera-ui-tables` crate; `src/peers/text.rs` checks its `SYSTEM_FONT_SIZE` against AppKit.
|`src/preferences.rs`, `src/preferences/window.rs`|The Preferences window: `PrefsController` (the registered actions) and `App` (the core `WindowController` plus the native `WindowHost`).|
|`src/preferences/render.rs`|`PageView`: the `PageRenderer` of AppKit, one page realized with `AppKitFactory` peers.|
|`tests/window/window_contract.rs`|The window contract of the kit against the native window (`MacHarness`), a case of `native_views`.|
|`src/hud.rs`|The `NSPanel` HUD: borderless and non-activating; it takes clicks only when the notice has buttons.|
|`src/preferences/permission.rs`|Accessibility permission model and panel.|
|`src/error.rs`|`PrefsError`.|
|`tests/factory/peer_factory.rs`|Peer conformance against the declared tree, and the layout invariants of every swept page.|
|`tests/parts/probe.rs`|Probe: realized values must follow the core's drawn values.|

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Provider source (see `src/AGENTS.md`) |
| `examples/` | Preview programs (see `examples/AGENTS.md`) |
| `tests/` | Integration and native AppKit tests (see `tests/AGENTS.md`) |

## Known deviations

- Native harness ports stay public in this crate because they read private window state: `MacHarness`, `ShellFacts`, `PageForTest` and the `*_for_test` setters (`set_work_area_width_for_test`, `set_accessibility_probe_for_test`, `set_reduce_motion_for_test`); the listeners are `set_announcement_tap` and `set_front_tap`, the fault port is `AppKitRuntimeAdapter::with_faults`. Their implementations live in `tests/common` and `tessera-ui-test-support`.
- Echo tests in `src/provider/tests.rs` and `src/preferences/window/tests.rs` assert some source literals instead of observable behavior.
## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
