# crates/tessera-ui/src/preferences/pages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Each surface of the Preferences window declared once as a tree of nodes (`crate::toolkit::component::Tree`) that every provider realizes, together with the state object of each page. A page function takes the model and a `Profile`; a `*_state.rs` file holds what the user sees and which dialog is open.

## Key Files
| File | Description |
|---|---|
| `../pages.rs` | Module list |
| `shell.rs`, `shell_state.rs`, `nav.rs` | Window shell (header, sidebar, search), its state (`ShellState`, `WindowPhase`, `OPENING_PAGE`), navigation ids |
| `rows.rs`, `state.rs`, `cards.rs` | Generic rows (`rows`, `RowsError`, `row_look`), the state of one page's rows (`OnChange`, `Snapshot`, `Escape`), the card builder |
| `unsaved.rs` | `UnsavedInputs`: the value each control keeps until the session takes it, for every page |
| `driver.rs`, `page_set.rs` | `PreferencesPage` contract and `PageDriver<F: ToolkitFactory>`; `PageSet` opens the page state of each section from one `WindowSession` |
| `about.rs`, `about_state.rs` | About page and the status line after its buttons |
| `application.rs`, `mouse.rs`, `spacing.rs` | Application, Mouse and Spacing pages |
| `areas.rs`, `areas_state.rs` | Areas and windows page and its state (`AreasPageState`) |
| `layouts.rs`, `layouts_state.rs` | Layouts page and its state (`LayoutsPageState`): the moves of a card, and what the session answers |
| `layouts_state/` | Handlers of `LayoutsPageState` (`layouts_state.rs`) |
| `rules.rs`, `rule_editor.rs` | Rules page and the rule editor dialog |
| `shortcuts.rs` | Shortcuts page; `ShortcutsState` is in `crate::view_model` |
| `settings_state.rs` | `SettingsState`: the driver of the settings pages; their pure state (`SettingsRequest`, `McpSectionState`, `IntegrationStrip`) is in `crate::view_model` |
| `permission.rs`, `integration.rs` | Accessibility permission page and the opt-in integration group |
| `dialogs.rs`, `notices.rs`, `previews.rs` | Secondary surfaces (question, sheet, form), toast and banner, previews and diagrams |
| `awaiting.rs` | What a page does with the answer to a change it asked the session for |
| `dialogs/state.rs` | `DialogRequest`, `DialogRefusal` and the open-dialog state |
| `driver/page_driver.rs` | `PageDriver`: realizes the page tree through a `ToolkitFactory` and applies its effects (`apply_effects`); the `PageRenderer` contract |
| `driver/page_impls.rs` | The `PreferencesPage` implementation of each page state |
| `layouts_state/moves.rs` | Moving a layout of the cycle: by the Move menu, a drop or Alt plus an arrow |
| `layouts_state/answers.rs` | A change the page asks the session for, and what the answer does to the control that asked |
| `notices/state.rs` | `NoticesRequest`, `NoticesState` |
| `notices/voice.rs` | What the notices tell the reader without drawing it |
| `rule_editor/matching.rs` | The match fields: when the rule applies and to which application |
| `rule_editor/reach.rs` | What the rule does and which windows it reaches |
| `settings_state/inputs.rs` | The inputs of the pages (sides and rows): send and settle |
| `settings_state/status.rs` | The screen state of the pages and the answers they wait for |
| `welcome.rs` | The Welcome page |
| `shell/organization.rs` | The line beside the organization switch of the header |

The AI agents and Profiles pages belong to Pro, in `crates/tessera-pro/features/src/preferences/`.

## Subdirectories
| Directory | Purpose |
|---|---|
| `dialogs/` | State of the secondary surfaces of the Preferences window: at most one question, sheet or form dialog is open, and this tracks which one and its tree |
| `notices/` | State of the window notices: the toast that says a change was saved or not, and the failure band that keeps what the session refused, with the retry |
| `about/` | Parts of the About page (see `about/AGENTS.md`) |
| `areas/` | Parts of the Areas page (see `areas/AGENTS.md`) |
| `driver/` | `PreferencesPage` for each page state, and `PageDriver` |
| `layouts/` | Parts of the Layouts page (see `layouts/AGENTS.md`) |
| `rule_editor/` | Parts of the rule editor dialog (`rule_editor.rs`) |
| `rules/` | State of the Rules page and its editor (see `rules/AGENTS.md`); page parts `ids.rs`, `rows.rs`, `listing.rs`, `tester.rs`, `sections.rs` |
| `settings_state/` | Handlers of `SettingsState` (`settings_state.rs`), the driver of the settings pages |
| `shortcuts/` | Anchors, key caps and state of the Shortcuts page (see `shortcuts/AGENTS.md`); page parts `rows.rs`, `bases.rs` |
| `page_set/` | `tests.rs`: unit tests of `page_set.rs` |
| `rows/` | `editor.rs`: the node that edits the control of a row |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- A page declares structure, order, groups and semantic names (`Spacing`, `Text`, `Color`, `ControlSize`) and gives every node a stable `NodeId`; it holds no widget and reads no native control back.
- Page input lands in the page's state object, which answers with a tree and a request (`*Request`); do not keep state in a provider.
- Page trees are pinned by snapshots in `tests/ui_*/snapshots/` (insta); review a snapshot diff, do not accept it blindly.
- `dialogs/`: The dialog trees themselves are declared in `dialogs.rs`. Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^pages_dialogs::/)) or (binary(=ui_a) and test(/^pages_dialogs_state::/))'`.
- `driver/`: Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_a) and test(/^page_driver_sync::/)'`.
- `layouts_state/`: Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_b) and test(/^pages_layouts_state::/)'`.
- `notices/`: The toast and banner trees are in `notices.rs`. Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^pages_notices::/)) or (binary(=ui_a) and test(/^pages_notices_state::/))'`.
- `rule_editor/`: Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_d) and test(/^pages_rules::/)'`.
- `settings_state/`: Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^settings_requests::/)) or (binary(=ui_a) and test(/^settings_state_draft::/)) or (binary(=ui_a) and test(/^pages_settings::/))'`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^pages_about::/)) or (binary(=ui_b) and test(/^pages_areas::/)) or (binary(=ui_b) and test(/^pages_layouts::/)) or (binary(=ui_c) and test(/^pages_rows::/)) or (binary(=ui_d) and test(/^pages_rules::/)) or (binary(=ui_a) and test(/^pages_settings::/)) or (binary(=ui_d) and test(/^pages_shell::/)) or (binary(=ui_d) and test(/^pages_shortcuts::/))'`, the `*_state` modules (`pages_areas_state`, `pages_layouts_state`, `pages_rules_state`, `pages_shortcuts_state`, `pages_notices_state`, `pages_dialogs_state`) and `-E '(binary(=ui_c) and test(/^general_page::/))'`.

## Dependencies

### Internal
`crate::toolkit` (`Tree`, `NodeId`, `Profile`, `ToolkitFactory`), `crate::preferences` (model, edit, navigation, rules, areas), `crate::view_model`, `crate::preview`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
