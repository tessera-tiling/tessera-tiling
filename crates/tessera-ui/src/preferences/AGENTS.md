# crates/tessera-ui/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Everything the Preferences window decides, as pure data: the model it renders, the changes it reports, validation of typed text, the section table and local search, each page declared as a node tree, window rules, shortcuts and the window state machine. Providers only realize it.

## Key Files
| File | Description |
|---|---|
| `../preferences.rs` | Module root: `PreferencesWindowPolicy`, `window_width`, re-exports |
| `model.rs` | `PreferencesModel`: the values the window renders |
| `change.rs`, `change_port.rs` | `PreferencesChange` and its mapping to application actions; `ChangePort` for sending a change and hearing the answer |
| `parse.rs` | Validation of numbers, shortcuts and rule lists; `FieldError`, `NumericField` |
| `panes.rs`, `pane_general.rs` | Pane models: what each section edits; the General/Application pane model |
| `labels.rs` | `LAYOUT_ENTRIES` table and localized names of layouts, scopes and workspaces |
| `layout_cycle.rs` | Layout gallery state (`CycleState`); the rich page state (gallery, diagnostics, About) is in `crate::view_model` and re-exported here |
| `window_controller.rs`, `window_session.rs`, `window_chrome.rs`, `refresh_gate.rs` | Window state machine (`WindowInput`, `WindowCommand`, `WindowHost`), session state, shell texts and window actions, rebuild gate |
| `commands.rs` | Command vocabulary by catalog id and the catalog-id manifest `message_ids` |
| `capture.rs`, `preview_model.rs`, `session_facts.rs`, `diagram.rs` | Preview capture states, unavailable-control facts, session facts types, supporter view values, Mouse option diagram |
| `debug.rs` | Redacted, paste-safe diagnostic report |
| `edit.rs` | Turns an edit of one native control into a `PreferencesChange` |
| `navigation.rs` | Section table and local search of the window |
| `pages.rs` | Module list of the page trees |
| `remote.rs` | The preferences session for a window that runs in its own process |
| `wire.rs` | Wire form of that session, versioned by `WIRE_VERSION`; unknown fields are refused |
| `rule_form.rs` | What a rule editor decides: the form, the save, the preview, removal with undo |
| `sections.rs` | What each section promises: saved to the file, this session only, or not available yet |
| `session_change.rs` | Whether an open window is rebuilt or only reads the session again |
| `shortcuts.rs` | Editable shortcut rows read from the configured key bindings |

## Subdirectories
| Directory | Purpose |
|---|---|
| `debug/` | Redacted diagnostic report and recovery prompt (see `debug/AGENTS.md`) |
| `edit/` | Control-id table, numeric bounds and text codecs for edits (see `edit/AGENTS.md`) |
| `navigation/` | Section table, local search, anchors, page memory (see `navigation/AGENTS.md`) |
| `pages/` | Each page declared as a node tree with its state (see `pages/AGENTS.md`) |
| `rule_form/` | The form a rule editor shows (see `rule_form/AGENTS.md`) |
| `sections/` | Section promises and row groups (see `sections/AGENTS.md`) |
| `shortcuts/` | Chord grammar of the shortcut recorder and key caps (see `shortcuts/AGENTS.md`) |
| `capture/` | `states.rs`: the table of every capture state |
| `change/` | Control ids, command action names and `ChangeFailure` (see `change/AGENTS.md`) |
| `window_controller/` | `WindowController` handlers (`dispatch.rs`, `lifecycle.rs`, `actions.rs`, `timers.rs`) and its unit tests (see `window_controller/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- A value or rule a provider needs goes here as data first; the provider only picks the native widget.
- Every user-visible string is a `tessera_i18n::Message` id; add the id to all 10 catalogs (`cargo nextest run --locked -p tessera-i18n --test locale_parity`).
- Charter known deviation: `navigation/` still mixes several responsibilities.
- Only `pages/` and the window orchestration (`window_controller`, `window_session`, `window_chrome`) may import `crate::preferences::pages`; every other module reads page-neutral layers (`crate::view_model::pages`, `shortcuts/`) (`module_organization_rules` layer check `layer:tessera-ui:preferences->preferences::pages`).

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --all-features`; examples of targeted targets: `-E '(binary(=ui_c) and test(/^preferences_navigation::/))'`, `-E '(binary(=ui_a) and test(/^preferences_sections::/))'`, `-E '(binary(=ui_b) and test(/^preferences_tab_logic::/))'`, `-E '(binary(=ui_c) and test(/^action_catalog::/))'`, `-E '(binary(=ui_c) and test(/^control_plan::/))'`.

## Dependencies

### Internal
`tessera-core` (layouts, rules, geometry), `tessera-settings` (`Settings`, `FloatingBundle`), `tessera-i18n`, `crate::toolkit`, `crate::view_model`.

### External
`thiserror`, `strum`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
