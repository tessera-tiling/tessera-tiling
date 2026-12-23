# crates/tessera-backend-gnome/tests/src_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Public-API tests of the protocol and of shortcut registration, with no Shell session.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Module list |
| `hotkey_registration.rs` | The registration plan, collisions, refusals and keysyms of every accepted key |
| `protocol.rs` | `GnomeCommand` kinds and the frame that carries the session token |

## For AI Agents

### Working In This Directory
Add a module in `main.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --test src_units`.

## Dependencies

### Internal
`tessera-backend-gnome`, `tessera-backend`, `tessera-backend-bridge`, `tessera-core`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
