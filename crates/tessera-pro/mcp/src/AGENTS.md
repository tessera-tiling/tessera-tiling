# crates/tessera-pro/mcp/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Source of the embedded MCP server: the `rmcp` handler, the static tool registry, read-only resources, bundled skills, the policy gates, the `ControlPort` the server reaches the daemon through, the local endpoint helpers (Unix socket, Windows pipe) and the stdio bridge.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Crate root, lint gates, public exports. |
| `server.rs` | `TesseraServer`, `ServerError`, `SKILLS_EXTENSION_ID`: the rmcp handler. |
| `tools.rs` | `ToolSpec`, `ArgError`, argument parsing. |
| `resources.rs` | `RESOURCES`, `ResourceSpec`, allow-list grants, `redact_titles`. |
| `skills.rs` | `Skill`, `Catalog`, `CatalogError`, `SkillsError`; embeds `../skills/` with `include_bytes!`. |
| `policy.rs` | `Policy`, `SharedPolicy`, `SharedLimiter`, `tick` over `tessera_core::mcp`. |
| `port.rs` | `ControlPort` and `SessionChangeTopic`; the request vocabulary is `tessera-control`. |
| `ipc.rs` | Unix socket bind, `0700` directory, endpoint check, `IpcError`. |
| `bridge.rs` | stdio-to-socket relay: `run`, `run_as`, `Trust`, `BridgeError`. |
| `server/render.rs` | Runs tool and resource calls, turns port responses into MCP results and errors (JSON-RPC refusal mapping), and writes the audit line of each call. |
| `server/transport.rs` | Connection transport: frame cap, handshake and idle deadlines, and the loop that serves one peer. |
| `agent_log.rs` | Display data of the agents for this session only; the names are self-reported |

## Subdirectories
| Directory | Purpose |
|---|---|
| `server/` | Submodules of `server.rs`: running and auditing calls, and the per-connection transport |
| `tools/` | The static tool registry (see `tools/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Platform `cfg` only in `lib.rs`, `ipc.rs`, its submodules and `bridge.rs` (the local transport seams); `bridge` is `#[cfg(any(unix, windows))]` and `ipc` is not gated.
- Never perform a window operation here: submit a `tessera_control::Request` over `ControlPort`.
- Never expose a window title; `WindowView` has no title field.
- No `std::env` reads; the runtime directory is passed in.
- Pure mode, token bucket and reject-code rules belong in `tessera-core` (`mcp.rs`).
- `server/`: Refusals map to `tessera_core::mcp::RejectCode` through `tessera_control::reject_text`. Every call leaves an audit event. Tests: `cargo nextest run --locked -p tessera-mcp --test mcp_behavior server_protocol:: audit:: session_limits:: policy::`.

### Testing Requirements
`cargo nextest run --locked -p tessera-mcp` (tests are in `../tests/`).

### Common Patterns
Errors are `thiserror` enums per module (`ServerError`, `BridgeError`, `IpcError`, `CatalogError`, `SkillsError`, `ArgError`). Modules start with `//!` docs.

## Dependencies

### Internal
`tessera-core`, `tessera-control`.

### External
`rmcp`, `serde`, `serde-saphyr`, `serde_json`, `sha2`, `thiserror`, `tokio`, `tracing`; on Unix `rustix`; on Windows `windows`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
