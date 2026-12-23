# crates/tessera-app/tests/lifecycle

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Configuration, platform directories, startup, observation hardening and errors. Target `lifecycle`; `main.rs` declares the modules.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root. |
| `config.rs, observe_hardening.rs, platform_dirs.rs` | Module files for the directories of the same name. |
| `error_app_error.rs` | Backend errors carry the expected operation and diagnostic ids. |
| `error_reason_text.rs` | Typed error reasons render with their values in `en` and `pt-BR`. |
| `fullscreen_listed_live.rs` | A full-screen window is listed as "Full screen" on KWin, Mutter and Windows. |
| `launcher_contract.rs` | The `Launcher` contract on the fake and on the unsupported launcher. |
| `platform_macos.rs` | The macOS launch agent status is reported as a translated line. |
| `platform_trust.rs` | Privilege elevation checks, file and symlink verification, and unknown saved ids that fail closed. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `config/` | See `config/AGENTS.md`. |
| `observe_hardening/` | See `observe_hardening/AGENTS.md`. |
| `platform_dirs/` | See `platform_dirs/AGENTS.md`. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test lifecycle`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
