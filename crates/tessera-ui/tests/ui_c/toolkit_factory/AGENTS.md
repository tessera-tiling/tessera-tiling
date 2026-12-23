# crates/tessera-ui/tests/toolkit_factory

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The abstract factory and the realizer: a tree becomes one peer per node, and a changed tree changes the existing peers instead of rebuilding the surface. The directory is one integration-test target named `toolkit_factory` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `described_by.rs` | A row's help note describes its control through `described_by` |
| `described_by.rs`, `realization.rs`, `refusal_and_accessible_names.rs`, `support.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^toolkit_factory::/))'`.

## Dependencies

### Internal
`tessera-ui::toolkit::{factory, realize, peers}`.

### External
`strum`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
