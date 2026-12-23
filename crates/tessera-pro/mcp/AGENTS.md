# tessera-mcp

**Parent context:** `../../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Responsibility

`tessera-mcp` is responsible for the agent-facing side of Tessera: the MCP server, its tool, resource and skill catalogs, the policy gates and the local transport. It implements the embedded Model Context Protocol (`rmcp`) server and the `tessera mcp` stdio bridge. It exposes read-only session resources, bundled agent skills, and 24 tiling/window tools over same-user Unix sockets or Windows session pipes and rate-limited policy gates. It is not responsible for running a window operation: it only submits a `tessera_control::Request` and the daemon runs it.

## Main files

Paths are relative to `crates/tessera-pro/mcp/`.

| File | Responsibility |
|---|---|
| `src/lib.rs` | Crate root, lint gates and public exports. |
| `src/server.rs` | `TesseraServer`, `ServerError` and `SKILLS_EXTENSION_ID`: the rmcp handler. |
| `src/server/render.rs` | Run and audit of tool and resource calls, and the JSON-RPC refusal mapping. |
| `src/server/transport.rs` | Connection transport: frame cap, handshake and idle deadlines. |
| `src/tools.rs`, `src/tools/registry.rs` | `ToolSpec`, `ArgError` and argument tables. The static `REGISTRY` of 24 tools. |
| `src/resources.rs` | `RESOURCES`, `ResourceSpec`, allow-list grants and `redact_titles`. |
| `src/skills.rs`, `skills/` | `Skill`, `Catalog`, `CatalogError`, `SkillsError`, and the bundled `skill://` documents. |
| `src/policy.rs` | `Policy`, `SharedPolicy`, `SharedLimiter` and `tick` over `tessera_core::mcp`. |
| `src/port.rs` | `ControlPort` (how the server reaches the daemon) and `SessionChangeTopic`. The request and answer vocabulary is `tessera-control`. |
| `src/ipc.rs` | Local endpoint bind, `0700` directory, endpoint ownership check and `IpcError` (the peer UID check is `tessera_control::peer`). |
| `src/bridge.rs` | stdio relay: `run`, `run_as`, `Trust`, `BridgeError`. |
| `tests/` | Behaviour tests by topic: `tools_schema`, `server_protocol`, `policy`, `rate_budget`, `mutation_gates`, `resources`, `skills_protocol`, `ipc_security`, `bridge`. `tests/common/mod.rs` holds shared fakes. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Server, tools, resources, skills, policy, port, IPC and bridge (see `src/AGENTS.md`) |
| `skills/` | Bundled `skill://` agent skill documents (see `skills/AGENTS.md`) |
| `tests/` | Behaviour tests by topic (see `tests/AGENTS.md`) |

## Owns

- **Key modules:**
  - `server`: `TesseraServer`, `SKILLS_EXTENSION_ID`, `ServerError`, JSON-RPC tool/resource/skill routing, rate-limit metering, and idle timeouts.
  - `tools`: `ToolSpec`, static `REGISTRY` of 24 tools, closed JSON schemas (`additionalProperties: false`), argument parsing, and `ArgError`.
  - `resources`: `ResourceSpec`, `RESOURCES` (`tessera://session/state`, `tessera://session/rules`, `tessera://config/current`), allow-list grants, and `redact_titles`.
  - `skills`: `Skill`, `SkillFile`, `Catalog`, `CatalogError`, and `SkillsError` serving embedded `skill://` documentation.
  - `policy`: `Policy`, `SharedPolicy`, `SharedLimiter`, and `tick` wrapping `tessera_core::mcp`.
  - `port`: `ControlPort` and `SessionChangeTopic`.
  - `ipc` owns endpoint creation, acceptance and peer checks on Unix and Windows.
  - `bridge`: `run`, `run_as`, `Trust`, and `BridgeError` stdio relay.
- **Invariants:**
  - Enforces `#![deny(unsafe_code)]` and `#![cfg_attr(not(test), deny(clippy::disallowed_methods))]`.
  - The only crate in the workspace allowed to depend on `rmcp`.
  - Depends only on `tessera-core` and `tessera-control` among workspace crates. Never executes window mutations directly. It submits `tessera_control::Request` values over `ControlPort`.
  - Sets `additionalProperties: false` on every tool schema and keeps schemas in lockstep with argument parsers.
  - Never exposes window titles (`WindowView` has no title field, and `resources::redact_titles` replaces `window_titles` and `window-titles` patterns).
  - Verifies Unix socket ownership and peer UID (`SO_PEERCRED` / `getpeereid`) before accepting or relaying traffic.
- **Allowed dependencies:**
  - Workspace: `tessera-core`, `tessera-control`.
  - External: `rmcp`, `serde`, `serde-saphyr`, `serde_json`, `sha2`, `thiserror`, `tokio`, `tracing`.
  - Windows uses a protected single-user pipe, rejects remote clients and checks the owner before sending data. The listener records the client PID for auditing.
  - Target Windows: `windows`.
  - Target Unix: `rustix`.
  - Dev-dependencies: `tempfile`, `tokio` (`test-util`), `tracing-subscriber`.

## Must not

- Depend on `tessera-backend*`, `tessera-config`, `tessera-settings`, `tessera-i18n`, `tessera-ui*`, `tessera-protocol`, `tessera-worker`, `tessera-app`, GUI toolkits, or display-server libraries.
- Name backend outcome types or perform window-manager operations directly.
- Read process environment variables (`std::env::var`, `var_os`, `vars`, `vars_os`, `home_dir`). `tessera-app` reads the environment and passes the runtime directory down.
- Add platform `cfg` attributes outside the local transport seams recorded in this charter (`src/lib.rs` , `src/ipc.rs`, its submodules and `src/bridge.rs`).

## Error model

- **Error types (all derive `thiserror::Error`):**
  - `ServerError` (`src/server.rs`)
  - `BridgeError` (`src/bridge.rs`)
  - `IpcError` (`src/ipc.rs`)
  - `CatalogError`, `SkillsError` (`src/skills.rs`)
  - `ArgError` (`src/tools.rs`)
- **Conversion rules:**
  - Tool and resource refusals map to `tessera_core::mcp::RejectCode` (`tessera_control::reject_text`) and JSON-RPC error `-32000` (`REJECTED`) or `-32602` (`SkillsError`).
  - `tessera-app` converts `ServerError`, `BridgeError`, and `IpcError` into `AppError` at the CLI and daemon boundaries.

## Where new code goes

| Change | Target location |
|---|---|
| MCP tool definition, JSON schema, or argument parser | `crates/tessera-pro/mcp/src/tools.rs` and `crates/tessera-pro/mcp/src/tools/registry.rs` |
| Read-only MCP resource or title redaction rule | `crates/tessera-pro/mcp/src/resources.rs` |
| Bundled agent skill (`skill://`) or frontmatter check | `crates/tessera-pro/mcp/src/skills.rs` and `crates/tessera-pro/mcp/skills/` |
| JSON-RPC handler, audit log, or idle timeout | `crates/tessera-pro/mcp/src/server.rs` |
| Local endpoint bind, permissions, or endpoint check | `crates/tessera-pro/mcp/src/ipc.rs` and `crates/tessera-pro/mcp/src/bridge.rs` |
| Control request, answer, session view, mutation confirmation or peer UID check | `crates/tessera-control/` |
| Pure `Mode`, `ToolClass`, `TokenBucket`, or `RejectCode` rule | `crates/tessera-core/src/mcp.rs` |
| Daemon job queue and backend session wiring | `crates/tessera-app/src/control.rs` and `crates/tessera-pro/features/src/mcp/listener.rs` |

## Testing and focal command

- Write behavioural tests in `crates/tessera-pro/mcp/tests/` using in-memory duplex streams, fake `ControlPort` implementations, and temporary socket directories to verify tool dispatch, schema-parser parity, policy admission, rate budgets, title redaction, and peer UID rejection.
- Never write tests that parse `Cargo.toml` text, grep Markdown documentation, or make external network calls.
- **Focal command:** `cargo nextest run --locked -p tessera-mcp` (or `cargo nextest run --locked -p tessera-mcp --test <target>`).

## Known deviations

- `ipc.rs` still holds a `OnceLock` global (`RUNTIME_DIR`) via `install_runtime_dir` and `default_runtime_dir` instead of taking the runtime path only as a parameter.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
