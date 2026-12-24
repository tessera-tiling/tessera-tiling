# crates/tessera-ui-qt/tests/qt_ui/pages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Pages of the Preferences window that own their own bridge: areas, layouts, shortcuts, save toast.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Module list |
| `areas_board.rs, areas_layout.rs, areas_common.rs` | Areas page board and layout |
| `layouts.rs, shortcuts.rs, save_toast.rs` | Layouts and Shortcuts pages and toast |
| `declared_nodes.rs` | Every text the core declares on a page is drawn, nothing covers a text or a control, and the pointer reaches each button, in two languages at three widths |
| `prototype_lists.rs` | The rows and separators of the Areas, Layouts and Rules lists lie in cards |
| `sample_rows.rs` | The reference sample rows of the Layouts page show their texts |
| `contributed_panel.rs` | Layout of a contributed page in the generic tree host, wide and compact |
| `recorded_row.rs` | A form row that records a shortcut: the recorder, Remove and the refusal |
| `fake_section.rs` | Entry, buttons, inline refusal and listener line of a contributed page |

## For AI Agents

### Working In This Directory
Register a new module in `mod.rs`. Modules run inside the single `qt_ui` process on the offscreen platform and use the shared helpers in `../../support/`.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`

## Dependencies

### Internal
`../../support/`, `tessera-ui-qt` crate internals, `tessera-ui-test-support`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
