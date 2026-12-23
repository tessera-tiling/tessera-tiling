# crates/tessera-pro/features/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The integration tests of `tessera-pro`. Each folder with a `main.rs` is one test target.

## Key Files
| File | Description |
|---|---|
| `dependency_rules.rs` | Checks the dependency rules of the Pro packages against `cargo metadata` |
| `locale_parity.rs` | Each Pro catalog has the messages and variables of the English one and no core id |
| `profiles_context_sources.rs` | Local time, wake delay and the network sources |
| `smoke_macos_live_restore.rs` | macOS live restore, run from its own `main` (`harness = false`) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `custom_layouts/` | The custom-layout engine and the session that drives it |
| `licensing/` | Licence, seats, sync and the Pro gates |
| `mcp/` | MCP bridge, listener and stdio bridge |
| `preferences/` | The Pro pages of the Preferences window |
| `session_launcher/` | Window-session launchers |

## For AI Agents
- `cargo nextest run --locked -p tessera-pro`.
- The `dependency_rules` test fails when a Pro package gets a forbidden dependency.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
