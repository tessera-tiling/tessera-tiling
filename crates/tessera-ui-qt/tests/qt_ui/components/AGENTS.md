# crates/tessera-ui-qt/tests/qt_ui/components

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Qt binding of the Preferences components, each loaded by the real QML engine: rows and controls, rule and layout editors, the gallery, the About and diagnostics pages.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Module list |
| `common.rs` | Helpers shared by the component tests |
| `rows.rs, rows_conform.rs, matrix.rs, forms.rs, margins.rs` | Row controls, the shared row-conformance run, control matrix, forms, margins |
| `rules_editor.rs, rules_list.rs, rules_page.rs, rules_refresh.rs, rich_rules.rs` | Rules editor and page |
| `layouts.rs, gallery.rs, gallery_bounds.rs, rich_layouts.rs, row_diagram_metrics.rs` | Layouts and gallery |
| `about.rs, app_glyph.rs, dialogs.rs, shell.rs, shortcuts.rs, shortcut_recorder.rs, sidebar_search.rs, surface_tokens.rs, fixed_font.rs, rich_controls.rs` | About, glyph, dialogs, shell, shortcuts, sidebar search, surface tokens, fixed-width font, rich controls |

## For AI Agents

### Working In This Directory
Register a new module in `mod.rs`. Modules run inside the single `qt_ui` process on the offscreen platform and use the shared helpers in `../../support/`.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` -- qt_ui::components::rows_conform qt_ui::components::rules_editor

## Dependencies

### Internal
`../../support/`, `tessera-ui-qt` crate internals, `tessera-ui-test-support`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
