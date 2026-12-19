# crates/tessera-core/tests/native_commands

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Command dispatch, action resolution, reconciliation, error surface, MCP policy and multi-monitor placement.

## Key Files
| File | Description |
|---|---|
| `commands.rs`, `actions.rs`, `action_ids.rs`, `errors.rs` | Dispatch, action resolution, action ids, error surface. |
| `commands_*.rs` | One file per command family (custom layout, focus/swap, layout toggle, screens/workspaces, sticky, throw, tiling control, toggles, window limit). |
| `conciliation.rs` | Protocol-neutral state conciliation. |
| `mcp_admission.rs`, `mcp_port_contract.rs` | MCP policy as pure functions and its port contract. |
| `multi_monitor.rs`, `multi_display_placements.rs`, `strut_reservation.rs`, `empty_output_id.rs`, `main_ratio.rs` | Multi-output placement and related cases. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_behavior` (this directory is module `native_commands` of that target, declared in `tests/native_commands.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/native_commands.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
