# crates/tessera-ui/tests/tray_menu

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The status tray menu: its order, the state line, the exclusive layout choice and the localized texts. The directory is one integration-test target named `tray_menu` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `menu_order.rs`, `accelerators_and_tooltip.rs`, `radio_and_spawn.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^tray_menu::/))'`.

## Dependencies

### Internal
`tessera-core::layout`, `tessera-ui::{tray, toolkit::tray}`, shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
