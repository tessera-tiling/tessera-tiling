# crates/tessera-pro/features/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The source of `tessera-pro`: the parts `extensions()` adds to the core. `../AGENTS.md` says what each module does.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `extensions()`: the ports and contributions of the official build |
| `access.rs`, `access/tests.rs` | Which Pro features the session may use, as one value, and its tests |
| `license.rs`, `license_cli.rs`, `license_file.rs` | Licence rules, the `license` subcommand and the byte I/O of the key file |
| `seat.rs`, `seat_platform.rs`, `seat_platform/live.rs` | The seat and its lease, the credential store and HTTPS issuer, and a live check against the staging issuer |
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

## Subdirectories
| Directory | Purpose |
|---|---|
| `custom_layout/` | The custom-layout engine (see `custom_layout/AGENTS.md`) |
| `mcp/` | The MCP listener (see `mcp/AGENTS.md`) |
| `preferences/` | Pages and their state machines (see `preferences/AGENTS.md`) |
| `profiles/` | `context.rs`, the facts for profile conditions, and the network sources (see `profiles/context/AGENTS.md`) |

## For AI Agents
- Each source file starts with the Elastic-2.0 SPDX line.
- `cargo nextest run --locked -p tessera-pro`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
