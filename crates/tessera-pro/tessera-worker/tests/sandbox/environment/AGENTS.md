# crates/tessera-pro/tessera-worker/tests/sandbox/environment

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Submodules of `../environment.rs` proving the sidecar never inherits the daemon's environment.

## Key Files
| File | Description |
|---|---|
| `command.rs` | `worker_command` hands the sidecar only `PATH` on every Unix platform; runs `env` through the production builder (`#![cfg(unix)]`). |
| `daemon.rs` | A child process re-executes the test binary and proves the sidecar does not see the daemon's variables. |

## For AI Agents

### Working In This Directory
Tests set environment on the child they spawn only; never mutate this process's environment.

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --test sandbox environment`.

### Common Patterns
Spawn a child with chosen variables, then inspect what the sidecar sees.

## Dependencies

### Internal
`tessera_worker::worker_command`.

### External
`std` process APIs.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
