# tessera-ui-plugin-gtk

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-ui-plugin-gtk` is the packaging crate for the GTK family of UI providers. It builds `tessera-ui-gtk` (`GtkProvider`) and `tessera-ui-adwaita` (`AdwProvider::SYSTEM`) into the Linux runtime shared library `libtessera_ui_plugin_gtk.so` (crate type `cdylib` only). It exports the versioned C-ABI entry `tessera_ui_plugin` and the optional `tessera_ui_plugin_set_language`, `tessera_ui_plugin_set_scheme` and `tessera_ui_plugin_set_accent`. The loader calls `tessera_ui_plugin_set_language(ptr, len)` on every loaded plugin after a language switch. A plugin without it still loads. The `tessera` binary links neither GTK 4 nor libadwaita and compiles no GTK provider in: this library is its only source of GTK. It holds no widgets, rules or strings.

Why a crate of its own: the two providers do not depend on each other, so neither can carry the other's factory. Cargo also builds every crate type of a dependency (rust-lang/cargo#11232). A `cdylib` in `tessera-ui-gtk` would link a GTK shared object in every build of the `tessera-app` tests. No crate depends on this one, so it needs no `rlib`.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|The whole crate: invokes `tessera_ui::export_ui_plugin!` with the two factories, and the test that the header validates and lists `UiProviderId::GTK` then `UiProviderId::ADWAITA`.|
|`Cargo.toml`|Crate type `cdylib` and the Linux-only dependencies.|

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | The whole crate: `lib.rs` invokes `tessera_ui::export_ui_plugin!` for the GTK and Libadwaita provider factory and carries one in-process test that the exported header validates |

## Owns

- `src/lib.rs`: invokes `tessera_ui::export_ui_plugin!(tessera_ui_gtk::GtkProvider, tessera_ui_adwaita::AdwProvider::SYSTEM)` and validates the in-process `PluginHeader` and factory IDs (`UiProviderId::GTK`, `UiProviderId::ADWAITA`).
- Shared-library packaging boundary between the toolkit-free `tessera` composition root and the GTK and Libadwaita provider crates.
- Native control rule (`AGENTS.md`, *Before you write your own*): defines zero widgets or controls. All controls live in `tessera-ui-gtk` and `tessera-ui-adwaita`.

## `tessera-ui` commands, this crate obeys
Obeys `tessera-ui` (`AGENTS.md`, *UI rules for `tessera-ui` and `tessera-ui-*`*): this crate only picks the native widget that obeys.

- No new literal for a size, colour, font or icon, and no branch for one page or one control id. Check the diff for both before you commit.

## Must not

- Compile off Linux (`#![cfg(target_os = "linux")]`) or allow `unsafe` outside the macro expansion and the isolated in-process ABI test (`#![deny(unsafe_code)]`).
- Hold UI rules, section tables, localized strings, or widget implementations.
- Export custom C symbols outside `tessera_ui::export_ui_plugin!` or declare a `#[global_allocator]`.
- Depend on `tessera-core`, `tessera-settings`, `tessera-config`, `tessera-i18n`, or any backend crate (`tessera-backend*`).

## Error Model

- Defines zero local error types.
- The exported C-ABI entrypoint `tessera_ui::plugin::entry` catches panics with `std::panic::catch_unwind` and returns a null pointer on failure.
- The host plugin loader in `tessera-app` validates the returned `PluginHeader` through `tessera_ui::plugin::ValidatedPlugin::validate` and maps any mismatch or load failure to `tessera_ui::UiUnavailableReason` (`PluginCannotLoad`, `PluginMismatch`, `PluginUnsafeLocation`).
- Never names `AppError` and never returns `Result<_, String>`.

## Where new code goes

- Only `export_ui_plugin!` registration for GTK-family providers belongs here.
- GTK 4 widgets and runtime adapter logic go to `tessera-ui-gtk`.
- Libadwaita dynamic loading and widgets go to `tessera-ui-adwaita`.
- Plugin ABI contract changes go to `crates/tessera-ui/src/plugin/`.
- `src/`: Only the macro registration belongs here; widgets, rules and strings stay in the provider crates. Do not export other C symbols or declare a `#[global_allocator]`. The test uses `#[allow(unsafe_code)]` for the one in-process `ValidatedPlugin::validate` call.

## Allowed dependencies

- Target Linux (`cfg(target_os = "linux")`): `tessera-ui`, `tessera-ui-adwaita`, `tessera-ui-gtk`.
- External: none.

## Testing & Focal Command

- Focal command: `cargo nextest run --locked -p tessera-ui-plugin-gtk`
- Build verification command: `cargo build -p tessera-ui-plugin-gtk`
- test only the exported plugin contract and factory list, never host dynamic linker configs or packaging scripts.

## Known deviations

- None.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
