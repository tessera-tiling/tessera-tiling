# crates/tessera-backend-test-support/src/contract

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The shared semantic contract suite a backend adapter must pass before it may be reported as supported. Each checker returns one tagged entry per broken invariant, so a lying implementation is caught with the rule's own tag.

## Key Files
| File | Description |
|---|---|
| `../contract.rs` | `ContractFixture`, `ContractCase`, `violations` |
| `cases.rs` | The data-driven table of contract cases |
| `conformance.rs` | `ConformanceHarness` (with its required input factories), the closed `Check` set, dated `Waiver`s, `Scenario`, `OpenedSession`, `Violation`, `report` and `run`: one entry point for the whole contract |
| `fakes.rs` | Doubles shared by the integration tests (`FacetDriver`, `StubFactory`, `snapshot`) |
| `session.rs` | Session-wide rules, waiting helpers, `Timeline`, inventory case, wake and declaration checks |
| `model.rs` | Error, capability, eligibility and focus rules |
| `geometry.rs`, `focus.rs`, `outputs.rs`, `workspace.rs` | Placement/minimize/maximize, focus, output, workspace cases |
| `monitors.rs` | The monitors every backend must give the same key, and the EDID bytes of a monitor |
| `shortcuts.rs`, `picker.rs`, `decorations.rs`, `inspection.rs` | Hotkey, pick, decoration, inspection and window-state cases |
| `tracker.rs` | Top-level tracker tombstone and resync-timing contract |
| `fakes/populated.rs` | The conformance population over the stub session, and the faults its platform performs |

## Subdirectories
| Directory | Purpose |
|---|---|
| `conformance/` | Fixture population, injected faults and the checks outside the facet cases (see `conformance/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- New case: add a checker in the matching area file, a `Check` variant and an entry in `cases.rs`; every harness applies it, and one that fails it adds a dated `Waiver`.
- A helper that reads time takes the harness's `Clock`; it never calls `Instant::now()`.
- Platform `cfg` here is limited to what `tessera-backend`'s charter records for `session.rs`-style files.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test port_behavior --test contract conformance_kit:: contract_reference:: contract_cases::`

### Common Patterns
Checker functions take a `&ContractSubject` and a `&ContractFixture` and return `Vec<String>` of tagged violations; the conformance kit collects them as `Violation`.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`strum`, `thiserror`, `pretty_assertions`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
