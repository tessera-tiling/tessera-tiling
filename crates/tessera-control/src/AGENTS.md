# crates/tessera-control/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-17

## Purpose
The control contract: requests and answers, what a mutation owes the client, the wire shapes of read answers, and the peer check of a local socket.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `Request`, `Response`, `SessionFacts`, `read_response`, `reject_text`, `CONFIRM_DEADLINE`, `MAX_MUTATE_BATCH`. |
| `arrangement.rs` | `ArrangementSnapshot`: what one agent action changed, and its undo. |
| `confirm.rs` | `required_operation` (the backend operation the pre-check refuses without) and `Expectation` (the observation that confirms a pending mutation). |
| `view.rs` | `WindowView` (no title field) and `TitlePatterns`, which can only serialize as `REDACTED` entries. |
| `peer.rs` | `verify_peer`, `verify_peer_as`, `PeerError` (`#[cfg(unix)]`). |

## For AI Agents

### Working In This Directory
A mutation counts as applied only when the resulting state is observed; add its confirmation to `Expectation`. Do not add a title field to any view.

### Testing Requirements
`cargo nextest run --locked -p tessera-control`.

### Common Patterns
Serializable view structs with explicit redaction types.

## Dependencies

### Internal
`tessera-core` (`layout::WindowId`, `model`, `conciliation`, `mcp`).

### External
`serde`, `serde_json`, `thiserror`; on Unix `rustix`, and `libc` off Linux/Android.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
