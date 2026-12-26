# crates/tessera-app/src/cli

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Handlers behind the `tessera` command line. `../cli.rs` turns the `clap` grammar from `args.rs` into a `Cli` value; the other files are headless handlers that never start GTK.

## Key Files
| File | Description |
|---|---|
| `args.rs` | The `clap` grammar (`CliArgs`, `CliCommand`, `ServiceCommand`, flag structs); also compiled by `build.rs` and `examples/generate_cli_assets.rs`, so it depends on nothing in the crate. |
| `debug_cli.rs` | Headless diagnostics for `tessera debug windows`, `debug apps` and `--debug-info`: report types and `UiRefusal`. |
| `config_cli.rs` | `tessera config doctor`, `config diff` and `tessera do <action>` handlers (`run_doctor`, `run_diff`, `config_differences`). |
| `layout_cli.rs` | `tessera layout`: show or apply each output's layout suggestion through the control port, free (`run_suggest`); `new`, `check` and `watch` are refused as unavailable unless a build contributes the `layout` subcommand (`run`). |
| `service_cli.rs` | Opt-in management of the user unit; glue over `tessera-ui-platform-freedesktop` (`status_to`, `live_autostart`, `shipped`). |
| `gnome_extension.rs` | `tessera gnome-extension`: opt-in install, update and removal of the Shell extension, only on user request and consent. |
| `kwin_script.rs` | `tessera kwin-script`: the same opt-in flow for the KWin script. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `debug_cli/` | `tessera debug ...` and `--debug-info` (see `debug_cli/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- A new CLI verb: add grammar in `args.rs`, a thin handler here, logic in the owning crate (charter).
- `gnome_extension.rs` and `kwin_script.rs` must never run during normal startup and must keep their consent step.
- Handlers write to `&mut dyn Write` and return `AppError`; user text goes through `tessera-i18n`.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test cli cli::`, `--test cli cli_debug::`, `--test windows_and_platform` (service). The `mcp` subcommand and its suite are in the Pro extension.

### Common Patterns
Handlers in `config_cli.rs` and `layout_cli.rs` have variants (`run_x_at`, `run_x_with`) that take explicit paths or ports, so tests do not touch the real configuration.

## Dependencies

### Internal
`tessera_core`, `tessera_backend`, `tessera_backend_kwin`, `tessera_control`, `tessera_config`, `tessera_i18n`, `tessera_settings`, `tessera_ui`, `tessera_ui_platform_freedesktop`, `crate::platform`, `crate::error`.

### External
`clap`, `serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
