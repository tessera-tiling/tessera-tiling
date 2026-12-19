# crates/tessera-app/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Sources of the `tessera-app` library and its two executables. `lib.rs` holds the crate root; the subdirectories split the composition root into CLI, platform seam, runtime loop, session wiring, custom layouts, MCP host and error model.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Crate root: module wiring, `APPLICATION_ID`, `VERSION`, `CONFIG_DIRECTORY`, `CONFIG_FILE`, `DESKTOP_ENTRY`, `AUTOSTART_ENTRY`, `init_logging`, `start_gui`, `start_process`, `run_gui`. |
| `entry.rs` | `run(Extensions)`: the `tessera` command line, contributed subcommands first, then one mode. |
| `extensions.rs` | `Extensions` and its ports (`CommandHandler`, which claims an extension command, asks the licence before any effect (`admit`) and runs it in place of the reducer, `DaemonService`, `CliContribution`); `Extensions::none()` is the core build. |
| `main.rs` | Thin `tessera` executable: `run` with the build's extensions. |
| `bin/tessera-gui.rs` | Thin `tessera-gui` executable (Windows GUI subsystem; same GUI start elsewhere). |
| `cli.rs` | The parsed command line (`parse_args`, `Cli`, `CliMode`, `StartupMode`, `help_message`) and the CLI submodules. |
| `runtime.rs` | Runtime submodules and `install_panic_hook`: a panic leaves a line in the log. |
| `locale.rs` | Process language: `resolve_locale_from_env`, `ProcessLanguage`, `switch_language`, `localizer_for`. |
| `paths.rs` | Configuration and shipped-data lookup (`bundled_data_dir`, `BUNDLED_DATA_DIR_ENV`). |
| `platform.rs` | Platform seam module: backend registry, aliases, notification access, native session facts. |
| `test_env.rs` | Live-test guard shared with `#[path]` by test binaries; safe code only. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `cli/` | Headless subcommand handlers (see `cli/AGENTS.md`) |
| `error/` | `AppError`, message ids and localized refusal text (see `error/AGENTS.md`) |
| `platform/` | Environment reads, platform `cfg` and OS seams (see `platform/AGENTS.md`) |
| `runtime/` | Daemon lifecycle and poll loop (see `runtime/AGENTS.md`) |
| `wiring/` | Session assembly connecting neutral crates to backend, UI and configuration (see `wiring/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Charter of the crate (`../AGENTS.md`) binds: `std::env` reads and platform `cfg` only in `platform.rs` and `platform/`; no domain or port policy here; errors are `thiserror` types converted to `AppError` in `error/`.
- `lib.rs` and the crate root stay free of GTK, X11, YAML and window-manager access so startup decisions are testable headlessly.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib` for unit tests in these modules; `cargo nextest run --locked -p tessera-app --test <target>` for integration tests (see `../tests/AGENTS.md`).

## Dependencies

### Internal
Nearly every neutral crate; see the allowed-dependency list in `../AGENTS.md`.

### External
`clap`, `tokio` (control replies), `tracing`, `thiserror`, `etcetera`, `libloading`, `signal-hook`, `rustix`, `zbus`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
