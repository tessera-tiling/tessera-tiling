# crates/tessera-pro/tessera-mcp/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Behaviour tests of the MCP server, one test binary per topic file. They use in-memory duplex streams, fake `ControlPort` implementations and temporary socket directories.

## Key Files
| File | Description |
|---|---|
| `tools_schema.rs` | Tool registry: schemas, argument parsing, core-bound constants. |
| `command_parity.rs` | Every core `Command` is reachable through a tool or excluded on purpose (no wildcard `match`). |
| `server_protocol.rs` | Wire-level JSON-RPC over an in-memory duplex. |
| `policy.rs`, `rate_budget.rs`, `probe_metering.rs`, `session_limits.rs` | Policy ordering, listener-wide rate ceiling, token spent per `tools/call`, connection-slot limits. |
| `mutation_gates.rs` | Gate behaviours a happy-path test cannot distinguish from a weaker gate. |
| `resources.rs`, `resource_policy.rs`, `resource_busy.rs`, `list_outputs.rs` | Resource listing, redaction, allow-list and rate limits, typed `busy` refusal, `list_outputs`. |
| `skills_protocol.rs` | The skills extension, catalog and transport. |
| `audit.rs` | The audit event of every call (own binary because `tracing` caches callsite interest). |
| `ipc_security.rs`, `bridge.rs` | Unix socket permissions and endpoint checks; stdio bridge and its peer UID rejection (`#![cfg(unix)]`). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `common/` | Shared wire harness (see `common/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- A new test is a new top-level `tests/<topic>.rs` file; shared helpers go in `common/mod.rs` and are included with `mod common;`.
- No external network calls, no tests that parse `Cargo.toml` or grep Markdown.

### Testing Requirements
`cargo nextest run --locked -p tessera-mcp`, or `cargo nextest run --locked -p tessera-mcp --test <target>` with a file name above.

### Common Patterns
`mod common;` plus raw JSON-RPC lines over a duplex; fake `ControlPort`.

## Dependencies

### Internal
`tessera-mcp`, `tessera-control`, `tessera-core`.

### External
`serde_json`, `tempfile`, `tokio` (`test-util`), `tracing-subscriber`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
