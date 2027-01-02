# crates/tessera-backend-kwin/src/service

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the D-Bus endpoint declared in `../service.rs`.

## Key Files
| File | Description |
|---|---|
| `interface.rs` | The `app.tesseratiling.Tessera.KWin1` D-Bus interface that the KWin script calls. |
| `peer.rs` | Checks who sent a call and whether the compositor owns the bus name, and builds the refusals. |
| `state.rs` | The open sessions, the shared wake pipe and the session close. |

## For AI Agents

### Working In This Directory
Admit a call only from a peer proven to own `org.kde.KWin`. Answer every failure in band with `KWinReply::Refused`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-kwin --lib --test contract --test conformance_contract --test kwin_behavior` (private session bus).

## Manual Notes
