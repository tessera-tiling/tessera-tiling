# crates/tessera-pro/official

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `tessera-official` package: the programs of the official build, which is the core with the Pro extension. The licence is Elastic-2.0.

## Key Files
| File | Description |
|---|---|
| `Cargo.toml` | Declares the `tessera-official` and `tessera-official-gui` programs. |
| `build.rs` | Embeds the Windows resources of `crates/tessera-app`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `src/` | The two entry points (see `src/AGENTS.md`) |
| `tests/` | Command line and MCP tests (see `tests/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Start each source file with the Elastic-2.0 SPDX line. Keep the logic in the core or in `../features/`; the programs only connect them.

### Testing Requirements
`cargo nextest run --locked -p tessera-official --test official_cli`

## Manual Notes
