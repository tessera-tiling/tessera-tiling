# .github/actions

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Local composite actions shared by the workflows. Each subdirectory is one action with an `action.yml`.

## Subdirectories
| Directory | Purpose |
|---|---|
| `install-distro-packages/` | Installs build and test packages per distribution (see `install-distro-packages/AGENTS.md`) |
| `install-cargo-mutants/` | Installs the `cargo-mutants` version pinned in `mise.toml` (see `install-cargo-mutants/AGENTS.md`) |
| `install-nextest/` | Installs the `cargo-nextest` version pinned in `mise.toml` (see `install-nextest/AGENTS.md`) |
| `setup-rust/` | Installs the pinned Rust toolchain and restores the cargo cache (see `setup-rust/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Actions are composite (`runs.using: composite`) with `shell: bash` steps.
- A new action gets its own directory with an `action.yml`; reference it from workflows as `./.github/actions/<name>`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
