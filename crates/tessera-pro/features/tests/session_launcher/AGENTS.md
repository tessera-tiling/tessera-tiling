# crates/tessera-pro/features/tests/session_launcher

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `session_launcher` target: the launchers that start missing applications in a window-session restore.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root with platform gates |
| `linux.rs` | Desktop-entry launcher over temporary XDG data folders |
| `macos.rs` | Bundle launcher through an injected process runner |
| `agent_live.rs` | Ignored live conversation of an agent through the stdio bridge; `../smoke_macos_live_restore.rs` runs it on macOS with `TESSERA_AGENT_LIVE` |
| `desk_live.rs` | macOS live cases over two windows of the test: first start, reorganize, another program, custom layout, profile; `../smoke_macos_live_restore.rs` runs the one that `TESSERA_DESK_LIVE` names |
| `desktop_parts.rs` | The check that a saved session holds no panel, dock or desktop |
| `windows_restore_live.rs` | Ignored live restore of an open window on Windows, where nothing is launched |
| `working_set.rs` | Ignored live test of a working set: a shortcut opens it, cancels it and names a missing application |
| `working_set_linux.rs`, `working_set_windows.rs` | Its windows and its key presses on each system |
| `window_sessions_live.rs` | Ignored live restore; `../smoke_macos_live_restore.rs` uses the same scenario on macOS |

## For AI Agents
- `cargo nextest run --locked -p tessera-pro --test session_launcher`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
