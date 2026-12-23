# crates/tessera-ui/tests/diagnostics

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The debug summary a session shows and the divergence sentences when a window did not follow. The directory is one integration-test target named `diagnostics` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `summary.rs` | Plain-Markdown, localized debug summary |
| `divergence.rs` | One row per divergence kind and its sentence in every shipped locale |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^diagnostics::/))'`.

## Dependencies

### Internal
`tessera-core::conciliation`, `tessera-ui::preferences`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
