# crates/tessera-ui/tests/action_catalog

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The action catalog: the names it gives, the shortcuts it binds, the actions it requests and the input it validates, without a display. The directory is one integration-test target named `action_catalog` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `actions.rs` | Order of action names and the change each action requests |
| `coverage.rs` | Every command id has a production caller and a message in every shipped locale |
| `layouts.rs` | One catalog entry and action per core layout |
| `shortcuts.rs` | Accelerators, key names and accepted input |
| `validation.rs` | Numeric bounds and rule-list shape |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^action_catalog::/))'`.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-ui::preferences`, shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
