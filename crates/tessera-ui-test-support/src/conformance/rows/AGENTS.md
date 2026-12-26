# crates/tessera-ui-test-support/src/conformance/rows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The preference row table and the checks over it. `table.rs` declares what each searchable row of every section of `SECTIONS` asks of the application, except the search-only rows that `SEARCH_ONLY` in `checks.rs` lists; `checks.rs` verifies coverage, dispatch and provider conformance.

## Key Files
| File | Description |
|---|---|
| `table.rs` | `preference_rows()`: the one declaration of each row's `PreferencesChange`, persistence, drive and rejection |
| `checks.rs` | `preference_rows_cover_the_sections`, `preference_rows_dispatch`, `provider_rows_conform`, anchor helpers |
| `checks/state.rs` | `operate_through_state`, `state_built_anchors`: the rows driven through the shared state |
| `checks/descriptors.rs` | `page_conditions`, `descriptor_violations` |

## For AI Agents

### Working In This Directory
A new row in `SECTIONS` needs an entry in `table.rs`, and no entry may name a row that does not exist (`preference_rows_cover_the_sections` fails otherwise). A row a provider does not expose is declared, never silent.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-test-support` (`descriptor_tests` in `checks/descriptors.rs`).

## Dependencies

### Internal
`tessera-ui` (`SECTIONS`, `PreferencesChange`), `tessera-settings`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
