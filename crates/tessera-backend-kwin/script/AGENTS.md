# crates/tessera-backend-kwin/script

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The logic of the opt-in KWin script. `body.js` is not installable on its own: `src/package.rs` renders the shipped `main.js` as a constants block generated from `src/protocol.rs`, the DTO helpers shared with the GNOME extension (`tessera_backend_bridge::SCRIPT_PRELUDE`), then this file.

## Key Files
| File | Description |
|---|---|
| `body.js` | Observation, mutations and the long poll against the daemon's D-Bus service (`Hello`, `Poll`, `Push`) |
| `README.md` | Invariants of the integration: opt-in, versioned protocol, closed operation set, peer authentication, threat model, clean uninstall |
| `LICENSE` | GNU GPL v2 text |

## For AI Agents

### Working In This Directory
- Never type a wire constant (version, plugin id, bus name, denial reason, operation list) into `body.js`; add it to `../src/package.rs`.
- The operation set is closed; no arbitrary JavaScript evaluation, shell commands or filesystem paths.
- The script is only ever installed by user consent through `tessera-app`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-kwin --test kwin_behavior` (needs `node`).

## Dependencies

### Internal
Rendered by `../src/package.rs` from `../src/protocol.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
