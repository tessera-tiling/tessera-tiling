# crates/tessera-pro/mcp/src/tools

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The static tool table (`REGISTRY`) and the argument tables each entry declares: one source for every closed schema and for the parser's unknown/missing-key checks.

## Key Files
| File | Description |
|---|---|
| `registry.rs` | `REGISTRY` (a slice of `ToolSpec`) and the argument tables. |

## For AI Agents

### Working In This Directory
- Every schema is closed (`additionalProperties: false`); keep schema and parser in lockstep through the shared argument tables.
- A new `tessera_core` `Command` must be reachable through a tool or excluded on purpose, or `tests/command_parity.rs` fails the build.
- Update the array length of `REGISTRY` when adding a tool.

### Testing Requirements
`cargo nextest run --locked -p tessera-mcp --test mcp_behavior tools_schema:: command_parity::`.

### Common Patterns
Entries are `ToolSpec` values in one static array.

## Dependencies

### Internal
`../tools.rs` (`ToolSpec`, `ArgError`), `tessera-core`.

### External
`serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
