# crates/tessera-backend/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of the port: operation outcome classification, queue overflow, capability gating, registry and tracker state, facet contracts, the shared conformance kit (from `tessera-backend-test-support`), and three workspace-level ratchets (`dependency_rules`, `test_architecture_rules`, `module_organization_rules`).

## Key Files
| File | Description |
|---|---|
| `driver.rs`, `operation_outcome_contract.rs`, `native_operations.rs` | Applied/timeout classification with a hand-moved clock; geometry classification; diagnostic codes |
| `event_queue_contract.rs`, `event_loss_contract.rs` | Queue overflow and loss reporting |
| `drag_state.rs`, `grab_policy.rs`, `tracker_state.rs`, `frame_ledger_golden.rs` | Drag machine, chord grab policy, tracker and heartbeat, frame ledger |
| `backend_registry.rs`, `registry_permutations.rs`, `backend_tick.rs`, `all_backend_ids_and_traces_contract.rs`, `trace_contract.rs` | Selection types, slugs, traces, tick |
| `atomic_capabilities_contract.rs`, `capability_matrix_and_unsupported_contract.rs`, `native_facets.rs`, `facet_forwarding.rs`, `traits_contract.rs` | Capability and facet rules |
| `decorations_contract.rs`, `picker_contract.rs`, `pointer_contract.rs`, `inspection_contract.rs` | Optional-facet contracts: absence is an explicit unsupported result |
| `conformance_kit.rs`, `contract_cases.rs`, `contract_reference.rs`, `adapter_semantics_contract.rs`, `error_capability_contract.rs` | Shared conformance suites against the in-memory reference |
| `parity_ledger.rs` | Neutral semantics consumed by the app (manageability verdicts live in `tessera_core::rules`) |
| `contract.rs` | Root of the `contract` target: includes the contract suites as modules |
| `port_behavior.rs` | Root of the `port_behavior` target: includes the registry, driver, tracker, drag, facet, frame ledger and conformance kit suites as modules |
| `event_gate_contract.rs` | Event gate: sequence order, gaps, backlog overflow and frames |
| `output_geometry_contract.rs` | Output geometry: clipping, rejection, unread scale stays unavailable, provenance |
| `dependency_rules.rs` | Crate topology rules R1 to R5 against `cargo metadata` (split, role, edges, linkage, test shape) and `ACCEPTED_DEVIATIONS` |
| `crate_roles.rs` | The role of every crate by name, shared by `dependency_rules` and `module_organization_rules` (a module, not a test target) |
| `test_architecture_rules.rs`, `test_architecture_allowlist.txt` | Test-architecture ratchet and its baseline counts (`rule:path count`) |
| `module_organization_rules.rs`, `module_organization_allowlist.txt` | `src/` module-organization ratchet (`mod.rs`, `#[path]`, file size, micro-files, `tessera-ui` layering, provider/backend roles, `AGENTS.md` paths) and its baseline |

## Subdirectories
| Directory | Purpose |
|---|---|
| `port_units/` | The `port_units` target: unit-level behaviour of the backend port types, through the public API |

## For AI Agents

### Working In This Directory
- Use `FakeClock`; no `thread::sleep`. No live window managers, host packages or source-text reads.
- Do not raise a count in `test_architecture_allowlist.txt` or `module_organization_allowlist.txt`; the debt may only shrink.
- A topology finding is fixed at its root, not excepted in `dependency_rules.rs` (only a dated, reasoned `ACCEPTED_DEVIATIONS` entry that fails once the finding is gone). A new crate gets its role in `crate_roles.rs` in the same commit.
- `port_units/`: Time is passed in or moved by a fake clock; never sleep.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --all-targets`. Dependency rules alone: `cargo nextest run --locked -p tessera-backend --test dependency_rules`.

### Common Patterns
Reference drivers and fault-injecting doubles from `tessera-backend-test-support`; each lying implementation is caught with its rule tag.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-test-support`, `tessera-core`.

### External
`rstest`, `tempfile`, `serde_json` (reads `cargo metadata`), `tracing-subscriber`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
