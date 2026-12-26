# crates/tessera-ui-qt/src/platform/bridge

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Methods and controllers moved out of `bridge.rs` (cxx-qt accepts `impl qobject::X` outside the bridge module): the `Bus`, the section and row list models, and the controllers QML reads text, styles and shell state from.

## Key Files
| File | Description |
|---|---|
| `window.rs` | The `QtApp` this thread serves, the `Bus` (window-wide signals), announcements and the locale before a window exists |
| `roles.rs` | `SectionRole`, `RowRole`: the role ids Qt asks for and the names QML reads |
| `sections.rs` | `SectionsModel` methods |
| `rows.rs` | `RowsModel` methods over the rows of the open page (the row model is `../../preferences/widgets.rs`) |
| `shell_controller.rs` | What the window shell asks of the session: opening page, inline panels, recovery actions, diagnostics |
| `style_controller.rs` | HUD card measures and notice scheme from the core |
| `text_controller.rs` | Catalog text and key sequences of the shortcut recorder |
| `panel_layout.rs` | Turns live measurements of Qt Quick items into the frame map of a Preferences panel |

## For AI Agents

### Working In This Directory
Read values from `tessera-ui` (scheme, drawn values, trees); never add a value or rule here. Files listed in the crate charter's Known deviations (`rows.rs`, plus `../bridge.rs`) still hold some policy; do not extend it. User-facing text goes through the shared catalog.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (`tests/qt_ui/components`, `tests/qt_ui/pages`, `tests/qt_ui/provider/toast.rs`).

## Dependencies

### Internal
`../bridge.rs`, `tessera-ui`, `tessera-i18n`, `../../peers/factory.rs`.

### External
`cxx-qt`, `cxx-qt-lib`, `serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
