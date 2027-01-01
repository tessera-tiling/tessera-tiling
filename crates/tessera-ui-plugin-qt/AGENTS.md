# tessera-ui-plugin-qt

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-12 · **Updated:** 2026-12-24

## Responsibility

`tessera-ui-plugin-qt` is the packaging crate of the Qt UI provider. It builds `tessera-ui-qt` (`QtProvider`) into the Linux runtime shared library `libtessera_ui_plugin_qt.so` (crate type `cdylib` only). It exports the versioned C-ABI entry `tessera_ui_plugin` and the optional `tessera_ui_plugin_set_language`, `tessera_ui_plugin_set_scheme` and `tessera_ui_plugin_set_accent` through `tessera_ui::export_ui_plugin!`. The loader calls `tessera_ui_plugin_set_language(ptr, len)` on every loaded plugin after a language switch; a plugin without it still loads. The `tessera` binary links no Qt and compiles no Qt provider in: this library is its only source of Qt. It holds no widgets, rules or strings.

Why a crate of its own: only plugin libraries are `cdylib` (`cargo nextest run --locked -p tessera-backend --test dependency_rules`, R4), and Cargo builds every crate type of a dependency (rust-lang/cargo#11232), so a `cdylib` in `tessera-ui-qt` would link a Qt shared object in every build that depends on the provider, its own tests included. No crate depends on this one, so it needs no `rlib`.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|The whole crate: invokes `tessera_ui::export_ui_plugin!(tessera_ui_qt::QtProvider)`, and the tests that the header validates and lists `UiProviderId::QT` and that the language function is exported.|
|`tests/exports.rs`|The shipped library, built without `tessera-ui-qt`'s `probe` feature, exports none of the QML probe symbols (`nm -D`). The test takes the library in `TESSERA_UI_PLUGIN_PREBUILT` only when its build id is the hash of the sources of the test; otherwise it builds its own.|
|`build.rs`|Sets `cfg(tessera_qt_available)` when `tessera-ui-qt` built the provider (`DEP_TESSERA_UI_QT_QT_AVAILABLE`, from its `links` key); without Qt 6 both crates build empty. Hashes the workspace sources for `tests/exports.rs` and sets that hash as the build id of a debug library.|
|`Cargo.toml`|Library name `tessera_ui_plugin_qt`, crate type `cdylib`, and the Linux-only dependencies.|

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | The whole crate: `lib.rs` invokes `tessera_ui::export_ui_plugin!` for the Qt provider factory and carries the in-process tests that the exported header validates and the language function is exported |

## Must not

- Compile off Linux or without Qt (`#![cfg(all(target_os = "linux", tessera_qt_available))]`), or allow `unsafe` outside the macro expansion and the in-process ABI test (`#![deny(unsafe_code)]`).
- Hold UI rules, section tables, localized strings, QML or widget implementations: they live in `tessera-ui` and `tessera-ui-qt`.
- Export C symbols outside `tessera_ui::export_ui_plugin!` or declare a `#[global_allocator]`.
- Depend on anything but `tessera-ui` and `tessera-ui-qt`.

## Error Model

- Defines zero local error types.
- The exported entry runs `tessera_ui::plugin::entry`, which catches panics and returns a null pointer on failure; the loader in `tessera-app` validates the header (`ValidatedPlugin::validate`) and maps a mismatch or load failure to `tessera_ui::UiUnavailableReason`.

## Where new code goes

- Only the `export_ui_plugin!` registration of the Qt provider belongs here.
- QML, `cxx-qt` bridges, the Qt runtime and the provider: `tessera-ui-qt`.
- Plugin ABI contract changes: `crates/tessera-ui/src/plugin/`.
- `src/`: Only the macro registration belongs here; QML, widgets, rules and strings stay in `tessera-ui-qt` and `tessera-ui`. Do not export other C symbols or declare a `#[global_allocator]`. The test uses `#[allow(unsafe_code)]` for the one in-process `ValidatedPlugin::validate` call.

## Allowed dependencies

- Target Linux (`cfg(target_os = "linux")`): `tessera-ui`, `tessera-ui-qt`.
- External: none. Dev (Linux): `serde_json` (`tests/exports.rs` reads cargo's JSON messages).

## Testing & Focal Command

- Focal command (Linux with Qt 6): `cargo nextest run --locked -p tessera-ui-plugin-qt`
- Build verification command: `cargo build -p tessera-ui-plugin-qt` (packaging recipes build it by this package name)
- Test only the exported plugin contract and factory list, never host dynamic linker configs or packaging scripts.

## Known deviations

- None.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
