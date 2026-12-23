# crates/tessera-ui/tests/pages_shell

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Preferences shell tree: stable ids, one navigation item per offered section in navigation order, frames at window size and in the compact form, and the shell state. The directory is one integration-test target named `pages_shell` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `shell_tree.rs` | Shell golden, sidebar order and search, and the compact form with its section selector |
| `shell_gaps.rs` | What a library needs for sidebar, permissions row, search popup, header warning and window phase from the core alone |
| `shell_state.rs` | `ShellState`: page open, selected nav row, narrow window |
| `support.rs` | Fixtures and helpers shared by the parts |

## Subdirectories
| Directory | Purpose |
|---|---|
| `snapshots/` | `insta` snapshots of this target (data, no AGENTS.md) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^pages_shell::/))'`.

## Dependencies

### Internal
`tessera-ui::preferences::pages::{shell, shell_state, rows}`, shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
