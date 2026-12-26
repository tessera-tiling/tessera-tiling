# crates/tessera-pro/features/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The Pro sections of the Preferences window. A page decides its content and order; a peer only draws the nodes. `../preferences.rs` declares the modules.

## Key Files
| File | Description |
|---|---|
| `agents.rs`, `agents_pane.rs`, `agents_state.rs` | AI agents page: its rows, the connect command and texts, and its state machine |
| `pro.rs`, `pro_state.rs` | Pro page: licence panel and key management, and its state machine |
| `profiles.rs`, `profiles_pane.rs`, `profiles_state.rs` | Profiles page: rows, the profile data from the session, and what each input asks for |
| `sync.rs`, `sync_pane.rs`, `sync_state.rs` | Sync page: folder, status and conflicts, the data and changes, and its state machine |
| `window_sessions.rs`, `window_sessions_pane.rs`, `window_sessions_state.rs` | Window sessions page: saved sessions and last report, the data and changes, and its state machine |
| `window_sessions_tray.rs` | The tray submenu that restores a saved window session |
| `pages.rs` | The state of the Pro pages that the session fills, and the changes they send back |
| `agents/activity.rs` | The current arrangement and the recent calls of an agent |
| `agents/connect.rs` | The sheet that connects a client |
| `agents/subjects.rs` | The permission rows |
| `agents_pane/guide.rs` | Instructions for the client that starts the bridge |
| `profile_editor.rs` | The window that edits one profile |
| `sync/lists.rs` | The settings that travel and those that stay on this computer |
| `sync/value.rs` | How a conflict shows its two values |

## For AI Agents
- Keep decisions here, not in a UI library. Folder I/O, the clock and the licence stay in the session.
- `cargo nextest run --locked -p tessera-pro --test preferences`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
