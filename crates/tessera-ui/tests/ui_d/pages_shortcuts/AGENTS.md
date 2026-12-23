# crates/tessera-ui/tests/pages_shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Shortcuts page declared once: filter chips, search entry, one row per command with a recorder leaf, conflict banner and the hint above the base combinations. The directory is one integration-test target named `pages_shortcuts` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `golden_and_default_state.rs` | Page golden, default filter, groups and search |
| `chips_and_compact_rows.rs` | Filter chips, search field, the More menu of a row and base combinations |
| `row_titles_and_anchors.rs` | Localized row titles, search anchors and conflict texts |
| `filter_segments.rs` | The filters as one segmented control, also in compact windows |
| `compact_rows_and_collisions.rs` | Compact row geometry, and the swap button of a colliding row |
| `support.rs` | Fixtures and helpers shared by the parts |

## Subdirectories
| Directory | Purpose |
|---|---|
| `snapshots/` | `insta` snapshots of this target (data, no AGENTS.md) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^pages_shortcuts::/))'`.

## Dependencies

### Internal
`tessera-ui::preferences::{ModifierNames, combination_label, edit}`, shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
