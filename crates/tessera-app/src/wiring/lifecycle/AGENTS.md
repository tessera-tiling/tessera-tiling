# crates/tessera-app/src/wiring/lifecycle

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
App lifecycle split by concern: reading the session and its cached autostart state, and the commands, saves and reloads that change the session after load.

## Key Files
| File | Description |
|---|---|
| `accessors.rs` | Reading the session, and the autostart state it caches. |
| `commands.rs` | Commands and saves; reading the file again is in `reload.rs`. |
| `project.rs` | The projection of the configuration onto the session. |
| `commands/tests/` | Unit tests of the save and projection paths (see `commands/tests/AGENTS.md`). |
| `backend.rs` | Choosing the backend at load and reopening it after a failure. |
| `tests.rs` | Unit tests. |

## For AI Agents

### Working In This Directory
Configuration loading and persistence rules live in `tessera-config` and `tessera-settings`; this directory only calls them.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::lifecycle`; `cargo nextest run --locked -p tessera-app --test commands commands_dispatch::`.

## Dependencies

### Internal
`tessera_backend`, `tessera_core`, `tessera_i18n`, `tessera_settings`, `tessera_ui`, `super`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
