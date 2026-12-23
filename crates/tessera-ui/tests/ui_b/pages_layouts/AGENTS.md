# crates/tessera-ui/tests/pages_layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Layouts page declared once: the cycle gallery, the add choice, cycle keys and the "Where to use" table. The directory is one integration-test target named `pages_layouts` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `golden_and_table.rs` | Page golden, table rows and cells, and refusal lines |
| `table_and_folder.rs` | Table cells, names and compact form, and the layouts folder |
| `accent_previews.rs` | The mark and the preview draw the accent of the active theme |
| `support.rs` | Fixtures and helpers shared by the parts |

## Subdirectories
| Directory | Purpose |
|---|---|
| `snapshots/` | `insta` snapshots of this target (data, no AGENTS.md) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_layouts::/))'`.

## Dependencies

### Internal
`tessera-core::layout`, `tessera-ui::preferences::pages::layouts`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
