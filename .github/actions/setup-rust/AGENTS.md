# .github/actions/setup-rust

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Composite action that installs the pinned Rust toolchain and restores the cargo cache. `targets` selects compilation targets and `components` selects toolchain components. `cache` enables rust-cache, `cache-key` separates a caller's cache, `cache-save` controls writes, and `cache-only` skips toolchain setup. `sccache` is off by default. CI test jobs attempt to restore dependency caches, remove restored workspace artifacts, and save only from guarded beta jobs. Pull requests do not save through this action.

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
