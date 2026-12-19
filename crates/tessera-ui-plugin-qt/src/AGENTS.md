# crates/tessera-ui-plugin-qt/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-12 · **Updated:** 2026-12-12

## Purpose
The whole crate: `lib.rs` invokes `tessera_ui::export_ui_plugin!` for the Qt provider factory and carries the in-process tests that the exported header validates and the language function is exported.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `#![cfg(all(target_os = "linux", tessera_qt_available))]`, `#![deny(unsafe_code)]`, the `export_ui_plugin!` call with `tessera_ui_qt::QtProvider` (`UiProviderId::QT`), and the `#[cfg(test)]` header tests. |

## For AI Agents

### Working In This Directory
Only the macro registration belongs here; QML, widgets, rules and strings stay in `tessera-ui-qt` and `tessera-ui`. Do not export other C symbols or declare a `#[global_allocator]`. The test uses `#[allow(unsafe_code)]` for the one in-process `ValidatedPlugin::validate` call.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-plugin-qt`; build: `cargo build -p tessera-ui-plugin-qt`.

## Dependencies

### Internal
`tessera-ui` (`plugin`, `export_ui_plugin!`), `tessera-ui-qt`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
