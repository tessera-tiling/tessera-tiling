# crates/tessera-ui/tests/preferences_navigation

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Headless coverage of the navigation shell and local search: which sections exist, what the search matches, which control a hit belongs to and where a selection lands. The directory is one integration-test target named `preferences_navigation` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `navigation_sections.rs`, `search_entries.rs`, `search_ranking_and_folding.rs`, `support.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^preferences_navigation::/))'`.

## Dependencies

### Internal
`tessera-ui::preferences::navigation`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
