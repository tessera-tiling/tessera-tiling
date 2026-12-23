# crates/tessera-pro/protocol/tests/wire

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Wire contract tests of `tessera-protocol`, one test per (type, rule), grouped by subject. Module of the `protocol` target.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Declares the subject modules and holds shared helpers. |
| `request.rs` | `Frame` and the `LayoutRequest` envelope. |
| `response.rs` | `LayoutResponse`, `LayoutProblem`, `LayoutErrorCode`, `JsFrame`, `UnconstrainedDimension`. |
| `change.rs` | `LayoutChange` (wire and JavaScript bridge forms) and `LayoutOperation`. |
| `identity.rs` | `ApplicationIdentity`, `WindowRole`, `Rotation`, `CoordinateSpace`, `JsWindow`. |

## For AI Agents

### Working In This Directory
Test `deny_unknown_fields` rejection, missing required fields and round-trips with a rule behind each; do not assert the number in `PROTOCOL_VERSION` or restate serde derives.

### Testing Requirements
`cargo nextest run --locked -p tessera-protocol --test protocol wire`.

### Common Patterns
`serde_json::json!` payloads decoded into the DTO under test.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
