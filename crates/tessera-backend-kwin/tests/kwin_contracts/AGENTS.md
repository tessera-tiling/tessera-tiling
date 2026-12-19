# crates/tessera-backend-kwin/tests/kwin_contracts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Contract tests of the KWin script IPC over a real D-Bus where the daemon serves the interface and a test plays the script. `../contract.rs` is the root of the `contract` target.

## Key Files
| File | Description |
|---|---|
| `../contract.rs` | Target root declaring the modules  |
| `handshake.rs` | Hello handshake, owner verification, session ownership |
| `probe.rs` | Probe and facet gating over announced script operations |
| `snapshot.rs`, `events.rs` | Snapshot paging, invalidation, cache; event ordering, gating, backlog |
| `geometry.rs`, `operations.rs`, `hotkeys.rs` | Output geometry; applied/refused/unconfirmed decoding; global shortcuts |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-kwin --test contract` inside a private D-Bus session.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
