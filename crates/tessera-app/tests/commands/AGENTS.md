# crates/tessera-app/tests/commands

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Commands, focus, window rules and the session's response to its own operations. Target `commands`; `main.rs` declares the modules.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root. |
| `commands_and_focus.rs, commands_dispatch.rs, minimize_effect.rs, window_decorations.rs, window_pick.rs` | Module files for the directories of the same name. |
| `agent_undo.rs` | The undo of an agent action restores what it changed, on the workspace and monitor where it changed it. |
| `control_jobs.rs` | A control job is checked against the live grants when the session runs it. |
| `control_sessions.rs` | The control port saves, lists, restores, renames and deletes window sessions. |
| `events_native_drop.rs` | When the session handles a window drop, with and without native tiling. |
| `every_shortcut.rs` | Every action that a chord can carry does something the user can notice. |
| `extensions.rs` | What build extensions change: commands, gate, services and subcommands. |
| `reload_projection.rs` | A reload projects the re-read file onto the session; an unreadable file leaves the running configuration. |
| `runtime_hud_controller.rs` | Logging of a rejected language override and of report delivery in the HUD controller. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `commands_and_focus/` | See `commands_and_focus/AGENTS.md`. |
| `commands_dispatch/` | See `commands_dispatch/AGENTS.md`. |
| `minimize_effect/` | See `minimize_effect/AGENTS.md`. |
| `window_decorations/` | See `window_decorations/AGENTS.md`. |
| `window_pick/` | See `window_pick/AGENTS.md`. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
