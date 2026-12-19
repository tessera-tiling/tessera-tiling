# crates/tessera-ui-qt/tests/qml

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
QML fixtures that tests load into the real engine to probe one behaviour of a component: compact layouts, rule editing flows, area flows, toasts, surface tokens, provider values and i18n.

## Key Files
| File | Description |
|---|---|
| `RulesDrag.qml, RulesCompact.qml, RulesColors.qml, RulesToast.qml, RulesPanelWarning.qml, RulesVerdictFailure.qml` | Rules page behaviours |
| `AreasCompact.qml, AreasCreateRule.qml, AreasKeyboard.qml, AreasToast.qml` | Areas page behaviours |
| `LayoutsDrag.qml` | Layouts page cycle row drag and drop |
| `LayoutsKeyboard.qml` | Layouts page with a selected page tab: Tab walks to a cycle row (loaded by `tests/qt_ui/pages/layouts.rs`) |
| `LayoutsRows.qml` | Layouts page with a reader of the texts one cycle row shows |
| `ColorRowClick.qml` | Colour row click (loaded by `tests/x11/accent_click.rs`) |
| `ProviderValues.qml` | Settings cell drawing every factory node (loaded by `provider_core_values.rs`) |
| `SurfaceTokens.qml, QuestionOrder.qml, CompactProbe.qml, FormProbe.qml, I18nProbe.qml` | Toast/sheet/question tokens, question button order and form, compact and i18n probes |

## For AI Agents

### Working In This Directory
Fixtures are test inputs only. They are loaded by the Rust tests (`include_str!` of the file, or the QML engine); a fixture no test loads is dead. Keep them to one behaviour each.

### Testing Requirements
Run through their loaders: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (`qt_ui`), `--test provider_core_values`, and the `x11` binary for `ColorRowClick.qml`.

## Dependencies

### Internal
The `app.tesseratiling.tessera` QML module of `qml/`.

### External
Qt Quick, Qt Quick Controls, Kirigami.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
