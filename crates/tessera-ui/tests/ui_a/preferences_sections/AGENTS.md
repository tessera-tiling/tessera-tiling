# crates/tessera-ui/tests/preferences_sections

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Headless coverage of the per-section promises: which adjustments are saved in the configuration, which hold only for the session and which are unavailable. The directory is one integration-test target named `preferences_sections` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `section_promises.rs`, `pane_model.rs`, `support.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^preferences_sections::/))'`.

## Dependencies

### Internal
`tessera-ui::preferences::sections`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
