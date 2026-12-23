# crates/tessera-pro/mcp/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Shared wire harness for the MCP test binaries: raw JSON-RPC lines over an in-memory duplex, and shared fakes. Not a test target.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | The harness; carries `#![allow(dead_code)]` because each test binary uses a different subset. |
| `sample_arguments.rs` | `sample_arguments(tool)`: valid arguments for each tool of the registry. The tests of `tessera-pro` read it too. |

## For AI Agents

### Working In This Directory
`mcp_behavior.rs` declares it once with `mod common;`. Keep helpers generic; topic-specific fixtures stay in their test file.

### Testing Requirements
Exercised by the `mcp_behavior` target (for example `cargo nextest run --locked -p tessera-mcp --test mcp_behavior`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
