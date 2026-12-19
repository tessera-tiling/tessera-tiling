# crates/tessera-backend-kwin/tests/js

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Node harnesses that run the script this build ships against a fake KWin. Rust tests start them under `node`.

## Key Files
| File | Description |
|---|---|
| `fake_kwin.js` | Plumbing shared by the fake-KWin harnesses |
| `contract.js` | Runs the script for the scenarios `script_contract.rs` sends on stdin |
| `settle.js` | Move and resize answered at once with the frame read back; no script-side settle |
| `observe.js` | Focus, workspace, move-to-workspace and sticky answers |
| `geometry.js` | Per-output `clientArea` reporting |
| `lifecycle.js` | Windows and sessions coming and going |

## For AI Agents

### Working In This Directory
Harnesses test the rendered `package::main_js()`, byte for byte, not `body.js` alone. Node is required.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-kwin --test kwin_behavior`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
