# crates/tessera-app/src/platform

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The one place for platform `cfg`, process-environment reads and OS seams of the composition root: backend registry and selection, UI provider choice and plugin loading, desktop services, signals, wake channel, single-instance claim and one file per OS.

## Key Files
| File | Description |
|---|---|
| `entry.rs` | Entry points called by the app: `backend_registry`, `backend_registry_for`, `serve_integrations`, `connect_integrations_for`, `integration_for`. |
| `env.rs` | Process-environment readers (`locale_env`, `relaunched`, `operation_trace_request`, `runtime_dir`, ...). |
| `ui.rs` | `SessionEnvironment`, `UiEnvironment`, `ui_registry`, `ui_override_from`, `configured_ui_style`, `configured_scheme`. |
| `ui/headless.rs` | `HeadlessRuntime`: the windowless controller runtime. |
| `ui_plugin.rs` | Run-time loading of UI plugin libraries (`PLUGIN_DIR_VARIABLE`, `PLUGINS`, `plugin_dir`, `plugin_path`); the one place that opens a library. |
| `trust.rs` | OS mechanism behind the plugin-trust rule of `tessera-ui` (`Privilege`, `compose`, `current`, `verify`). |
| `control.rs` | Local control port for `tessera do`, `layout watch`, `layout suggest` and the conciliator's view of `tessera debug` (`ControlPort`, `send_control_request`). `ControlPort::shutdown` stops the listener and returns its `JoinHandle`; `Drop` lets the thread go (it may be answering a client that waits on the dropping thread), tests join it. |
| `control/wire.rs` | `WireCommand`: the JSON line of one control command, written by the client and parsed by the port. |
| `control/transport.rs` | The control port socket: Unix domain socket (both ends check that the other runs as this user), or loopback TCP elsewhere, where a request carries a random secret from a file in the user's profile and its answer a second one. `Port` serves each connection on its own thread and bounds time, size and number. |
| `control/tests.rs` | Unit tests of the control port: wire commands, round trips and the listener lifecycle. |
| `desktop.rs` | `autostart_provider`, `tray_backend`. |
| `dirs.rs` | The per-user directories (`BaseDirs`, `PlatformDirs`, `PlatformDirError`); a directory that the platform does not have is `Unsupported`, never a guess. |
| `preferences_session.rs` | The preferences session on the control port: a window in its own process reads the model, sends changes and hears updates (`PreferencesHub`). |
| `opener.rs` | `SystemOpener`: mechanism behind the `tessera_ui::Opener` port. |
| `signals.rs` | `SignalSource`, `signal_intent`: `signal-hook` on Unix, `ctrlc` on Windows. |
| `wake.rs` | Wake channel substrate: pipe on Unix, event on Windows, none elsewhere (`WakeFd`, `watch_readable`). |
| `service_manager.rs` | `sd-notify` readiness and watchdog on Linux; no-op elsewhere. |
| `single_instance.rs` | Advisory file lock behind the macOS single-instance guard, platform-neutral. |
| `relaunch.rs` | `relaunch`, `relaunch_target`: exec on Linux, LaunchServices on macOS, detached child on Windows. Unit tests in `relaunch/tests.rs`. |
| `former_config.rs` | The move out of the former configuration folder and launch notices (`move_former_config`, `present_fatal`, `notice_transient_location`). |
| `files.rs` | File access that differs by OS (`open_regular_file`, `flush_directory`). |
| `sync_folder.rs` | `validate_sync_folder` (the folder the user chose: absolute, an existing writable directory, outside Tessera's own folders) and `machine_id_bits` (128 random bits for the machine id). The folder mechanism on disk is in the Pro extension. |
| `gnome.rs` | GNOME Shell glue: `DesktopIntegration` (desktop installers behind `IntegrationProvider`) and `GnomeShellIndicator` (the extension's indicator channel). |
| `linux.rs, macos.rs, windows.rs, other.rs` | One file per OS: backend, UI and autostart choice. |
| `releases.rs` | One anonymous request to the public release feed |

## Subdirectories
| Directory | Purpose |
|---|---|
| `control/` | Wire format, socket transport and tests of the control port (see `control/AGENTS.md`) |
| `dirs/` | Per-user base directories (`platform::dirs()`) and the former-folder move (see `dirs/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- This is the only place (with `../platform.rs`) allowed to read `std::env` or carry platform `cfg`; everything else receives values from here.
- The compiled-in backend set (`NativePlatform::compiled_backends`, one per OS file) lives here, never in `tessera-backend`.
- Compositor integrations (GNOME extension, KWin script) and Accessibility are never installed or requested without explicit user consent.
- Charter known deviations touching this directory: GNOME drift check (`gnome.rs`) and session classification (`ui.rs`).

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test windows_and_platform`, `--test lifecycle platform_dirs::`, `--test preferences ui_and_parity::` (`ui_plugin_loader`), `--test commands commands_and_focus::` (`wakeup`, `wake_step`, `signal_force_exit`).

## Dependencies

### Internal
`tessera_backend`, `tessera_backend_gnome`, `tessera_backend_kwin`, `tessera_backend_macos`, `tessera_backend_windows`, `tessera_backend_x11`, `tessera_config`, `tessera_control`, `tessera_core`, `tessera_settings`, `tessera_ui_iced`, `tessera_ui_macos`, `tessera_ui_windows`, `tessera_ui`, `tessera_ui_platform_freedesktop`, `tessera_ui_platform_macos`, `tessera_ui_platform_windows`, `tessera_i18n`.

### External
`rustix`, `signal-hook`, `ctrlc`, `sd-notify`, `libloading`, `open`, `tempfile`, `windows` (Windows only), `zbus` (Linux).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
