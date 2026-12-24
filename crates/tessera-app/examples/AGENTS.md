# crates/tessera-app/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Cargo examples of the crate.

## Key Files
| File | Description |
|---|---|
| `generate_cli_assets.rs` | Writes the completions and manpage from `cli::CliArgs` into `crates/tessera-app/data/` using `crates/tessera-app-build-support/src/cli_assets.rs`; run it from the repository root. |

## For AI Agents

### Working In This Directory
Includes `src/cli/args.rs` with `#[path]`, so it compiles only the grammar, not the library.

### Testing Requirements
`cargo run -p tessera-app --example generate_cli_assets`.

## Dependencies

### Internal
`../src/cli.rs`, `crates/tessera-app-build-support/src/cli_assets.rs`.

### External
`clap`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
