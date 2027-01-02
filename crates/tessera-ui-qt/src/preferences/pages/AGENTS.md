# crates/tessera-ui-qt/src/preferences/pages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
What the Qt window reads of each page, beside the page bridges in `../../platform/`.

## Key Files
| File | Description |
|---|---|
| `about.rs` | Whether the About page is shown and where one of its nodes is |
| `areas.rs` | The Areas page as JSON for QML: nodes, miniatures, drawn values and scheme |
| `layouts.rs` | The picture of one layout as QML draws it |
| `settings.rs` | Node lookup, JSON and actions of the Settings page |

## For AI Agents

### Working In This Directory
Which nodes a page has is declared by `tessera-ui`; add none here.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`.

## Dependencies

### Internal
`tessera-ui`, `tessera-i18n`, `tessera-core`, `../../peers/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
