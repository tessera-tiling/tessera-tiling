# .github/actions

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Local composite actions shared by the workflows. Each subdirectory is one action with an `action.yml`.

## Key Files
| File | Description |
|---|---|
| `install-distro-packages/action.yml` | Composite action; takes the `distro` input and runs `install.sh` |
| `install-distro-packages/install.sh` | Single source of truth for packages per distribution; usage `install.sh <distro>` with `debian`, `ubuntu`, `fedora` or `arch` |
| `install-nextest/SHA256SUMS` | Checksums of the published archives, one line per system |

## Subdirectories
| Directory | Purpose |
|---|---|
| `install-distro-packages/` | Composite action that installs the build and test packages for one distribution (`debian`, `fedora`, `arch` or `ubuntu`, input `distro`). The package lists live only in `install.sh`, which is also run by the CI container images |
| `install-nextest/` | Composite action that installs `cargo-nextest` at the version pinned in `mise.toml` (read from the `"cargo:cargo-nextest"` entry). It downloads the published program and checks it against `SHA256SUMS`. Run it after `setup-rust` |
| `setup-rust/` | Composite action that installs the project's pinned Rust toolchain and restores the cargo cache. Inputs: `targets` (comma-separated extra targets, default empty) `components` (default `rustfmt, clippy`), `cache` (default `true`: Swatinem/rust-cache, only read in a pull request) and `sccache` (default `false`: compiled crates cached in the GitHub cache through sccache, only read in a pull request; on in the release builds; `ci.yml` uses neither cache) |

## For AI Agents

### Working In This Directory
- Actions are composite (`runs.using: composite`) with `shell: bash` steps.
- A new action gets its own directory with an `action.yml`; reference it from workflows as `./.github/actions/<name>`.
- `install-distro-packages/`: Change a package list in `install.sh` only. Its callers are this action, `.github/workflows/containers/provision-ci-image.sh`, `.github/workflows/containers/kwin-session/provision.sh` and `.github/workflows/containers/test-debian-trixie/Containerfile`. `TESSERA_PKG_SYNC=0` skips the package database sync; use it only where the caller already synced against a dated, pinned mirror (documented in the script header).
- `install-nextest/`: `mise.toml` is the only place the nextest version lives; never hardcode a version in the action. A new version needs its lines in `SHA256SUMS`; without them the action fails.
- `setup-rust/`: The toolchain version comes from the repository's pinned toolchain file, not from this action. Workflows call it as `./.github/actions/setup-rust` before `install-nextest`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
