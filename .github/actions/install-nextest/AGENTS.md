# .github/actions/install-nextest

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Composite action that installs `cargo-nextest` at the version pinned in `mise.toml` (read from the `"cargo:cargo-nextest"` entry). Run it after `setup-rust` so the cargo cache keeps the binary.

## Key Files
| File | Description |
|---|---|
| `action.yml` | The composite action |

## For AI Agents

### Working In This Directory
- `mise.toml` is the only place the nextest version lives; never hardcode a version in the action.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
