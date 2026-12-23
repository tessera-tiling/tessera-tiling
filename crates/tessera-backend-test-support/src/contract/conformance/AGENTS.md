# crates/tessera-backend-test-support/src/contract/conformance

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the conformance kit in `../conformance.rs`: the fixture population, the injected faults and the checks outside the facet cases.

## Key Files
| File | Description |
|---|---|
| `population.rs` | Two outputs, two workspaces and one window of each `Role`, with the checks of what an adapter reports about them |
| `faults.rs` | `Fault` and `Injection`: platform faults every harness injects, and the event rules that follow each |
| `checks.rs` | Checks of the harness model inputs, the declared profile and the population |

## For AI Agents

### Working In This Directory
A rule here applies to every adapter. Do not weaken it to make one adapter pass.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test port_behavior conformance_kit::`.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
