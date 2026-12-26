# crates/tessera-pro/mcp/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Behaviour tests of the MCP server, one module per topic file of the single test binary `mcp_behavior`. They use in-memory duplex streams, fake `ControlPort` implementations and temporary socket directories.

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
| `audit.rs` | The audit event of every call (`tracing` caches callsite interest for the whole process, so this test needs the separate process that Nextest gives each test). |
| `ipc_security.rs`, `bridge.rs` | Unix socket permissions and endpoint checks; stdio bridge and its peer UID rejection (gated with `#[cfg(unix)]` in `mcp_behavior.rs`; `ipc_windows.rs` covers the Windows pipes). |
| `mcp_behavior.rs` | Root of the test binary; declares `common` and every topic module. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `common/` | Shared wire harness for the MCP test binaries: raw JSON-RPC lines over an in-memory duplex, and shared fakes |

## For AI Agents

### Working In This Directory
- A new test goes into the file of its topic. A new file must be declared in `mcp_behavior.rs` with `#[path]`, or it is not compiled; shared helpers go in `common/mod.rs`.
- No external network calls, no tests that parse `Cargo.toml` or grep Markdown.
- `common/`: `mcp_behavior.rs` declares it once with `mod common;`. Keep helpers generic; topic-specific fixtures stay in their test file.

### Testing Requirements
`cargo nextest run --locked -p tessera-mcp --test mcp_behavior`.

### Common Patterns
`common` helpers plus raw JSON-RPC lines over a duplex; fake `ControlPort`.

## Dependencies

### Internal
`tessera-mcp`, `tessera-control`, `tessera-core`.

### External
`serde_json`, `tempfile`, `tokio` (`test-util`), `tracing-subscriber`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
