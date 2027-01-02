# crates/tessera-backend/src/capabilities

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Capability declarations, one per atomic operation. A capability report always derives from an `OperationSet`, so an adapter cannot advertise an operation it does not serve.

## Key Files
| File | Description |
|---|---|
| `../capabilities.rs` | Module docs, `OutputEnumerationGate`, `output_enumeration_gate`, `has_logical_outputs` |
| `operation.rs` | `BackendOperation`, `TILING_REQUIRED`, `SupportProfile`, the `OperationSet` bitset |
| `facts.rs` | `WindowFact` and `WindowFactSet`: the window state facts an adapter promises to report as known |
| `report.rs` | `Availability`, `AvailabilityReason`, `OperationCapability`, `CapabilityReport`, `validate_required_operations` |

## For AI Agents

### Working In This Directory
- Derive an operation set from the facets served (`OperationSet::serving`, `OperationSet::announced`); never declare it by hand.
- A new `BackendOperation` must also be mapped in `../session/facets.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test contract atomic_capabilities_contract capability_matrix_and_unsupported_contract` and `cargo nextest run --locked -p tessera-backend --test port_behavior native_facets`

### Common Patterns
Bitset-backed set with per-operation `Availability` and a reason when unavailable.

## Dependencies

### Internal
`tessera-core` (through the crate).

### External
`strum`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
