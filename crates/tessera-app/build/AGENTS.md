# crates/tessera-app/build

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Helpers `build.rs` includes with `#[path]`. They keep the shell completions and manpage in `data/` in step with the CLI grammar and stage the pinned WinUI 3 runtime on Windows.

## Key Files
| File | Description |
|---|---|
| `cli_assets.rs` | `generated(command)` renders the Bash, Zsh and Fish completions and the man page (`clap_complete`, `clap_mangen`) as `(path relative to data/, bytes)`; shared by `build.rs` and `examples/generate_cli_assets.rs`. `COMMAND_HELP` and `OPTION_HELP` hold the one English description of each command and general option; the test target `cli` checks them and makes the commands page of the wiki from them. |

Staging of the Windows App Runtime lives in the `tessera-app-build-support` crate (`winui_runtime`), a build-dependency of `build.rs` and a dev-dependency of the tests.

## For AI Agents

### Working In This Directory
- These files are compiled into `build.rs` (and `cli_assets.rs` also into the `generate_cli_assets` example and the test target `cli`), not into the library; keep them free of crate-internal imports.
- `build.rs` checks the generated assets against `data/`; the `UPDATE_CLI` variable and the example regenerate them.
- Build scripts are exempt from the environment-read and platform `cfg` rules of the charter.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test cli -E 'test(wiki_reference)'` checks that every command and general option has a description. `cargo build -p tessera-app` runs `build.rs`; `cargo run -p tessera-app --example generate_cli_assets` rewrites the assets in `data/`.

## Dependencies

### Internal
`src/cli.rs` (the `clap` grammar, included by `build.rs`).

### External
`clap`, `clap_complete`, `clap_mangen`; `std::fs`/`std::env` for the runtime staging.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
