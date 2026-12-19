# crates/tessera-backend/src/session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Submodules of `session.rs`: the facet table and the selected session's observation lifecycle.

## Key Files
| File | Description |
|---|---|
| `facets.rs` | The facet table; generates the `Facet` list and the facet-to-operation relation |
| `lifecycle.rs` | `BackendSession`, `BackendTick`, `ObservationStage`, `ObservationFailure`, driver of an unreachable backend |

## For AI Agents

### Working In This Directory
- The facet table is the single source for which operations a facet serves; adding a facet or operation edits it here.
- Platform `cfg` here is limited to the exceptions the charter records for `src/session.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test port_behavior backend_registry backend_tick native_facets`

### Common Patterns
`macro_rules!` (`for_each_facet!`) generates accessors and the facet list from one table.

## Dependencies

### Internal
`../capabilities`, `../facets`, `../events`.

### External
`std` only.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
