# crates/tessera-ui-platform-macos/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Host-side integration tests of the LaunchAgent autostart, and the live notification test. Autostart targets are declared in `Cargo.toml` with paths under `tests/launch/` and `tests/src_units/`; `support/` is a shared module.

## Subdirectories
| Directory | Purpose |
|---|---|
| `launch/` | Test targets of the LaunchAgent autostart and service, each declared in `Cargo.toml` with a path in this folder |
| `src_units/` | The `src_units` test target: behaviour of the crate modules through the public API |
| `support/` | Shared test module for the autostart tests |

## For AI Agents

### Working In This Directory
- Tests drive faulty or temporary file systems and a fake `launchctl`; they never touch the owner's `~/Library/LaunchAgents`.
- `launch/`: Targets are `[[test]]` entries with explicit paths; add a new file there too. Live tests stay `#[ignore]` and must not touch the owner's LaunchAgents.
- `launch/smoke_notification.rs`: a module of the `smoke_launch_service` target, because the live cases of this crate share one program. Its `#[ignore]` cases show real notices, so run them only through `.github/workflows/packages/macos/smoke-test-runner.sh`. It never asks for a permission. A case stops with `UNRUN` if the bundle may not show notices or already holds one, and removes only its own notice; the expansion case also needs Accessibility. The program has no AppKit loop, so no case here may claim that a press answers or stays silent.
- `src_units/`: Never touch the real LaunchAgents folder of the user.
- `support/`: Included as `mod support;` by `tests/launch/launch_agent_autostart.rs`; it is not a test target.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-macos`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
