# crates/tessera-ui-platform-macos/src/autostart

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
LaunchAgent autostart. `agent.rs` is the provider and plist; `backend.rs` picks `SMAppService.mainApp` for a bundled app on macOS 13+ and otherwise the LaunchAgent plist; `service.rs` drives Tessera's own LaunchAgent through `launchctl`.

## Key Files
| File | Description |
|---|---|
| `agent.rs` | `MacOsAutostartBackend`, `LaunchAgentFs`, `FilesystemLaunchAgentBackend`, `MacOsLaunchAgentAutostartProvider`, plist path/render/ownership helpers (`render_launch_agent_plist`, `is_managed_launch_agent_plist`). |
| `backend.rs` | `NativeAutostartBackend` and `running_launch_agent_label`; unbundled binary or macOS 12 reports `NotFound` and the plist path is used. |
| `service.rs` | `LaunchAgentService`, `Launchctl` trait, `SystemLaunchctl`, `ServiceAction`, `ServiceStatus`, `ServiceError`, `bootout_agent` (`gui/<uid>/<label>`). |

## For AI Agents

### Working In This Directory
- Write a plist only with atomic temporary-file replacement (`tempfile`), and never replace or remove a plist `is_managed_launch_agent_plist` does not recognise as Tessera's.
- `launchctl` stays behind the `Launchctl` trait so tests drive a fake.
- `ServiceError` is a `thiserror` enum whose `Display` is a message id and data, or the text of the cause (`Io`, `Autostart`).

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-macos --test launch_agent_autostart --test launch_agent_plist`; the live `smoke_launch_service` is `#[ignore]` (`-- --ignored`) and uses its own label and a temp HOME.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
