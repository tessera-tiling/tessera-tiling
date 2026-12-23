# crates/tessera-ui/tests/pages_rows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The generic rows of a Preferences page: a group per run of controls, a row per control with the node its kind asks for, ids by control id, spacing by name. The directory is one integration-test target named `pages_rows` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `page_goldens.rs` | Page goldens, groups of controls and radio columns |
| `number_rows.rs` | Number rows, their unit and refusal, and the node state of other controls |
| `slider_wrapping.rs` | Slider and pop-up rows that wrap or stack in a narrow window |
| `support.rs` | Fixtures and helpers shared by the parts |

## Subdirectories
| Directory | Purpose |
|---|---|
| `snapshots/` | `insta` snapshots of this target (data, no AGENTS.md) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^pages_rows::/))'`.

## Dependencies

### Internal
`tessera-ui::preferences::pages::rows`, shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
