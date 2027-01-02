# crates/tessera-pro/features/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The integration tests of `tessera-pro`. Each folder with a `main.rs` is one test target.

## Key Files
| File | Description |
|---|---|
| `dependency_rules.rs` | Checks the dependency rules of the Pro packages against `cargo metadata` |
| `locale_parity.rs` | Each Pro catalog has the messages and variables of the English one and no core id |
| `profiles_context_sources.rs` | Local time, wake delay and the network sources |
| `refused_unlock_live.rs` | Linux: the licence of a session over the real Secret Service, driven line by line by a script in a disposable session (`harness = false`, `test = false`) |
| `smoke_macos_live_restore.rs` | macOS live restore, run from its own `main` (`harness = false`); it starts nothing without the name of a case |

## Subdirectories
| Directory | Purpose |
|---|---|
| `custom_layouts/` | The `custom_layouts` target: the engine behind the custom-layout port and the session that drives it |
| `licensing/` | The `licensing` target: the Pro licence and its seats, configuration sync and the features they gate |
| `mcp/` | The `mcp` target: the bridge to the session, the socket listener, its audit and the `tessera mcp` stdio bridge |
| `preferences/` | The `preferences` target: the sections that Pro adds to the core Preferences window |
| `session_launcher/` | The `session_launcher` target: the launchers that start missing applications in a window-session restore |

## For AI Agents
- `cargo nextest run --locked -p tessera-pro`.
- The `dependency_rules` test fails when a Pro package gets a forbidden dependency.
- `licensing/`: `wiring_sync/`: `cargo nextest run --locked -p tessera-pro --test licensing -E 'test(/^wiring_sync::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
