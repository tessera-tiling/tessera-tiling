# crates/tessera-backend-gnome/tests/js

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Node harnesses that load the shipped `extension.js` unmodified against fake `gi` and Shell objects. Rust tests (`js_*.rs`) run them under `node`.

## Key Files
| File | Description |
|---|---|
| `fake_gi.mjs` | Fakes shared by all harnesses |
| `ops_auth.mjs`, `ops_socket.mjs` | Admission and listener limits |
| `ops_events.mjs`, `ops_geometry.mjs`, `ops_output.mjs`, `ops_state.mjs`, `ops_move_resize.mjs` | Events, snapshot and inspection, output, operation answers, `move_resize_window` |
| `hotkeys.mjs`, `indicator.mjs`, `session.mjs` | Shortcuts, panel indicator, session |

## For AI Agents

### Working In This Directory
Harnesses exercise the real shipped files; do not stub the extension. Node is required.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --test gnome_behavior --run-ignored only js_`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
