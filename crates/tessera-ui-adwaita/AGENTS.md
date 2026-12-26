# tessera-ui-adwaita

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

This crate is the libadwaita provider on Linux, built on the shared `tessera-ui-gtk-toolkit` (it never depends on `tessera-ui-gtk`). It is responsible for loading `libadwaita-1.so.0` at run time through `libloading` (never at link time), checking the ABI symbol contract (`ADW_CONTRACT`) and the minimum version (`1.5`), and realizing the `GtkLook` seam of `tessera-ui-gtk-toolkit` with libadwaita widgets: the window chrome, rows, dialogs and toasts. It does not decide what a screen shows or how it looks, and it falls back to the plain GTK look when libadwaita is not usable.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Owns

- `src/platform/loader/`: dynamic library loading (`LibraryLoader`, `Adw`), symbol resolution, and the file-trust check of the library path. The process privilege (`ProcessTrust`) is read once by the `tessera-app` composition root and arrives in `UiSessionFacts::trust`; this crate never probes it. This is the only module in the crate allowed to use `unsafe` (`#![deny(unsafe_code)]` at crate root).
- `src/platform/requirements.rs`: `ADW_CONTRACT` required GTypes, properties, signals, and C symbols, plus version verification (`MINIMUM_VERSION = (1, 5)`).
- `src/provider.rs`: `AdwProvider`, `AdwLook`; `src/runtime.rs`: `start` (libadwaita init and the colour scheme it follows); `src/platform.rs`: the library probe (`probe_with`, `toolkit_with`, `library_path`, `DEFAULT_LIBRARY`).
- `src/preferences/chrome.rs` (frame in `src/preferences/chrome.ui`) and `src/platform/color_scheme.rs`: Libadwaita window chrome (`AdwOverlaySplitView`, `AdwHeaderBar`) and `AdwStyleManager` or portal color scheme synchronization.
- `src/preferences/widgets/`: the dialogs of the look and helpers that walk the widget tree. `src/peers.rs`, `src/peers/` and `src/profile.rs` realize the node tree with libadwaita rows and toasts.
- `src/error.rs` and `src/error/reason.rs`: typed Libadwaita FFI failure mapping to localized `UiUnavailableReason` values.
- Native control rule (`AGENTS.md`, *Before you write your own*): uses native Libadwaita 1.5+ and GTK 4.18 controls first. Any custom widget requires a `Native-Check` and `Repo-Check` record with an accepted reason.

## `tessera-ui` commands, this crate obeys

Obeys `tessera-ui` (`AGENTS.md`, *UI rules for `tessera-ui` and `tessera-ui-*`*): this crate only picks the native widget that obeys.

- No new literal for a size, colour, font or icon, and no branch for one page or one control id. Check the diff for both before you commit.

## Must not

- Link `libadwaita` at compile time in `Cargo.toml` or `build.rs`, or panic when `libadwaita-1.so.0` is absent or older than `1.5`.
- Allow `unsafe` outside `src/platform/loader/`.
- Duplicate section tables, preference keys, localized text tables, offer rules, or WCAG luminance constants from `tessera-ui`.
- Put business or configuration policy inside GTK or Libadwaita callbacks.
- Read process environment variables (`TESSERA_UI`, `TESSERA_EXPECT_LIBADWAITA`, `TESSERA_LIBADWAITA_PATH`) directly instead of receiving values from `tessera-app`.
- Depend on `tessera-config` or any backend crate in production dependencies.

## Error Model

- Exports typed `thiserror::Error` enums and structs: `LoadError` and `VersionError` (`src/platform/loader.rs`), `MissingName` (`src/platform/requirements.rs`), `NativeError` (`src/error.rs`), `DialogError` (`src/preferences/widgets/dialogs.rs`), and private `InitFailed` (`src/provider.rs`).
- Converts load and symbol verification failures into `tessera_ui::UiUnavailableReason` and `tessera_ui::UiError`.
- Never names `AppError`, never implements `Display` or `std::error::Error` by hand, and never returns `Result<_, String>`.

## Where new code goes

- Runtime `libadwaita-1.so.0` symbol bindings, `ADW_CONTRACT` entries, `AdwLook` widget wrappers, and `AdwStyleManager` synchronization: here.
- Generic GTK 4 widgets and layout shared by both looks: `tessera-ui-gtk-toolkit`.
- Neutral appearance policy, file-trust rules, design tokens, and section models: `tessera-ui`.
- `examples/`: This is a preview harness, so it may read its own `TESSERA_PREVIEW_*` variables (the root rules exempt test and preview harnesses from the environment ban). Keep it on the same snapshot path the parity tests use; do not add rendering logic that the provider does not have. Run it only under a private X server and session bus, with `TESSERA_PREVIEW_OUT` set: `xvfb-run -a dbus-run-session -- cargo run -p tessera-ui-adwaita --example preferences_preview`. It is not a `cargo test` target.

## Allowed dependencies

- Workspace: `tessera-i18n`, `tessera-ui`, `tessera-ui-tables`, and (on Linux) `tessera-ui-gtk-toolkit`.
- External: `libloading`, `thiserror`, and (on Linux) `glib`, `gtk4`, `libc`.
- Dev-dependencies: `tempfile`, `tessera-core` (core geometry/layout/identity types in tests), `tessera-settings`, `tessera-app-test-support`, `tessera-ui-test-support`, `tessera-ui-linux-test-support` (`adwaita` feature: the widget-suite look, `TESSERA_EXPECT_LIBADWAITA`, theme colours), and (on Linux) `gdk4-x11` (the `X11Display` check of `support::input::press_keys`), `x11rb` (`xtest` feature for `preferences::chrome::tests` and `preferences_shortcut_capture`), `zbus`.

## Testing & Focal Command

- Focal command: the `x11` live session runs `cargo nextest run --locked -p tessera-ui-adwaita`
- Portal color-scheme command: the `x11-portal` live session runs `cargo nextest run --locked -p tessera-ui-adwaita --test theme --run-ignored only portal_color_scheme::`
- Conformance and layout command: the `x11` live session runs `cargo nextest run --locked -p tessera-ui-adwaita --test parity probe::every_swept_page_keeps_the_layout_invariants --run-ignored only` and `cargo nextest run --locked -p tessera-ui-adwaita --test parity search_and_shortcuts::`
- never write tests that inspect source files, duplicate `tessera-i18n` catalog parity checks, or query host package managers.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|Public modules and the `AdwProfile`, `AdwProvider`, `AdwLook`, `look` re-exports.|
|`src/provider.rs`|`AdwProvider`, `AdwLook`: provider entry and fallback reporting.|
|`src/runtime.rs`|`start`: libadwaita initialized for the display, its colour scheme kept in step with the saved choice.|
|`src/platform.rs`|`probe_with`, `toolkit_with`, `library_path`, `DEFAULT_LIBRARY`, `LIBRARY_PATH_VARIABLE`: the library probe; declares the mechanisms in `src/platform/`.|
|`src/preferences.rs`|`page`, `group_frame`, `AdwDialogs`, `AdwPage`: the page frame, group frame and modal dialogs the GTK window asks of its look.|
|`src/hud.rs`|GTK HUD look check; tests live in `src/hud/`.|
|`src/test_support.rs`|`#[cfg(test)]` shim over `tessera-ui-linux-test-support::adwaita` for the unit tests.|
|`src/platform/requirements.rs`|`ADW_CONTRACT` and version check, run before `adw_init`.|
|`src/platform/loader.rs`|`LibraryLoader`, `LoadError`, `VersionError`: the only module with `unsafe`.|
|`src/platform/loader/plan.rs`|Where libadwaita is searched and how a path is loaded.|
|`src/platform/loader/privilege.rs`|File-trust check of the library path.|
|`src/platform/loader/adw/`|Resolved libadwaita C calls (`dialogs.rs`, `style.rs`, `toasts.rs`).|
|`src/platform/loader/adw.rs`|`Adw`: the wrapper and typed calls through the loaded library; declares the modules in `src/platform/loader/adw/`.|
|`src/preferences/chrome.rs`|`AdwChrome`: the preferences window frame (`AdwOverlaySplitView`, two header bars).|
|`src/platform/color_scheme.rs`|Light or dark scheme under XFCE: style manager or portal.|
|`src/peers.rs`, `src/peers/`|`AdwFactory`: one libadwaita peer per node; `peers/{window,row,content}.rs` realize each kind, `control.rs`, `toast.rs`, `layout.rs`, `style.rs` hold the peers, row layout and CSS overrides.|
|`src/profile.rs`|`AdwProfile`: the GObject type that realizes each kind of node.|
|`src/preferences/widgets/dialogs.rs`|`AdwDialog` rule editor and `AdwAlertDialog` questions.|
|`tessera-ui-tables::adwaita`|The libadwaita translations of the semantic design values declared by `tessera-ui` live in the `tessera-ui-tables` crate.
|`src/error.rs`, `src/error/reason.rs`|Bridge failures and the `UiUnavailableReason` causes.|
|`tests/window_contract.rs`|The window contract: the libadwaita window obeys the core controller as the reference host does.|
|`tests/preferences/`|Page behaviour tests.|
|`tests/parity/`|Parity with the plain GTK look.|
|`tests/theme/`|Light, dark and portal color scheme tests.|
|`tests/loader/`|Loader and library trust tests.|
| `examples/preferences_preview.rs` | Capture driver configured by `TESSERA_PREVIEW_OUT`, `TESSERA_PREVIEW_PAGE`, `TESSERA_PREVIEW_APPEARANCE`, `TESSERA_PREVIEW_SIZE`, `TESSERA_LANG` and `TESSERA_PREVIEW_STATE`. |
## Subdirectories

| Directory | Purpose |
|---|---|
| `examples/` | Holds the `preferences_preview` example, a coarse capture driver that opens the libadwaita Preferences window on one section and writes the rendered widget snapshot to a PNG. It uses the same rendering path as the parity tests (`tests/parity/paintable_snapshots.rs`) |
| `src/` | Crate sources: provider, loader, contract, peers, preferences chrome and widgets (see `src/AGENTS.md`) |
| `tests/` | Live-session test targets and shared support (see `tests/AGENTS.md`) |

## Known deviations

- `Cargo.toml` has a Linux dev-dependency on `tessera-core` for core geometry/layout/identity types in tests.
- Test suite files still include duplicated window-opening scaffolding across test binaries, and process-global `switch_language` calls.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
