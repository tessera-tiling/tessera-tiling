# .github/workflows/packages/rpm

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
RPM spec files for Fedora.

## Key Files
| File | Description |
|---|---|
| `tessera-source.spec` | Compiles the workspace from a source tarball of a checkout; used by the CI `rpmbuild` job and `semantic-release` |
| `tessera-prebuilt.spec` | Repackages an already staged payload and compiles nothing; used by `package.py rpm --output DIR` |

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
