# crates/tessera-backend-x11/src/hotkeys

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the shortcut facet declared in `../hotkeys.rs`.

## Key Files
| File | Description |
|---|---|
| `inventory.rs` | Reads the XFCE shortcut inventory with `xfconf-query`, bounded by a deadline. |
| `keymap.rs` | The server keymap and the lock-modifier masks that every passive grab repeats. |
| `worker.rs` | The thread that answers shortcut queries off the session loop. |

## For AI Agents

### Working In This Directory
A grab never takes an XFCE chord: the inventory names it, and when the inventory cannot be read the X server refuses the chord that another client holds. Do not block the session loop on `xfconf-query`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib --test src_units`

## Manual Notes
