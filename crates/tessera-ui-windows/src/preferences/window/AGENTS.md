# crates/tessera-ui-windows/src/preferences/window

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of `../window.rs`, the controller-driven coordinator of the Preferences window.

## Key Files
| File | Description |
|---|---|
| `change_port.rs` | `WinUiChangePort`: non-blocking cross-thread changes and the session snapshot |
| `component.rs` | The `windows-reactor` window component (Windows only) |
| `confirm.rs` | `ConfirmDialog`: the modal dialog of a core question (Windows only) |
| `host.rs` | Window host, page renderer and the platform seam |
| `owner.rs` | The window owner across threads and the picker that asks it for a window |
| `reads.rs` | What the window reads from the coordinator: model, section, search and trees |
| `recorder.rs` | Chord capture of the active shortcut recorder |
| `remote.rs` | Events and asks from other threads to the running window (Windows only) |
| `reorder.rs` | Turns a drag in a native list into the move the core takes |

## Subdirectories
| Directory | Purpose |
|---|---|
| `component/` | Chrome, messages and shell chord hook (see `component/AGENTS.md`) |

## For AI Agents
- Decisions stay in the core.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
