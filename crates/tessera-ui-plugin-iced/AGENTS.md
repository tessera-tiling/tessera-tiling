# tessera-ui-plugin-iced

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Responsibility

`tessera-ui-plugin-iced` is the packaging crate for the iced UI provider. It builds `tessera-ui-iced` (`IcedProvider::SYSTEM`) into the Linux runtime shared library `libtessera_ui_plugin_iced.so` (crate type `cdylib` only). It exports the versioned C-ABI entry `tessera_ui_plugin` and the optional `tessera_ui_plugin_set_language`, `tessera_ui_plugin_set_scheme` and `tessera_ui_plugin_set_accent`. The loader calls `tessera_ui_plugin_set_language(ptr, len)` on every loaded plugin after a language switch. A plugin without it still loads. The `tessera` binary links no iced provider and compiles none in on Linux: this library is its only source of iced. It holds no widgets, rules or strings.

Why a crate of its own: Cargo builds every crate type of a dependency (rust-lang/cargo#11232). A `cdylib` in `tessera-ui-iced` would link an iced shared object in every build of the `tessera-app` tests. No crate depends on this one, so it needs no `rlib`.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|The whole crate: invokes `tessera_ui::export_ui_plugin!` with the factory, and the test that the header validates and lists `UiProviderId::ICED`.|
|`Cargo.toml`|Crate type `cdylib` and the Linux-only dependencies.|

## Owns

- `src/lib.rs`: invokes `tessera_ui::export_ui_plugin!(tessera_ui_iced::IcedProvider::SYSTEM)` and validates the in-process `PluginHeader` and factory IDs (`UiProviderId::ICED`).
- Shared-library packaging boundary between the toolkit-free `tessera` composition root and the iced provider crate.
- Native control rule (`AGENTS.md`, *Before you write your own*): defines zero widgets or controls. All controls live in `tessera-ui-iced`.

## `tessera-ui` commands, this crate obeys

The core decides, this crate obeys:

- `tessera-ui` decides how each surface looks and acts. It declares the layout, sizes, spaces, texts, defaults, dialog behaviour and state.
- This crate only implements what `tessera-ui` declares. It picks the native widget that obeys each node and frame.
- This crate never decides, recomputes or reads back a declared value.
- This crate keeps no state of its own. Only the caret, the text selection, the scroll position, the focus and a drag in progress stay in the native widget.
- When the user acts, this crate sends a neutral event. `tessera-ui` changes the state and the tree.
- A value or rule is missing in `tessera-ui`: stop and report it. Add it to `tessera-ui` first, never here.
- A decision is any of these: a size, a space, padding, a margin, an alignment, a text style or weight, a colour name, an icon, an anchor, a wrap or stack rule, a minimum or maximum height, or an order. A visual fix that needs one of them goes into `tessera-ui` first; this crate only maps the new name or obeys the new node. Then the other libraries reproduce the same result.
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

- Only `export_ui_plugin!` registration for the iced provider belongs here.
- iced widgets and runtime adapter logic go to `tessera-ui-iced`.
- Plugin ABI contract changes go to `crates/tessera-ui/src/plugin/`.

## Allowed dependencies

- Target Linux (`cfg(target_os = "linux")`): `tessera-ui`, `tessera-ui-iced`.
- External: none.

## Testing & Focal Command

- Focal command: `cargo nextest run --locked -p tessera-ui-plugin-iced`
- Build verification command: `cargo build -p tessera-ui-plugin-iced`
- test only the exported plugin contract and factory list, never host dynamic linker configs or packaging scripts.

## Known deviations

- None.
