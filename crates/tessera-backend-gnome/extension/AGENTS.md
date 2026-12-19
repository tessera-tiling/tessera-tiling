# crates/tessera-backend-gnome/extension

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The opt-in GNOME Shell extension `tessera-integration@tesseratiling.app`, shipped as ES modules loaded from one directory. It is installed and enabled only by the user (or through the consent flow in `tessera-app`); this crate embeds its bytes for the drift check.

## Key Files
| File | Description |
|---|---|
| `extension.js` | Entry point wiring the modules |
| `transport.js` | Socket, peer admission and rate limits |
| `policy.js` | Limits block generated from `protocol::extension_policy()`; never edit the block by hand |
| `prelude.js` | DTO helpers shared with the KWin script, generated from `tessera_backend_bridge::render_prelude_module()`; never edit the block by hand |
| `mutations.js` | Mutating operations |
| `inspection.js` | Read operations |
| `hotkeys.js` | Global shortcut grabs |
| `indicator.js` | Panel indicator |
| `metadata.json` | Extension metadata |
| `README.md`, `LICENSE` | Integration documentation; license |

## For AI Agents

### Working In This Directory
- Never edit the generated block of `policy.js`; change `protocol::extension_policy()` in `../src/protocol.rs`. The `js_ops` test `the_extension_enforces_the_policy_rust_owns` keeps the two equal.
- Any change here changes the shipped bytes; `../src/integrity.rs` (`SHIPPED_EXTENSION_FILES`) must still list every module.
- No arbitrary JavaScript evaluation, shell commands or filesystem paths over the socket.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --test gnome_behavior --run-ignored only js_` (needs `node`).

## Dependencies

### Internal
Embedded by `../src/integrity.rs`; policy generated from `../src/protocol.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
