# crates/tessera-ui-platform-macos/tests/launch

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test targets of the LaunchAgent autostart and service, each declared in `Cargo.toml` with a path in this folder.

## Key Files
| File | Description |
|---|---|
| `launch_agent_autostart.rs` | Contract tests of the LaunchAgent / `SMAppService` autostart provider (uses `mod support`). |
| `launch_agent_plist.rs` | Plist rendering and which plists count as Tessera's. |
| `smoke_launch_service.rs` | `tessera service enable`/`disable` against the real `launchctl`; `#[ignore]`, throwaway label, temp HOME, `/usr/bin/true` job, `Drop` boots the job out. |

## For AI Agents

### Working In This Directory
- Targets are `[[test]]` entries with explicit paths; add a new file there too.
- Live tests stay `#[ignore]` and must not touch the owner's LaunchAgents.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-macos --test launch_agent_autostart --test launch_agent_plist`; live: `cargo nextest run --locked -p tessera-ui-platform-macos --test smoke_launch_service --run-ignored only`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
