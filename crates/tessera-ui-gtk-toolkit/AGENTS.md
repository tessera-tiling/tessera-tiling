# tessera-ui-gtk-toolkit

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Responsibility

This crate turns the neutral trees of `tessera-ui` into plain GTK 4.18 widgets on Linux. It is the non-provider GTK realization both GTK providers share: `tessera-ui-gtk` (plain GTK) and `tessera-ui-adwaita` (libadwaita) depend on it and never on each other. It is responsible for the Preferences window, the HUD window, the tray and clipboard glue, AT-SPI announcements, and the `GtkLook` seam that `tessera-ui-adwaita` implements. It implements no `UiProvider`, does not decide what a screen shows or how it looks, does not link libadwaita, and does not hold application state.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Owns

- `src/runtime.rs`: `GtkRuntimeAdapter` and `gtk4::Application` lifecycle and action wiring.
- `src/preferences/`: `GtkLook` and `PlainLook` (`chrome.rs`), the window lifecycle (`launcher.rs`, `window.rs`, `window/`: `page.rs`, `question.rs`, `focus.rs`, `header.rs`), section navigation (`navigation.rs`), modal sheets (`sheet.rs`), toasts (`toast.rs`), layout previews (`pictures/`), row widgets (`widgets/`), and style (`style/`). The window is the host of the core `WindowController`; the sections are the pages the core declares.
- `src/hud.rs`: `GtkHud` window surface and presentation timers.
- X11 focus-avoidance hints (`_NET_WM_USER_TIME`) live in `src/preferences/chrome/seams.rs` and `src/hud/window.rs`. Window stacking goes through `tessera_ui::stacking::WindowStacking` (`StackingSlot` in `src/hud.rs`).
- `src/platform.rs`: the GTK mechanism: the application builder, icon resources, display probes, the X11 work area and AT-SPI screen reader announcements.
- Native control rule (`AGENTS.md`, *Before you write your own*): binds `tessera-ui` view models to standard GTK 4.18 controls (`gtk4::Switch`, `gtk4::DropDown`, `gtk4::SpinButton`, `gtk4::Entry`, `gtk4::ListBox`). Any custom-drawn widget requires a `Native-Check` and `Repo-Check` record with an accepted reason.

## `tessera-ui` commands, this crate obeys
Obeys `tessera-ui` (`AGENTS.md`, *UI rules for `tessera-ui` and `tessera-ui-*`*): this crate only picks the native widget that obeys.

- No new literal for a size, colour, font or icon, and no branch for one page or one control id. Check the diff for both before you commit.

## Must not

- Compile off Linux (`#![cfg(target_os = "linux")]`) or use `unsafe` (`#![forbid(unsafe_code)]`).
- Duplicate section tables, preference keys, localized text tables, offer rules, palettes, or layout cycle-order logic from `tessera-ui`.
- Link `libadwaita` at compile time or depend on any provider crate (`tessera-ui-gtk`, `tessera-ui-adwaita`, even in `dev-dependencies`), and never implement `UiProviderFactory`.
- Put business or configuration policy inside GTK signal callbacks. Callbacks convert widget events into `PreferencesChange` values and report them through `on_change`.
- Sniff `Adw*` GType or property names at run time to branch behavior in plain GTK code.
- Read process environment variables (`std::env::var`) or depend on `tessera-config` or any backend crate (`tessera-backend*`).

## Error Model

- Defines zero local error enums.
- Reports preference edit rejections through `tessera_ui::ChangeFailure`, runtime lifecycle errors through `tessera_ui::UiRuntimeError`, and asynchronous shell or clipboard failures through `tessera_ui::UiRuntimeFailure`.
- Logs non-fatal toolkit diagnostics through `tracing`.
- Never names `AppError`, never implements `Display` or `std::error::Error` by hand, and never returns `Result<_, String>`.

## Where new code goes

- Standard GTK 4 widgets, CSS styling, layout containers, and `GtkLook` seam hooks: here.
- Libadwaita-specific widgets, header bars, and runtime `dlopen` bindings: `tessera-ui-adwaita`.
- Shared UI rules, section order, validation, tokens, and localized message keys: `tessera-ui` and `tessera-i18n`.

## Allowed dependencies

- Workspace: `tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui`, `tessera-ui-tables`.
- Target Linux (`cfg(target_os = "linux")`): `gdk4-wayland`, `gdk4-x11`, `gtk4`, `tracing`, `tessera-ui-platform-freedesktop`, and `x11rb` for the X Shape bounding region that GTK 4 cannot set.
- Target Linux dev-dependencies: `tempfile`, `tessera-ui-test-support`, `tessera-ui-linux-test-support`, and `thiserror` (the preview example's step error).

## Testing & Focal Command

- Focal command: the `x11` live session runs `cargo nextest run --locked -p tessera-ui-gtk-toolkit`
- Layout and parity command: the `x11` live session runs `cargo nextest run --locked -p tessera-ui-gtk-toolkit --test probe --test preferences_search`; `probe` `every_swept_page_keeps_the_layout_invariants` checks every swept page
- never write tests that scan Rust source files, check CSS class names as their only oracle, or inspect host OS packages.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|Public modules, re-exports, `configure_application_with_look`.|
|`src/runtime.rs`|`GtkRuntimeAdapter`: the GTK runtime both providers share.|
|`src/hud.rs`|`GtkHud`: the HUD and its hide timer; the window is `src/hud/window.rs`.|
|`src/platform.rs`|Application builder, icon resources, `on_display`, `runtime_initialized`, X11 work area, screen-reader announcements.|
|`src/platform/appearance.rs`|`GtkSystemAppearance`: the theme accent and the GTK settings that change it, behind the core's system appearance port.|
|`tessera-ui-tables::gtk`|The native design values (GNOME HIG, Greybird) live in the `tessera-ui-tables` crate; literal values left in `preferences/welcome.rs` and `preferences/style/rules.rs` are known deviations.
|`src/peers/factory.rs`|`GtkFactory`: one native peer per node; each kind is realized in a part under `src/peers/factory/`.|
|`src/profile.rs`|The GTK 4 widget that realizes each kind of node.|
|`src/peers/recorder.rs`|Peer of the shortcut recorder.|
|`src/peers/hud.rs`|Realizes the HUD tree.|
|`src/preferences/chrome.rs`|`PlainChrome`, the window frame; `GtkLook` in `chrome/seams.rs`, `PlainLook` in `chrome/look.rs`.|
|`src/preferences/launcher.rs`|The one Preferences window: hands the application's actions to the controller as inputs.|
|`src/preferences/window.rs`|Preferences window: the `WindowHost` of the core controller, with its `ChangePort` adapter.|
|`src/preferences/navigation.rs`|Section list, search field and results.|
|`src/preferences/window/page.rs`|`PageView`: realizes the page the controller holds.|
|`tests/preferences_window/`|Window behaviour tests.|
|`tests/preferences_search/`|Search and shortcut parity tests.|
|`tests/a11y/`|AT-SPI roles, names and keyboard tests.|
|`tests/hud/`|HUD window tests.|
|`Cargo.toml`|Dependencies, all for Linux, and the `smoke_single_instance` test target.|
|`build.rs`|Compiles `icons.gresource.xml` with `glib-compile-resources` on Linux.|
|`icons.gresource.xml`|The icon resource list; the files come from `../tessera-ui/assets/icons/`.|

## Subdirectories

|Directory|Purpose|
|---|---|
|`src/`|The library (see `src/AGENTS.md`).|
|`tests/`|Integration tests (see `tests/AGENTS.md`).|
|`examples/`|The Preferences preview for captures (see `examples/AGENTS.md`).|
