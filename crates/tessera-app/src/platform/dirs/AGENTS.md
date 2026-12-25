# crates/tessera-app/src/platform/dirs

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Per-user directories of the running platform: `etcetera`'s native base strategy plus the rules it lacks (app folder, macOS configuration and runtime folder under Application Support, log folder, system configuration directories). The one reader of the directory environment.

## Key Files
| File | Description |
|---|---|
| `../dirs.rs` | `BaseDirs`, `PlatformDirs` (including `sync_state_dir`, `Unsupported("state")` where the platform has no state folder), `PlatformDirError`, `dirs()`, `use_session_folders()`. |
| `legacy.rs` | `migrate_config_dir` and `ConfigMigration`: moves legacy configuration entries under a lock; never empties a folder behind a link. |
| `windows.rs` | Windows configuration-path policy: explicit `XDG_CONFIG_HOME`, then legacy `~/.config` file, then `%APPDATA%`. |

## For AI Agents

### Working In This Directory
- Other code takes directories from `platform::dirs()`; never call `home_dir` or read XDG variables elsewhere.
- Decisions are made from values so tests do not need the real environment.
- `dirs()` is an error until the process calls `use_session_folders()`: the entry of the shipped executables does, a test program does not. A test that needs folders runs its body in a child with its own home (`tessera_app_test_support::test_env::{is_rerun, rerun_with_env}`), and gives a started executable one with `own_home`. Only a live test in a disposable session calls `use_session_folders()` itself.
- The Pro executables call `use_session_folders()` as their first line, because they build `tessera_pro::extensions()` before `entry::run`. A `dirs().ok()` that runs before it reads as "no folder", so a stored licence would read as absent.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test lifecycle platform_dirs::`; `cargo nextest run --locked -p tessera-app --test windows_and_platform` (`xdg_config_path`).

## Dependencies

### Internal
`tessera_ui`, `crate::error`.

### External
`etcetera`, `tempfile`, `windows` (Windows only).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
