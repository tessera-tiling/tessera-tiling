# crates/tessera-core/src/commands

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The reducer arms behind `apply_command` in `../commands.rs`. Each file handles one family of `Command` variants against a `&mut Session` and returns effects or a `CoreError`.

## Key Files
| File | Description |
|---|---|
| `layouts.rs` | Layout selection, layout options, custom-layout delegation. |
| `memory.rs` | Layout memory and named presets. |
| `applied.rs` | `Applied` and `Changed`: the effects of a command and the saved parts it changed. |
| `effect.rs` | `Effect`. |
| `forwarded.rs` | `ForwardedCommand` and `runs_in_extension`: the commands a custom layout or an extension runs. |
| `routing.rs` | Output arbitration, command routing, deferred-effect and completion rules. |
| `targets.rs` | Command targets, scope exclusion and frame effects. |
| `focused.rs` | Zoom, scratchpad and saving the focused window's rule. |
| `screens.rs` | Screen targets and focus moves between outputs. |
| `navigation.rs` | Focus and swap: main pane, directions, circular order, history. |
| `session.rs` | Session-wide commands: scope, arrangement, workspace, tiling, toggles. |
| `transfer.rs` | Moving a window to another output or workspace. |
| `windows.rs` | Register, remove, focus, float and pin windows. |
| `tests.rs` | Unit tests over every `Command` variant: which ones run in an extension and how commands treat the room of a full output. |

## For AI Agents

### Working In This Directory
- An error leaves the session unchanged. Commands write intent, never observed state.
- New `Command` variants and `Effect` values are declared in `../commands.rs`; the arm goes in the file of its family.

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_behavior` (`native_commands/`, `model/`).

## Dependencies

### Internal
`crate::model`, `crate::observed`, `crate::layout`, `crate::error`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
