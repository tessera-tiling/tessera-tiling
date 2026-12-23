# crates/tessera-app/tests/licensing

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The Pro licence gate, context profiles and local sync state. Target `licensing`; `main.rs` declares the modules.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root. |
| `context_profile_port.rs` | The core build has no context-profile follower, so the base configuration stays in force. |
| `control_profiles.rs` | The control port reads the profiles and sets or clears the explicit choice. |
| `license_gate.rs` | Reads `src/` as text to find call sites that change the session without asking the licence port. |
| `profile_saves.rs` | A save during a profile never writes a value that the profile projected. |
| `profiles_pro_gate.rs` | Context profiles follow only with Pro; without it the base configuration is in effect. |
| `sync_folder_choice.rs` | The sync folder must be an existing absolute directory outside the configuration and state folders. |
| `sync_older_version.rs` | A setting missing from an older snapshot is not treated as a removal. |
| `sync_state.rs` | The local sync state under `<state>/sync/`: settings, machine id and the `base/` and `conflicts/` folders. |
| `wiring_profiles.rs` | A profile switch projects its values once; the file keeps only the values of the user. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test licensing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
