# crates/tessera-pro/features/tests/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `preferences` target: the sections that Pro adds to the core Preferences window.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root |
| `agents.rs` | AI agents page and its state machine |
| `pro.rs` | Pro page: status, key, Deactivate, Remove and links |
| `pro_navigation.rs` | Navigation labels in each language, icons and search rows |
| `pro_routes.rs` | What each kind of access leaves on core pages, navigation and search |
| `pro_tray.rs` | Tray entries that lead to the Pro page |
| `pro_window.rs` | Pro page through the window controller: focus and link answers |
| `profiles.rs` | Profiles page |
| `sync.rs` | Sync page: absent, locked or available |
| `sync_folder.rs` | Folder chooser: the folder changes only after the session confirms |
| `window_sessions.rs` | Window sessions page and its state machine |
| `window_sessions_tray.rs` | The restore submenu in the tray |

## For AI Agents
- `cargo nextest run --locked -p tessera-pro --test preferences`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
