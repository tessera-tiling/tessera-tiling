# crates/tessera-app/tests/cli

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `cli` test target: argument grammar, rendering and the built `tessera` binary.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Declares the modules `behavior_cli`, `cli`, `cli_debug` and `wiki_reference`. |
| `behavior_cli.rs` | End-to-end headless checks of the real binary with `assert_cmd` and `predicates`; includes `behavior_cli/sync.rs` (sync is unavailable in the core build). |
| `cli.rs` | Declares the argument and help modules in `cli/`. |
| `cli_debug.rs` | Grammar, rendering and binary runs of the diagnostics commands. |
| `wiki_reference.rs` | Compares the wiki reference pages in `data/wiki-reference/` with the code, and checks that each command and option has a description. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `behavior_cli/` | `sync.rs`, the `tessera sync` checks |
| `cli/` | Argument, help and subcommand tests (see `cli/AGENTS.md`) |
| `cli_debug/` | Report rendering and binary runs (see `cli_debug/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Run the binary with an isolated home and configuration directory, never the user's.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test cli`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
