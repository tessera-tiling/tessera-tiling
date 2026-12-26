# tessera-ui-qt

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

This crate is the Qt 6 / QML / Kirigami UI provider for KDE Plasma and LXQt sessions on Linux. It is responsible for the Preferences window and the HUD drawn in QML, the `cxx-qt` bridges that feed them from `tessera-ui` trees, and the Qt runtime (application object, single instance on the session bus, timers, clipboard). It is a plain library (`rlib`, library name `tessera_ui_qt`): the plugin library `tessera-ui-plugin-qt` exports `QtProvider` as the runtime shared library `libtessera_ui_plugin_qt.so`, because only plugin libraries are `cdylib` (`dependency_rules`, R4) and Cargo builds every crate type of a dependency (rust-lang/cargo#11232). The `links = "tessera_ui_qt"` key carries the build script's `qt_available` metadata to that crate, so it builds empty exactly when this crate is the stub without Qt. The `tessera` binary links no Qt libraries at compile time. This crate does not decide what a screen shows or how it looks.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Owns

- `src/lib.rs` and `src/provider.rs`: idempotent QML module initialization (`init()`, `app.tesseratiling.tessera`) and `QtProvider`.
- `src/runtime.rs`, `src/platform/instance.rs`, and `src/platform/shim.rs` (`cpp/shim.cpp`, `cpp/shim.h`): `QtRuntime` (the application duty traits), single-instance D-Bus session claim (`Instance`), descriptor watches, clipboard integration, and the C++ shim (`src/platform/shim.rs`).
- `src/platform/bridge.rs`, `src/platform/bridge/`, `src/platform/areas.rs`, `src/platform/layouts.rs`, and `src/platform/settings.rs`: `cxx-qt` `QObject` bridges connecting Rust `tessera-ui` view models to QML properties and invokables.
- `src/preferences/window.rs`, `src/hud.rs`, `src/preferences/navigation.rs`, `src/preferences/pictures.rs`, `src/peers.rs`, `src/peers/factory.rs`, `src/peers/json.rs`, `src/profile.rs`, `src/preferences/pictures/diagram.rs`, and `src/peers/recorder.rs`: QML window state, `QtHud` overlay (painted from the HUD parts the factory realizes), layout preview rendering, and Qt key chord conversion.
- `qml/`: Qt Quick Controls, Kirigami, and Kirigami Addons views (`PreferencesWindow.qml`, `Sidebar.qml`, `RowDelegate.qml`, `LayoutGalleryPanel.qml`, `AreasPanel.qml`, `RulesPagePanel.qml`, `AboutPanel.qml`, `HudWindow.qml`).
- Native control rule (`AGENTS.md`, *Before you write your own*): uses native Qt Quick Controls, Kirigami, and Kirigami Addons controls first. Any custom-drawn QML or C++ control requires a `Native-Check` and `Repo-Check` record with an accepted reason.

## `tessera-ui` commands, this crate obeys
Obeys `tessera-ui` (`AGENTS.md`, *UI rules for `tessera-ui` and `tessera-ui-*`*): this crate only picks the native widget that obeys.

- No new visual literal, and no branch for one page or one control id. Check the diff for both before you commit.

## Must not

- Build off Linux or when Qt 6 is absent (`#![cfg(all(target_os = "linux", tessera_qt_available))]`), or allow `unsafe` outside `src/platform/shim.rs` and the `cxx-qt` bridge files beside it (`bridge.rs` and one file per page); the crate denies it (`#![deny(unsafe_code)]`).
- Duplicate section tables, preference keys, localized text tables, offer rules, palettes, or layout cycle-order rules from `tessera-ui`.
- Put business or configuration policy in QML files or `cxx-qt` bridge methods. QML renders typed properties from the Rust bridge and dispatches user edits back as `PreferencesChange` values.
- Hardcode user-facing English or Portuguese strings in `.qml` or `.rs` files, or branch on hardcoded control anchor strings in QML instead of typed presentation roles.
- Depend on `tessera-config` or any backend crate (`tessera-backend*`) in production dependencies.
- Be a `cdylib` or export the plugin entry (`export_ui_plugin!`): that is `tessera-ui-plugin-qt`.

## Error Model

- Defines typed `thiserror::Error` enums and structs: `InstanceError` (`src/platform/instance.rs`), `PageRowsError` (`src/peers/factory.rs`), and `ShimError` (`src/platform/shim.rs`).
- Maps runtime, D-Bus, and control failures into `tessera_ui::UiError`, `tessera_ui::UiRuntimeError`, `tessera_ui::UiRuntimeFailure`, or `tessera_ui::ChangeFailure`.
- Never names `AppError`, never implements `Display` or `std::error::Error` by hand, and never returns `Result<_, String>`.

## Minimum Qt

- The minimum is Qt 6.8 with Kirigami 6.13 (Debian 13). Use a newer Qt or Kirigami name only behind a check of the version or of the name, with a fallback that works on Qt 6.8.
- A newer API is bound by name, only where it exists, with the older state as fallback: the accessible expanded state exists from Qt 6.12 (`FormDelegateCollapsible.qml` checks `"expanded" in control.Accessible`; `shim_probe.cpp` falls back to "checked"). A feature that needs a newer Qt gets a `shortcut:` note for the day the floor rises (`IdentityCard.qml`: the heading level needs Qt 6.13).

## Where new code goes

- QML views, Kirigami delegates, `cxx-qt` `QObject` bridge glue, and Qt C++ shim calls: here.
- Screen policy, rule-form state machines, layout gallery view models, area destination rules, tokens, and localized message IDs: `tessera-ui` and `tessera-i18n`.
- `examples/`: This is a test/preview harness: it may read the process environment. It must use the real window and provider, not a mock of them. Build it with the `probe` feature, as the harness does. Tests: `cargo build -p tessera-ui-qt --features probe --example preferences_preview` (needs Qt 6). Its unit test (every page the capture scripts name is listed): `cargo nextest run --locked -p tessera-ui-qt --features probe --example preferences_preview`.

## Allowed dependencies

- Target Linux (`cfg(target_os = "linux")`): `cxx`, `cxx-qt`, `cxx-qt-lib`, `percent-encoding`, `serde`, `serde_json`, `tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui`, `tessera-ui-tables`, `tessera-ui-platform-freedesktop` (tray and notifications through the UI runtime adapter), `thiserror`, `zbus`.
- Target Linux build-dependencies: `cxx-qt-build`.
- Target Linux dev-dependencies: `tempfile`, `x11rb`, `tessera-app-test-support` (the live Undo scenario), `tessera-ui-test-support`, and this crate itself with its `probe` feature.

## Testing & Focal Command

- Focal command (X11 harness): the `x11` live session runs `env QT_QPA_PLATFORM=xcb cargo test -p tessera-ui-qt --test x11` (the `x11` target has `test = false`, so a plain `cargo nextest run --locked -p tessera-ui-qt` skips it; it runs in the `qt-x11` gate stage)
- Focal command (Qt offscreen native gate): the private `x11-bare` session runs `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui --test runtime --test provider_core_values`. These targets are opt-in. The default test command runs only the libtest suites that do not start a Qt application.
- Conformance and component command: the `x11-bare` live session runs `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui -- qt_ui::components::rows_conform qt_ui::components::rules_editor` (the filters match by substring on the module path)
- Note: tests that start Qt set `harness = false` in `Cargo.toml` because Qt must own the main thread and runs once per process, so there is one binary per kind of environment: `qt_ui` (offscreen; components, window, pages, provider, HUD, save_toast), `x11` (xcb on the `x11` live session) and `runtime` (through `QtRuntime`; in the `kwin-wayland` live session it runs only `undo`, over the real session of KDE Plasma). `session_shortcut` and `provider_core_values` are two more such targets. New tests go in a module of one of them, never in a new file at `tests/`.
- Never write tests that scan `.qml` or `.rs` files as text (`RowDiagram.qml` line checks), test the test harness (`unrun.rs`), or inspect host KDE packages.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|Crate gate, module list, QML module initialization.|
|`build.rs`|Builds the QML module and the cxx-qt bridge on Linux; does nothing on other targets.|
|`icons.qrc`|Qt resource list of the icons taken from `tessera-ui/assets/icons/`, and of the icons of messages in `assets/icons/` for a host whose icon theme has none.|
|`src/provider.rs`|`QtProvider`: registry entry and the `TESSERA_UI=qt` or `ui-style: qt` choice.|
|`src/platform.rs`|`QtEnvironmentAppearance`; module list of `src/platform/`; `platform/appearance.rs` is `QtSystemAppearance`, the platform accent the runtime follows through `tessera_ui::system_appearance`.|
|`src/profile.rs`|`QtRole`, `QtProfile`: the QML component and accessible role of each node kind.|
|`src/peers.rs`|`QtPeer`, `QtPeerRecord`, `QtTray`, `QtNotifier`; `peers/json.rs` is the JSON QML reads for a node.|
|`src/preferences.rs`|`QtHost`: the Qt side of the window contract; module list of `src/preferences/` (`pages/` holds one module per page, `widgets.rs` the row model, `toast.rs` the toast).|
|`src/palette.rs`|Breeze colour roles as text (Qt-specific role, see `CONVENTIONS.md`).|
|`src/runtime.rs`|`QtRuntime`: the runtime duty traits (application, actions); `runtime/preferences.rs` (the Preferences window it loads, scheme and accent), `runtime/services.rs` (timers, HUD, tray, notifications, clipboard).|
|`src/platform/instance.rs`|Single instance claim and `org.freedesktop.Application` on the session bus.|
|`src/platform/shim.rs`|Safe Rust over `cpp/shim.cpp`.|
|`cpp/shim.cpp`, `cpp/shim.h`|C++ side: application object, QML engine, timers, clipboard.|
|`src/platform/wake.rs`|Self-pipe that wakes the Qt loop from another thread.|
|`src/platform/bridge.rs`, `src/platform/bridge/`|`cxx-qt` list models and `Bus`, the object QML talks to.|
|`src/platform/about.rs`, `src/platform/areas.rs`, `src/platform/layouts.rs`, `src/platform/rules.rs`, `src/platform/settings.rs`, `src/platform/shortcuts.rs`|Bridge of each page: the `tessera-ui` tree, realized by the Qt peer factory.| They sit beside `bridge.rs`, not under `bridge/`: cxx-qt-build accepts one directory of bridge files.
|`src/peers/factory.rs`|The Qt/Kirigami realizer of the node model; `PageRowsError`.|
|`src/preferences/window.rs`|Window state with no Qt type: sections, page trees, search.|
|`src/preferences/navigation.rs`|The rich panels and the section of each.|
|`src/hud.rs`|`QtHud`: the frameless HUD card; `hud/card.rs` (frames, style and card content), `hud/layer.rs` (X11 window or layer-shell overlay).|
|`src/peers/recorder.rs`|Qt key events to the neutral chord grammar.|
|`qml/PreferencesWindow.qml`|The Preferences window view.|
|`qml/Translation.qml`|Native values for the names of `tessera-ui`. Known deviation: some values are its own.|
|`tests/qt_ui/`|Offscreen tests: components, window, pages, provider, HUD.|
|`tests/runtime/`, `tests/x11/`|Tests through `QtRuntime` (`undo.rs` over the session of KDE Plasma) and on the xcb platform.|
| `examples/preferences_preview.rs` | Qt/KDE preferences preview; build with `--features probe` so the event loop settles |

## Subdirectories
| Directory | Purpose |
|---|---|
| `cpp/` | C++ shim and test probe behind the C ABI (see `cpp/AGENTS.md`) |
| `examples/` | A single example that opens the real Preferences window on one page and hands its window id to a capture script, for screenshot evidence |
| `qml/` | Qt Quick Controls, Kirigami and Kirigami Addons views (see `qml/AGENTS.md`) |
| `src/` | Rust sources: provider, runtime, bridges, peers, window state, HUD (see `src/AGENTS.md`) |
| `tests/` | Qt test binaries, support and QML test fixtures (see `tests/AGENTS.md`) |

## Known deviations

- QML views (`RowDelegate.qml`, `Sidebar.qml`, `RulesPagePanel.qml`, `LayoutGalleryPanel.qml`, `AboutPanel.qml`) and Rust bridge modules (`src/platform/bridge.rs`, `src/platform/areas.rs`, `src/platform/bridge/rows.rs`) still hold rule-editing policy, layout cycle-order splitting, area destination logic, and hardcoded control anchor strings, and `Translation.qml`, `Toast.qml`, `GuideWindow.qml` and `WelcomeWindow.qml` hold design values. All of them belong in `tessera-ui`.
- `src/platform/bridge.rs` (six `QObject` types in one bridge) and large QML files (`RulesPagePanel.qml`, `LayoutGalleryPanel.qml`, `PreferencesWindow.qml`) mix several responsibilities. Split them into focused controllers and subviews.
- Qt test binaries still duplicate process-startup scaffolding. Some include source-text or harness tests that should be removed or merged.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
