# tessera-control

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-17 · **Updated:** 2026-12-23

## Responsibility

`tessera-control` is the contract between a client of the daemon's control and the daemon: the `tessera` CLI on the control socket, and an extension's agent server. It holds the request and answer vocabulary (`Request`, `Response`), the title-free session views, what a mutation owes before and after it runs (`required_operation`, `Expectation`), the read answers served from session facts (`read_response`), and the peer check of a user-only local socket. Only plain data crosses: nothing here is `Rc` or `RefCell`, and nothing runs a window operation.

## Main files

Paths are relative to `crates/tessera-control/`.

| File | Responsibility |
|---|---|
| `src/lib.rs` | `Request`, `Response`, the reconciliation answer, `CONFIRM_DEADLINE`, `MAX_MUTATE_BATCH`, `reject_text`, `SessionFacts` and `read_response`. |
| `Cargo.toml` | Manifest; `rustix` is a Unix-only dependency, `libc` only off Linux and Android. |
| `src/arrangement.rs` | `ArrangementSnapshot`: what one agent action changed in the arrangement, and its undo. |
| `src/confirm.rs` | `EffectNeed`, `required_operation` (the backend operation a mutation needs) and `Expectation` (the observation that confirms it). |
| `src/view.rs` | `StateView`, `WindowView` (no title field), `PresetView`, `Frame`, `RulesView`, `FloatingRuleView` and `TitlePatterns`, which serializes only as `REDACTED`. |
| `src/peer.rs` | `verify_peer`, `verify_peer_as` and `PeerError` (Unix only). |
| `tests/` | `port_contract` (wire shapes of the views) and `peer` (same-uid acceptance, foreign-uid refusal). |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | The contract (see `src/AGENTS.md`) |
| `tests/` | View wire shapes and the peer check (see `tests/AGENTS.md`) |

## Owns

- **Invariants:**
  - `#![deny(unsafe_code)]` with one audited exception: `peer::peer_credentials` off Linux/Android (`getpeereid`). `clippy::disallowed_methods` is denied outside tests.
  - No view has a window title field; title patterns serialize only as `REDACTED`.
  - A mutation counts as applied only when its `Expectation` is observed.
- **Allowed dependencies:**
  - Workspace: `tessera-core`.
  - External: `serde`, `serde_json`, `thiserror`.
  - Target Unix: `rustix`, `libc` (off Linux/Android).
- **Platform `cfg`:** `src/lib.rs` declares `peer` under `#[cfg(unix)]`, and `src/peer.rs` picks `SO_PEERCRED` (Linux/Android) or `getpeereid` (macOS and the BSDs). The peer check is the mechanism of a Unix domain socket and has no meaning elsewhere; the off-Unix control channel authenticates with a token in `tessera-app`'s `platform` instead.

## Must not

- Depend on any `tessera-*` crate except `tessera-core`, or on an async runtime, a GUI toolkit or a display-server library.
- Run a window operation, hold daemon state or open a socket: callers own the transport.
- Read the process environment.
- Add a title field to any view.

## Error model

- `PeerError` (`src/peer.rs`, `thiserror`): `CredentialsUnavailable`, `Foreign { peer, owner }`. `tessera-app` logs it and drops the connection.

## Used by

`tessera-app` (control socket, daemon job queue, CLIs), `tessera-app-test-support` and the Pro extension.

## Testing

`cargo nextest run --locked -p tessera-control`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
