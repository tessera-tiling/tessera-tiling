# crates/tessera-pro/official/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The entry points of the official build.

## Key Files
| File | Description |
|---|---|
| `main.rs` | The `tessera` entry point: runs `tessera_app` with the Pro extensions. |
| `gui_main.rs` | The GUI entry point: the same without a console on Windows. |

## For AI Agents

### Working In This Directory
Both entry points do the same setup before they call the core. Change them together.

### Testing Requirements
`cargo nextest run --locked -p tessera-official --test official_cli`

## Manual Notes
