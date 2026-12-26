# crates/tessera-app/src/control

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-17 · **Updated:** 2026-12-24

## Purpose
Session side of the daemon control channel. A listener thread (the local control socket, or an extension's) never touches the session (`App`); it queues a `ControlJob`, and the session tick runs it here on the session thread.

## Key Files
| File | Description |
|---|---|
| `../control.rs` | `ControlJob` (the call number, the request, the deadline and the reply) and `PendingOps`, which runs jobs against the live grant check the caller passes and confirms mutations only from observed state. |
| `facts.rs` | The `SessionFacts` the port reads. |
| `pending.rs` | `Pending`: a mutation that waits for an observation, and what confirms it. |
| `replies.rs` | The answers sent back: JSON replies of reads and sync, and the outcome of a mutation with the state view after it. |

## For AI Agents

### Working In This Directory
- An agent mutation runs only with a grant the caller's check still permits; local requests need no grant.
- Keep this neutral of any listener: no policy type, tool table or socket here.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands control_`, `--test licensing`, `--test mcp mcp_bridge::`.

## Dependencies

### Internal
`tessera_control`, `tessera_core`, `tessera_i18n`.

### External
`tokio` (`oneshot`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
