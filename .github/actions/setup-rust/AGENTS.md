# .github/actions/setup-rust

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
This action installs the pinned Rust toolchain. `targets` selects compilation targets and `components` selects toolchain components. `cache` enables rust-cache. `cache-key` isolates test dependencies and excludes Cargo-installed binaries from that cache. `cache-save` controls writes. The macOS and Windows test matrices try to restore dependencies and remove restored workspace artifacts before compiling. Only the first test slice per system can save on a push to `beta`. Linux jobs do not use a cache. `sccache` is off by default.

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
