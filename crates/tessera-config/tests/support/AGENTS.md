# crates/tessera-config/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Shared fixtures for the `tessera-config` integration tests, including self-cleaning temporary directories.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | The fixtures; included by test targets with `mod support;`. Not a test target itself (no `main.rs`). |

## For AI Agents

### Working In This Directory
Keep helpers generic across topics; topic-specific helpers stay in their topic directory.

### Testing Requirements
Exercised by every target: `cargo nextest run --locked -p tessera-config`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
