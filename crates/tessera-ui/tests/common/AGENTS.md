# crates/tessera-ui/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test modules shared by several targets via `#[path = "../common/mod.rs"] mod common;`. Not a test target itself.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | `variables_by_id` and helpers that read Fluent variables per message id (`fluent-syntax`); declares the submodules |
| `fake_provider.rs` | `UiProviderFactory` fakes: one configurable fake and the desktop rule of the libadwaita stand-in |
| `rules.rs` | Fixtures of the rules tests: a floating rule, a workspace assignment, an open window, the rules state over them |
| `translation.rs` | Translation helpers |
| `tray_tree.rs` | Reads the menu entries of a tray model from the tray `Tree` |

## For AI Agents

### Working In This Directory
Helpers only, `#![allow(dead_code)]` because each target uses a subset. A change here affects every target that includes it: `action_catalog`, `pages_rows`, `pages_settings`, `pages_shell`, `pages_shortcuts`, `rich_page_state`, `rules_state`, `tray_menu`, `ui_provider_registry`, and the top-level `plugin_abi`, `provider_selection`, `rules_edit`, `rules_undo`, `tray_menu_localization` and `neutral_ui_model_and_provider_registry_parity`.

### Testing Requirements
Run the including targets, for example `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^rules_state::/)) or (binary(=ui_c) and test(/^tray_menu::/)) or (binary(=ui_d) and test(/^ui_provider_registry::/))'`.

## Dependencies

### Internal
`tessera-ui` public API.

### External
`fluent-syntax`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
