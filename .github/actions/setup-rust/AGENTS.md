# .github/actions/setup-rust

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Composite action that installs the project's pinned Rust toolchain and restores the cargo cache. Inputs: `targets` (comma-separated extra targets, default empty) `components` (default `rustfmt, clippy`), `cache` (default `true`: Swatinem/rust-cache, only read in a pull request) and `sccache` (default `false`: compiled crates cached in the GitHub cache through sccache, only read in a pull request; on in the release builds; `ci.yml` uses neither cache).

## Key Files
| File | Description |
|---|---|
| `action.yml` | The composite action |

## For AI Agents

### Working In This Directory
- The toolchain version comes from the repository's pinned toolchain file, not from this action.
- Workflows call it as `./.github/actions/setup-rust` before `install-nextest`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
