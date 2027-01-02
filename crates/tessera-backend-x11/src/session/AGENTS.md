# crates/tessera-backend-x11/src/session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Parts of `Xfwm4Session` declared in `../session.rs`.

## Key Files
| File | Description |
|---|---|
| `driver.rs` | The session driver: the tick, the inventory and the facets it serves. |
| `drain.rs` | Folds one drain of the X11 event queue into semantic events. |
| `inventory.rs` | The managed-client inventory and the root reads of a tick. |
| `mouse_focus.rs` | Focus follows the mouse: known deviation, the rule belongs in `tessera-backend` (see the crate charter). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `drain/` | `drag.rs`: the mouse drag of a window; `retention.rs`: the events that a drain hands over or keeps for the next one |

## For AI Agents

### Working In This Directory
Scripted-server tests of this code are in `../../tests/src_units/`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib --test src_units`

## Manual Notes
