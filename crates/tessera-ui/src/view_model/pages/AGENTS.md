# crates/tessera-ui/src/view_model/pages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The pure state of the preference pages: what a page holds, decides and asks the window for, apart from the tree that shows it. The page builders and drivers in `crate::preferences::pages` read this state; nothing here reads them.

## Key Files
| File | Description |
|---|---|
| `../pages.rs` | Re-exports and `Escape`, the answer a page gives to the neutral Escape event |
| `about.rs` | `AboutState` (its node-addressed handlers are in `preferences/pages/about.rs`), `AboutField`, license facts |
| `areas.rs`, `areas/` | The Areas and windows page model: `AreasState` and its board, plan, rows and wording (see `areas/AGENTS.md`) |
| `diagnostics.rs` | `DiagnosticsState`, `WarningKind`, `HiddenControlsGroup`, `split_sentence` |
| `layouts.rs`, `layouts/places.rs` | `LayoutsGallery`, `LayoutTable`, the cycle moves and the sentences that report them; `every_layout`; where each layout is in use (`used_places`, `areas`, `monitors`, `cell_layout`) |
| `permission.rs` | `PermissionPane`: the macOS Settings pane that holds the grant |
| `rules.rs`, `rules/` | `RulesRequest`, `RulesSnapshot`, `RuleEditor`, and the Rules page model: `RulesState`, conditions, rows, editor plan, tester, picker (see `rules/AGENTS.md`) |
| `settings.rs` | `SettingsRequest`, `McpSectionState`, `IntegrationStrip`, `integration_outcome` |
| `shortcuts.rs` | `ShortcutsState`, `ShortcutsSnapshot`, `ReservedChord` |
| `tests.rs` | Unit tests of the About and diagnostics state |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- No import of `crate::preferences::pages` (`module_organization_rules` layer check). Node ids and trees belong to the page that draws them.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --lib view_model::pages` and `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^settings_requests::/)) or (binary(=ui_c) and test(/^mcp_section::/)) or (binary(=ui_b) and test(/^rich_page_state::/))'`.

## Dependencies

### Internal
`crate::integration`, `crate::preferences` (model, sections, edit), `crate::preview`, `crate::toolkit` (component, input, fold, drawn), `tessera-core`, `tessera-i18n`, `tessera-settings`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
