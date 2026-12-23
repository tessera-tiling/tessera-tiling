# crates/tessera-ui/tests/pages_about

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The About page declared once: identity card, Session card of the snapshot, session warnings and the action group, in every shipped locale. The directory is one integration-test target named `pages_about` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `golden_and_facts.rs`, `integration_group.rs`, `warnings.rs`, `compact_layout.rs`, `refresh_status.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^pages_about::/))'`.

## Dependencies

### Internal
`tessera-core::conciliation`, `tessera-ui::preferences::pages::about`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
