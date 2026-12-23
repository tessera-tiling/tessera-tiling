# crates/tessera-ui/tests/general_page

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The General, Layouts, Spacing, AI agents and Shortcuts pages of the neutral model against the structure of the GTK tab (`tessera-ui-gtk/src/preferences/tabs/general.rs`): same groups, same controls in the same order, and search anchors that reach a control. The directory is one integration-test target named `general_page` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `structure.rs` | Groups, control order, titles and anchors |
| `application.rs` | Application page rows |
| `agents.rs` | AI agents page and its mode |
| `layouts.rs` | Layouts page offers |
| `spacing.rs` | Spacing page enabled states |
| `narrow.rs` | 430 px pages measured against `narrow_430.jsonl` |
| `narrow_430.jsonl` | Measured text widths per system and page (fixture data) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.
- `narrow.rs` reads `narrow_430.jsonl`; regenerate it only from a new measurement.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^general_page::/))'`.

## Dependencies

### Internal
`tessera-ui` public API, `tessera-i18n` (`Localizer`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
