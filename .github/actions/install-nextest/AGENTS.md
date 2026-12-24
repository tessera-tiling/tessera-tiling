# .github/actions/install-nextest

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Composite action that installs `cargo-nextest` at the version pinned in `mise.toml` (read from the `"cargo:cargo-nextest"` entry). It downloads the published program and checks it against `SHA256SUMS`. Run it after `setup-rust`.

## Key Files
| File | Description |
|---|---|
| `action.yml` | The composite action |
| `SHA256SUMS` | Checksums of the published archives, one line per system |

## For AI Agents

### Working In This Directory
- `mise.toml` is the only place the nextest version lives; never hardcode a version in the action. A new version needs its lines in `SHA256SUMS`; without them the action fails.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
