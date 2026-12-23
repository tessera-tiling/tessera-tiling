# crates/tessera-ui/src/view_model/draft

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The `impl PreferencesDraft` blocks that answer the control descriptors of each page (`*_controls`), one file per page.

## Key Files
| File | Description |
|---|---|
| `about.rs` | Descriptors of the About page (diagnostics controls) |
| `agents.rs` | Descriptors of the AI agents (MCP) section |
| `application.rs` | Descriptors of the Application page |
| `layouts.rs` | Descriptors of the Layouts page |
| `mouse.rs` | Descriptors of the Mouse page |
| `rules.rs` | Descriptors of the Rules page |
| `shortcuts.rs` | Descriptors of the Shortcuts page |
| `spacing.rs` | Descriptors of the Spacing page |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Descriptors are declared by `ControlKind` and message ids; no widget names.
- No import of `crate::preferences::pages`: the page builders read these descriptors, never the reverse (`module_organization_rules` layer check).

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^descriptor_units::/)) or (binary(=ui_c) and test(/^exposed_rows::/))'`.

## Dependencies

### Internal
`super::descriptor`, `super::pages` (pure page state), `crate::preferences` (model, edit, sections), `tessera-i18n`, `tessera-settings`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
