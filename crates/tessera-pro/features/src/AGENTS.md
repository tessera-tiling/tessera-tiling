# crates/tessera-pro/features/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The source of `tessera-pro`: the parts `extensions()` adds to the core. `../AGENTS.md` says what each module does.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `extensions()`: the ports and contributions of the official build |
| `access.rs`, `access/tests.rs` | Which Pro features the session may use, as one value, and its tests |
| `license.rs`, `license_cli.rs`, `license_file.rs` | Licence rules, the `license` subcommand and the byte I/O of the key file |
| `seat.rs`, `seat_platform.rs`, `seat_platform/prompt.rs`, `seat_platform/secret_service.rs`, `seat_platform/bus.rs`, `seat_platform/live.rs`, `seat_platform/locked.rs` | The seat and its lease, the credential store and HTTPS issuer, which use of the store may open an unlock prompt, the rules for a Secret Service and its adapter on the session bus, a live check against the staging issuer, and the tests of a locked store |
| `renewal.rs` | Background requests of the daemon to the issuer: renewal, retry and the trusted-time floor |
| `custom_layout.rs`, `layout_cli.rs` | The custom-layout boundary and `tessera layout` actions `new`, `check` and `watch` |
| `mcp.rs`, `mcp_cli.rs` | The daemon-side MCP job bridge and the `mcp` subcommand |
| `profiles.rs`, `profile_cli.rs`, `profile_cli/tests.rs` | The context-profile follower, the `profile` subcommand and its tests |
| `launcher.rs` | Application launchers for window-session restore; a launch never goes through a shell |
| `session_cli.rs`, `session_cli/tests.rs` | The `session` subcommand and its tests |
| `sync_cli.rs`, `sync_folder.rs` | The `sync` subcommand and the sync folder on disk |
| `presets.rs` | Named layout presets |
| `preferences.rs` | The Pro sections of the Preferences window |
| `i18n.rs` | Registers the Pro Fluent catalogs |
| `profiles/context/network_manager.rs` | Linux: `NetworkManagerSource` over the system bus; it reads again on each change signal and never polls; no service reads `Unknown(ServiceAbsent)` |
| `profiles/context/system_configuration.rs` | macOS: `SystemConfigurationSource` watches the dynamic store on its own run loop thread; the SSID reads `Unknown(PermissionMissing)` |
| `mcp/listener.rs` | The listener thread with its own Tokio runtime: one socket, a few connections, one shared bridge; each peer is checked with `verify_peer`, and dropping the host removes the socket |
| `mcp/listener/follower.rs` | The registry of live session-change subscribers and `McpFollower` |
| `mcp/port.rs` | `McpPort`: the listener of one session behind the listener port of the core |
| `launcher/windows.rs` | Opens an item of the Windows Applications folder, never another object |
| `mcp_cli/bridge.rs` | The stdio bridge of `tessera mcp` over the socket of the daemon |

## Subdirectories
| Directory | Purpose |
|---|---|
| `custom_layout/` | The custom-layout engine (see `custom_layout/AGENTS.md`) |
| `mcp/` | The MCP listener of the daemon on a local endpoint (Unix socket or Windows pipe). The job bridge is in `mcp.rs` |
| `preferences/` | Pages and their state machines (see `preferences/AGENTS.md`) |
| `profiles/` | `context.rs`, the facts for profile conditions, and the network sources |
| `profiles/context/` | The network source of each OS for context-profile conditions. `profiles/context.rs` selects one |

## For AI Agents
- Each source file starts with the Elastic-2.0 SPDX line.
- `cargo nextest run --locked -p tessera-pro`.
- `profiles/context/`: Do not add polling.
- `mcp/`: Do not run listener work on the GLib loop.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
