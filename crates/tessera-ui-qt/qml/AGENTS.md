# crates/tessera-ui-qt/qml

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The QML module `app.tesseratiling.tessera`: the Preferences window, the HUD and every row, panel, card and prompt they are made of, in Qt Quick Controls, Kirigami and Kirigami Addons. Top-level files are the window shell, the row delegates and shared controls; page-specific pieces sit in subfolders.

## Key Files
| File | Description |
|---|---|
| `PreferencesWindow.qml` | The Preferences window view |
| `Sidebar.qml` | Sidebar and search of the sections |
| `RowDelegate.qml` | Delegate of one row of the open page (dispatches on the realized node) |
| `Translation.qml` | Native values for the names of `tessera-ui`; the values of its own are a known deviation (crate charter) |
| `Ui.qml` | Shared QML helpers |
| `HudWindow.qml, HudCard.qml, HudLayer.qml` | The HUD surface and its card |
| `CardBadge.qml` | The mark of Tessera on the top edge of the HUD card and of the shortcuts panel |
| `RulesPagePanel.qml, LayoutGalleryPanel.qml, AreasPanel.qml, AboutPanel.qml, ShortcutsPanel.qml, SettingsPanel.qml` | Panels of the pages (rich panels and tree-driven pages) |
| `SwitchRow.qml, ChoiceRow.qml, NumberRow.qml, EntryRow.qml, ColorRow.qml, ButtonRow.qml, RadioRow.qml, InfoRow.qml, FieldRow.qml, FormRow.qml` | Form rows of the preference controls |
| `Toast.qml, StatusBand.qml, NoticeBand.qml, QuestionPrompt.qml, OverlaySheet.qml, ColorDialogHost.qml` | Notices, status band and modal surfaces |
| `FormDelegateCollapsible.qml` | Collapsible form delegate; checks `"expanded" in control.Accessible` for Qt 6.12 |
| `CardFrame.qml, CardSegment.qml, FormListCard.qml, FoldBackground.qml` | Card frame, the slice of a card behind one row, the rows of a form group and the fold background |
| `ChoiceBox.qml, OutlineButton.qml, PillSwitch.qml, PrototypeOutline.qml` | Drop-down box, outlined button, on/off switch and the dark-scheme outline of controls |
| `GroupHeading.qml, HelpText.qml, Pill.qml, HiddenBadge.qml, Keycap.qml, KeycapRow.qml` | Group title with rule, help text of a row, small outlined label, the "+N" of hidden windows, one shortcut key and the keys of a shortcut |
| `PaintedPicture.qml`, `RowDiagram.qml` | Canvas that replays a picture painted by the core; the diagram of a Mouse switch on it |
| `areas/AreaCard.qml` | One card of the board: miniature, name, text, layout |
| `areas/AreaRow.qml` | One window of the list: grip, check box, name, state, "Move to" and rule button |
| `layouts/WhereToUse.qml` | Switches that put layouts in use, and the table of areas and monitors |
| `GuideWindow.qml` | The guide window |
| `GuideLayer.qml` | The guide as a layer-shell overlay |
| `PanelLayout.qml` | Measures the native items of a page and applies the solved layout |
| `WelcomeWindow.qml` | The Welcome window |

## Subdirectories
| Directory | Purpose |
|---|---|
| `about/` | About page pieces: identity, health, session, problems, help folds, integration, reset prompt (see `about/AGENTS.md`) |
| `areas/` | Pieces of the Areas page board |
| `layouts/` | Layout gallery card and the "where to use" group |
| `prefs/` | Window chrome pieces: page header, page list, compact band, panel buttons, shortcuts header, style restart (see `prefs/AGENTS.md`) |
| `rules/` | Rules page rule row, editor and tester (see `rules/AGENTS.md`) |
| `settings/` | Settings page cell and spacing preview (see `settings/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- QML renders typed properties from the Rust bridge and sends user edits back; it holds no business or configuration policy, no hardcoded user-facing strings and no visual literal (values come from `tessera-ui` through `Translation.qml`). Use native Qt Quick Controls, Kirigami and Kirigami Addons controls first. The floor is Qt 6.8 and Kirigami 6.13: use a newer API only with a fallback. `build.rs` builds these files into the QML module `app.tesseratiling.tessera`; check how it lists files before adding one. Known deviations (rule-editing policy and hardcoded control anchors in `RowDelegate.qml`, `Sidebar.qml`, `RulesPagePanel.qml`, `LayoutGalleryPanel.qml`, `AboutPanel.qml`) are listed in the crate charter; do not add more.
- `areas/`: Area destination logic still partly lives in QML (crate charter, Known deviations); do not extend it.

### Testing Requirements
QML views are exercised through the real QML engine by the offscreen `qt_ui` binary: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (opt-in, `harness = false`; exits 3 when a prerequisite is missing). Never write tests that read `.qml` files as text. Targeted: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui -- qt_ui::components::rows_conform`.

### Common Patterns
Each page piece takes the node the tree declares plus a controller from the Rust bridge, and draws only what the node says. Files open with a comment naming what they draw and which node and controller they receive.

## Dependencies

### Internal
`src/platform/bridge*` (models, `Bus`), `src/platform/*.rs` page controllers.

### External
Qt Quick, Qt Quick Controls, Kirigami and Kirigami Addons (QML imports); the Rust bridge (`app.tesseratiling.tessera` module) provides the models and controllers.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
