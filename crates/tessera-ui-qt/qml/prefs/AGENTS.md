# crates/tessera-ui-qt/qml/prefs

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Window chrome pieces of `PreferencesWindow.qml`.

## Key Files
| File | Description |
|---|---|
| `PageHeader.qml` | Title row of the page and its page-specific control |
| `PageList.qml` | Rows of the open section with a constant scroll-bar gutter |
| `CompactBand.qml` | Section selector of the compact window |
| `PanelButtons.qml` | Row that opens or leaves the section panel |
| `ShortcutsHeader.qml` | Filter field of the Shortcuts page |
| `FailureBand.qml` | One failure of the window: the stop, the broken file or the failed save |
| `StyleRestart.qml` | Notice and restart offer for a changed look |

## For AI Agents

### Working In This Directory
QML renders typed properties from the Rust bridge and sends user edits back; it holds no business or configuration policy, no hardcoded user-facing strings and no new visual literal (native design values live in `../Translation.qml` or come from `tessera-ui`). Use native Qt Quick Controls, Kirigami and Kirigami Addons controls first. Use no Qt or Kirigami API newer than Qt 6.11.2 / Kirigami 6.29.

### Testing Requirements
QML views are exercised through the real QML engine by the offscreen `qt_ui` binary: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (opt-in, `harness = false`; exits 3 when a prerequisite is missing). Never write tests that read `.qml` files as text.

### Common Patterns
Each file starts with a comment saying what it draws and which node, values and controller the page hands it.

## Dependencies

### Internal
Controllers and models from `src/platform/` (bridge) over `tessera-ui` page trees.

### External
Qt Quick, Qt Quick Controls, Kirigami and Kirigami Addons (QML imports); the Rust bridge (`app.tesseratiling.tessera` module) provides the models and controllers.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
