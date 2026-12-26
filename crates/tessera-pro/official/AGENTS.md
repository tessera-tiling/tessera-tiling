# crates/tessera-pro/official

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The `tessera-official` package: the programs of the official build, which is the core with the Pro extension. The licence is Elastic-2.0.

## Key Files
| File | Description |
|---|---|
| `Cargo.toml` | Declares the `tessera-official` and `tessera-official-gui` programs. |
| `build.rs` | Embeds the Windows resources of `crates/tessera-app`. |
| `src/main.rs` | The `tessera` entry point: runs `tessera_app` with the Pro extensions. |
| `src/gui_main.rs` | The GUI entry point: the same without a console on Windows. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `src/` | The entry points of the official build |
| `tests/` | Command line and MCP tests (see `tests/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Start each source file with the Elastic-2.0 SPDX line. Keep the logic in the core or in `../features/`; the programs only connect them.
- `src/`: Both entry points do the same setup before they call the core. Change them together.

### Testing Requirements
`cargo nextest run --locked -p tessera-official --test official_cli`

## Manual Notes
