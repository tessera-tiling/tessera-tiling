# crates/tessera-ui-plugin-gtk/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The whole crate: `lib.rs` invokes `tessera_ui::export_ui_plugin!` for the GTK and Libadwaita provider factory and carries one in-process test that the exported header validates.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `#![cfg(target_os = "linux")]`, `#![deny(unsafe_code)]`, the `export_ui_plugin!` call with `tessera_ui_gtk::GtkProvider` and `tessera_ui_adwaita::AdwProvider::SYSTEM` (`UiProviderId::GTK`, then `UiProviderId::ADWAITA`), and the `#[cfg(test)]` header test. |

## For AI Agents

### Working In This Directory
Only the macro registration belongs here; widgets, rules and strings stay in the provider crates. Do not export other C symbols or declare a `#[global_allocator]`. The test uses `#[allow(unsafe_code)]` for the one in-process `ValidatedPlugin::validate` call.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-plugin-gtk`; build: `cargo build -p tessera-ui-plugin-gtk`.

## Dependencies

### Internal
`tessera-ui` (`plugin`, `export_ui_plugin!`), `tessera-ui-gtk`, `tessera-ui-adwaita`.


## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
