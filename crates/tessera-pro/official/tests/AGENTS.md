# crates/tessera-pro/official/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Tests of the official programs.

## Key Files
| File | Description |
|---|---|
| `official_cli.rs` | The official program keeps the core command line and carries the Pro licence and custom-layout commands. |
| `smoke_mcp.rs` | Live X11 target for the MCP server; its module is `smoke_mcp/mcp_xvfb_smoke.rs`, which checks that without a Pro licence no MCP is served. |

## For AI Agents

### Working In This Directory
`smoke_mcp` runs only inside the `x11` live session.

### Testing Requirements
`cargo nextest run --locked -p tessera-official --test official_cli`; `--test smoke_mcp --run-ignored only` inside the `x11` live session.

## Manual Notes
