# crates/tessera-ui/src/view_model

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The toolkit-neutral view model shared by every UI provider: the page list, `UiModel`, `PreferencesDraft`, neutral control descriptors, catalog ids and the HUD overlay state.

## Key Files
| File | Description |
|---|---|
| `../view_model.rs` | `PreferencesPage`, `UiModel`; re-exports of the submodules |
| `draft.rs` | `PreferencesDraft` and its base methods (`section_controls`, `pages`) |
| `descriptor.rs` | `ControlKind` and the neutral description of one control: kind, group, options, texts |
| `ids.rs` | Catalog ids and the choices the notification and appearance rows read (`UiStyleChoice`, `ui_style_choices_for`) |
| `hud_model.rs` | `HudModel`: the HUD overlay state every provider renders |
| `pages.rs` | Re-exports of the pure page state |

## Subdirectories
| Directory | Purpose |
|---|---|
| `draft/` | `impl PreferencesDraft` per page: the control descriptors (see `draft/AGENTS.md`) |
| `pages/` | Pure state of the preference pages (see `pages/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Put new code in a focused submodule; `../view_model.rs` keeps the shared types and re-exports.
- No import of `crate::preferences::pages` anywhere under this directory (`module_organization_rules` layer check).

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^descriptor_units::/)) or (binary(=ui_c) and test(/^exposed_rows::/)) or (binary(=ui_b) and test(/^neutral_ui_model_and_provider_registry_parity::/)) or (binary(=ui_b) and test(/^preference_language_model::/))'`.

## Dependencies

### Internal
`crate::preferences`, `crate::provider`, `tessera-settings`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
