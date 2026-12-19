# .github/workflows/packages/linux

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Scripts that build and package Tessera on a Linux host: native packages for the running distribution and the portable tarball, AppImage and Flatpak bundle.

## Key Files
| File | Description |
|---|---|
| `package.sh` | Builds and packages the working tree for the running distribution (Debian/Ubuntu `dpkg-buildpackage`, Fedora `rpmbuild` with `rpm/tessera-source.spec`, Arch `makepkg` with `arch/PKGBUILD.worktree`); usage `package.sh [out-dir]` |
| `package-portable.sh` | Builds `tessera-<version>-linux-<arch>.{tar.gz,AppImage,flatpak}` using `../portable.py`, `appimagetool` and `flatpak-builder`; the out-dir must be empty or hold only a previous run's outputs |
| `launcher.sh` | Entry point of the tarball (`tessera`) and the AppImage (`AppRun`); sets `TESSERA_UI_PLUGIN_DIR` to the bundled plugins and execs the bundled binary |
| `appimage-runtime-notice.txt` | Notice for the components statically linked into the AppImage runtime |
| `LGPL-2.1.txt` | LGPL-2.1 text referenced by the runtime notice |

## For AI Agents

### Working In This Directory
- `launcher.sh` is plain POSIX `sh` and relocatable: it must not assume `/usr/lib/tessera`.
- The tarball is byte-reproducible; keep staging order and timestamps deterministic.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
