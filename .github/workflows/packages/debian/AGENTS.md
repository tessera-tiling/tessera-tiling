# .github/workflows/packages/debian

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Debian source packaging tree. Copy or symlink this directory to `./debian` at the source root before running `dpkg-buildpackage`; the build is offline and locked, so vendor or pre-fetch the Cargo cache first. It produces the base `tessera` package and the UI-provider packages.

## Key Files
| File | Description |
|---|---|
| `control` | Source and binary package metadata; replace the Maintainer placeholder with a real identity; declares the required `cargo`/`rustc` version |
| `rules` | `debhelper` rules; `CARGO_HOME` and `CARGO_TARGET_DIR` can be overridden by the caller |
| `changelog` | Package changelog |
| `copyright` | Copyright file (machine-readable format 1.0) |
| `source/format` | `3.0 (native)` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `source/` | `format` file declaring `3.0 (native)` |

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
