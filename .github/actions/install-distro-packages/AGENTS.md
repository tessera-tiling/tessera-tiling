# .github/actions/install-distro-packages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Composite action that installs the build and test packages for one distribution (`debian`, `fedora`, `arch` or `ubuntu`, input `distro`). The package lists live only in `install.sh`, which is also run by the CI container images.

## Key Files
| File | Description |
|---|---|
| `action.yml` | Composite action; takes the `distro` input and runs `install.sh` |
| `install.sh` | Single source of truth for packages per distribution; usage `install.sh <distro>` with `debian`, `ubuntu`, `fedora` or `arch` |

## For AI Agents

### Working In This Directory
- Change a package list in `install.sh` only. Its callers are this action (ubuntu runners) and `.github/workflows/containers/base-*/Containerfile` via `provision-ci-image.sh`.
- `TESSERA_PKG_SYNC=0` skips the package database sync; use it only where the caller already synced against a dated, pinned mirror (documented in the script header).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
