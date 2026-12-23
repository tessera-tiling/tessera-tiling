# crates/tessera-ui/tests/pages_areas

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Areas and windows page declared once from `AreasState`: board, filter, windows of the card shown, selection bar and last-move notice. The directory is one integration-test target named `pages_areas` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `golden_and_filters.rs` | Page golden, windows listed, selection bar and the move notice with its undo |
| `miniatures_and_cards.rs` | Card miniatures, cards on a line, monitor scope and the follow switch |
| `support.rs` | Fixtures and helpers shared by the parts |

## Subdirectories
| Directory | Purpose |
|---|---|
| `snapshots/` | `insta` snapshots of this target (data, no AGENTS.md) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_areas::/))'`.

## Dependencies

### Internal
`tessera-core::layout`, `tessera-ui::preferences::pages::areas`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
