# .github/workflows/packages/arch

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Arch Linux package recipes. The installed program is `tessera`; the AUR package name is `tessera-tiling-bin` (prebuilt binaries, no source build; the source repository is private).

## Key Files
| File | Description |
|---|---|
| `PKGBUILD.bin` | Installs the portable Linux tarballs of the release (x86_64, aarch64) and the release's `tessera.service`; splits into `tessera-tiling-bin`, `tessera-tiling-ui-gtk-bin` and `tessera-tiling-ui-qt-bin`; the release workflow replaces the `SKIP` checksums and generates `.SRCINFO`; publishing to the AUR is manual |
| `PKGBUILD.worktree` | Builds from a local checkout named by `TESSERA_SOURCE_DIR`, no tarball; the CI `makepkg` job copies it as `PKGBUILD` |

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
