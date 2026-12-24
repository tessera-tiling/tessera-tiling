# .github/workflows/containers/base-debian-trixie

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Base CI image recipe for Debian 13 (trixie). The `Containerfile` holds the digest-pinned `FROM` line; the `images` jobs in the workflows read that line, and Dependabot updates it.

## Key Files
| File | Description |
|---|---|
| `Containerfile` | Digest-pinned `FROM` for the base image |

## For AI Agents

### Working In This Directory
- Keep the `FROM` line digest-pinned (`@sha256:...`); `packages/release/base-images.sh` parses it.
- Packages are installed by `../provision-ci-image.sh`, not in this file.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
