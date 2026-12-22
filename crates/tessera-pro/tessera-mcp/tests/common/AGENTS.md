# crates/tessera-pro/tessera-mcp/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Shared wire harness for the MCP test binaries: raw JSON-RPC lines over an in-memory duplex, and shared fakes. Not a test target.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | The harness; carries `#![allow(dead_code)]` because each test binary uses a different subset. |

## For AI Agents

### Working In This Directory
Include it with `mod common;` from a top-level test file. Keep helpers generic; topic-specific fixtures stay in their test file.

### Testing Requirements
Exercised by any target that declares `mod common;` (for example `cargo nextest run --locked -p tessera-mcp --test server_protocol`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
