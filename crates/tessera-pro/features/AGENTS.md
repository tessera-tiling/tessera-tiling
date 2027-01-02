# tessera-pro

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-17 · **Updated:** 2026-12-24

## Responsibility

`tessera-pro` is the Tessera Pro extension, source-available under the Elastic License 2.0. `extensions()` returns the `tessera_app::Extensions` of the official build: the Pro licence, the `license`, `layout`, `mcp`, `profile`, `session` and `sync` subcommands, the custom-layout engine, the MCP listener, the context-profile follower and the window-session launcher of each session, the configuration sync folder on disk, the named layout presets, and the MCP tools the preferences offer.

## Main files

| File | Responsibility |
|---|---|
| `Cargo.toml` | Manifest: dependencies per platform and the `smoke_macos_live_restore` test target |
| `assets/icons/` | Symbolic SVG icons of the Pro sections |
| `src/preferences.rs`, `src/preferences/` | The Pro sections of the Preferences window and the tray submenu of window sessions |
| `src/lib.rs` | `extensions()`: the ports and contributions the official build adds to the core |
| `src/access.rs`, `src/access/tests.rs` | `ProFeature`, `ProStatus`, `FreeReason`, `ProOffer` and `FeatureAccess`: which Pro features the session may use; read from and written to the opaque `tessera_app::LicenseState` |
| `src/license.rs`, `src/license_cli.rs`, `src/license_file.rs`, `src/renewal.rs`, `src/seat.rs`, `src/seat_platform.rs` | The Pro licence, its file, renewal and seat |
| `src/custom_layout.rs`, `src/custom_layout/`, `src/layout_cli.rs` | The custom-layout engine and the `layout` subcommand |
| `src/mcp.rs` | The MCP job bridge (`McpBridge`), `listener()`, the factory of the session's `McpListenerPort`, `tool_rows()`, the tools the preferences offer, and `install_runtime_dir()`, which the official executables call first |
| `src/mcp/listener.rs`, `src/mcp/listener/follower.rs` | The local listener thread (`McpHost`, `McpHostError`) and the follower that starts, stops and re-policies it |
| `src/mcp/port.rs` | `McpPort`: the listener port of one session over `McpFollower` |
| `src/profiles.rs`, `src/profiles/context.rs` | `follower()`, the factory of the session's `ContextProfilePort` (`ProfileFollower`), and the facts it reads: `SystemWallClock` (`jiff`), `local_time`, `wake_delay` (minute-aligned), `network_source` |
| `src/profiles/context/network_manager.rs` | Linux `NetworkManagerSource`: NetworkManager over the system bus, signal-driven; no service reads `Unknown(ServiceAbsent)` |
| `src/profiles/context/system_configuration.rs` | macOS `SystemConfigurationSource`: primary interface from the dynamic store, change notifications on its own run loop; SSID `Unknown(PermissionMissing)` |
| `src/profile_cli.rs` | The `profile` subcommand (`ProfileSubcommand`): reads or chooses the daemon's context profile over the control port |
| `src/launcher.rs` | `session_launcher()`, the factory of the session's `tessera_core::saved_session::Launcher`: `DesktopEntryLauncher` (Linux, installed desktop entries in the XDG data folders, with `PATH` to find their programs) and `BundleLauncher` (macOS, `open -b` through an injected `ProcessRunner`) and the launcher of the Applications folder on Windows (`src/launcher/windows.rs`); the core's `UnsupportedLauncher` elsewhere |
| `src/session_cli.rs` | The `session` subcommand (`SessionSubcommand`): lists, shows, saves, restores, renames and deletes window sessions over the control port |
| `src/sync_folder.rs` | `open()`, the sync folder factory, and `FolderSync`: the `tessera_core::sync::folder::SyncFolder` mechanism on disk (temporary dot names, flush, rename, manifest last, symlinks refused, stale temporary cleanup of this machine's directory) |
| `src/presets.rs` | `PresetHandler`: the `CommandHandler` that saves and applies named layout presets; the core captures and applies the layout |
| `src/sync_cli.rs` | The `sync` subcommand (`SyncSubcommand`): refuses what the licence does not allow before it connects, sends one request over the control port and prints the sync state |
| `src/mcp_cli.rs`, `src/mcp_cli/bridge.rs` | The `mcp` subcommand (`McpSubcommand`) and its stdio bridge to the daemon's MCP endpoint |
| `src/i18n.rs`, `build.rs`, `i18n/<lang>/tessera-pro.ftl` | Pro Fluent catalogs, one per shipped locale (`i18n/en` is the reference); `build.rs` generates the typed `i18n::ids`, and `i18n::register()` (called by `extensions()`, and by any test that renders Pro text) adds them to `tessera_i18n` once. `tests/locale_parity.rs` checks parity and that no core id is redefined. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | The source of the package (see `src/AGENTS.md`) |
| `tests/` | Integration test targets (see `tests/AGENTS.md`) |
| `assets/` | Icons only |
| `i18n/` | Pro Fluent catalogs |

## Platform `cfg`

Each gated item cannot compile elsewhere; the reason is the platform, not an app branch:

- `src/seat_platform.rs`: the credential store of each OS; `src/seat_platform/bus.rs` is the Secret Service of Linux.
- `src/profiles.rs` and `src/profiles/context.rs`: the network source of each OS (NetworkManager on Linux, SystemConfiguration on macOS, none elsewhere).
- `src/launcher.rs`: the application launcher of each OS (desktop entries on Linux, bundles on macOS, the Applications folder on Windows, none elsewhere). On Linux `session_launcher()` reads `PATH` once, to find the program of each desktop entry as the session would.

The MCP host and stdio bridge use the local transport of `tessera-mcp` on Unix and Windows. The host admits a connection only after obtaining its peer identity.

## Testing

- `cargo nextest run --locked -p tessera-pro` from the repository root. The `mcp` target holds the `tessera mcp` subcommand, bridge, listener and connection-audit suites; `tests/mcp/mcp_wire.rs` is its MCP client over the socket. The `session_launcher` target holds the launcher contract on Linux, macOS and Windows and, on Linux, `window_sessions_live`: an `#[ignore]`d live restore that launches `xterm` (or Text Editor on GNOME Shell) through a desktop entry and waits for the restore to place it. `smoke_macos_live_restore` (`harness = false`, `test = false`) runs the same scenario on macOS from its own `main`, with the name of a case as its argument (`window_sessions_live` for this one; `--list` names them on stderr), through `.github/workflows/packages/macos/smoke-test-runner.sh`: AppKit reads displays only on the main thread. The `licensing` target also holds configuration sync: the follower, the control requests and the Pro gate against folders on disk (`session.rs` builds their sessions), the `SyncFolder` contract of `FolderSync` and the fake, and the `sync` subcommand against a fake daemon socket.
