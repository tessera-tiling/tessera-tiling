# crates/tessera-ui-platform-macos/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Host-side integration tests of the LaunchAgent autostart. Targets are declared in `Cargo.toml` with paths under `tests/launch/` and `tests/src_units/`; `support/` is a shared module.


## Subdirectories
| Directory | Purpose |
|---|---|
| `launch/` | The three launch test targets (see `launch/AGENTS.md`) |
| `src_units/` | Unit tests split out of `src/` (see `src_units/AGENTS.md`) |
| `support/` | `FaultyFs` shared module (see `support/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Tests drive faulty or temporary file systems and a fake `launchctl`; they never touch the owner's `~/Library/LaunchAgents`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-macos`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
