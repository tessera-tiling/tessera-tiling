# crates/tessera-ui/src/plugin

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The UI plugin ABI: a UI provider that lives in a shared library loaded at run time. `../plugin.rs` holds the header, entry symbols and the `export_ui_plugin!` macro; `validate.rs` holds the header checks the binary applies before using the factories behind it. This is the only place in the crate that may use `unsafe`.

## Key Files
| File | Description |
|---|---|
| `../plugin.rs` | `ABI_VERSION`, `ENTRY_SYMBOL`, `LANGUAGE_SYMBOL`, `SCHEME_SYMBOL`, `ACCENT_SYMBOL`, `RUSTC_VERSION`, `PluginHeader`, `export_ui_plugin!` |
| `validate.rs` | `ValidatedPlugin` and the header validation |

## For AI Agents

### Working In This Directory
- `#![allow(unsafe_code)]` is scoped to this module; do not add `unsafe` anywhere else in the crate.
- `RUSTC_VERSION` and the source fingerprint come from `build.rs`; adding an optional symbol did not change `ABI_VERSION`.
- A plugin without the optional language, scheme or accent symbols must still load.
- A changed signature migrates every caller (`tessera-ui-plugin-gtk`, `tessera-ui-plugin-iced`, `tessera-ui-qt`, `tessera-app/src/platform/ui_plugin.rs`) in the same commit.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^plugin_abi::/))'`.

## Dependencies

### Internal
`crate::provider`, `crate::redact`, `crate::trust`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
