# crates/tessera-ui-windows/src/preferences/window/component

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Parts of the Windows-only window component in `../component.rs`.

## Key Files
| File | Description |
|---|---|
| `alerts.rs` | Regions that draw nothing and speak the failure bands, the answer of a retry and the status of the search |
| `chrome.rs` | Navigation shell, search box and page frame |
| `keyed_reader.rs` | Tests: the live window under real keys, read through UI Automation |
| `messages.rs` | Turns reactor messages, external asks and recorder keys into neutral core inputs |
| `shell_chord.rs` | Low-level hook that takes Win+arrow while a recorder listens, so the shell does not snap the window |
| `window_keys.rs` | The keys that the window takes before the control with the keyboard: undo, the search and the order keys while a moved row waits for the keyboard |
| `welcome.rs` | The Welcome view |
| `notices.rs` | Speaks refusals and toasts to a screen reader |
| `search_box.rs` | The search box over the navigation, with the hint of its shortcut and the message of a search without results |
| `chrome/sidebar.rs` | One-line measurements for the open navigation pane |

## For AI Agents
- The hook can run on another thread than the one that installed it.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
