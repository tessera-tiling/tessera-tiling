# crates/tessera-ui-platform-macos/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Shared test module for the autostart tests.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | `FaultyFs`: a `LaunchAgentFs` doing real I/O with injected failures. |

## For AI Agents

### Working In This Directory
- Included as `mod support;` by `tests/launch/launch_agent_autostart.rs`; it is not a test target.

### Testing Requirements
Exercised by `cargo nextest run --locked -p tessera-ui-platform-macos --test launch_agent_autostart`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
