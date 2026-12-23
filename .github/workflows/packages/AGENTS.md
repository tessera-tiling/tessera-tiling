# .github/workflows/packages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Packaging recipes and scripts for every distribution channel: Debian, RPM, Arch, Flatpak, AppImage and tarball, macOS, Windows, Homebrew and winget. The repository-root `packages` is a symlink to this directory, so paths `packages/...` and `.github/workflows/packages/...` are the same files. Scripts and recipes refer to each other by the `.github/workflows/packages/...` path.

## Key Files
| File | Description |
|---|---|
| `package.py` | Local-only native packages; `--help` lists reproducible commands (the RPM prebuilt recipe documents `package.py rpm --output DIR`) |
| `portable.py` | Stages the tarball, AppDir and Flatpak payload trees (`stage`) and writes a reproducible `.tar.gz` (`tarball`); driven by `linux/package-portable.sh` |
| `release_version.py` | Synchronizes package and AppStream versions to a selected release, `x.y.z` or a prerelease `x.y.z-alpha.N` (`0.1.0_alpha.1` in the PKGBUILDs, `0.1.0~alpha.1` in the Debian and RPM recipes) |
| `write-build-info.sh` | Writes `BUILD-INFO.txt` for a release leg and copies it to `dist/`; reads `RELEASE_VERSION` |
| `collect-debs.sh` | Copies the base and UI-provider `.deb` files of one version into a destination; a missing package fails the build |
| `check-provider-debs.sh` | Checks each UI-provider `.deb` exists and pins `tessera (= <version>)` in `Depends` |
| `find-native-package.sh` | Prints the single base native package (`deb`, `rpm` or `pacman`) in a directory; zero or several matches fail |
| `assert-native-install.sh` | Asserts the installed base binary links no UI toolkit and can load a UI plugin; shared by the deb, rpm and arch install legs |
| `check-edition.sh` | Checks an installed `core` or `official` program: the `tessera-layout-worker` companion and the license commands in `--help` must match the edition |
| `test-edition.sh` | Self-test of `check-edition.sh` with fake programs |

## Subdirectories
| Directory | Purpose |
|---|---|
| `arch/` | `PKGBUILD.bin` (AUR, prebuilt binaries) and `PKGBUILD.worktree` (local checkout) (see `arch/AGENTS.md`) |
| `debian/` | `debian/` source tree for `dpkg-buildpackage` (see `debian/AGENTS.md`) |
| `flatpak/` | Flatpak manifest (see `flatpak/AGENTS.md`) |
| `flathub/` | Flathub manifest template: the release tarball as extra-data, filled by `release/fill-manifests.sh` |
| `homebrew/` | Homebrew cask template and README (see `homebrew/AGENTS.md`) |
| `linux/` | Linux packaging and portable build scripts, launcher, AppImage runtime notice (see `linux/AGENTS.md`) |
| `macos/` | App bundle, signing, `.zip`/`.dmg` scripts, `Info.plist`, icon; the `*.lproj` folders hold localized `InfoPlist.strings` (data, no AGENTS.md) (see `macos/AGENTS.md`) |
| `rpm/` | Source and prebuilt RPM spec files (see `rpm/AGENTS.md`) |
| `windows/` | Windows `.zip`/`.msi` packaging, pinned runtime, WiX source (see `windows/AGENTS.md`) |
| `winget/` | winget manifest templates (see `winget/AGENTS.md`) |
| `release/` | Scripts of the release workflow steps (see `release/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Recipes are templates or reviewable copies: nothing here publishes to an external registry, tap, AUR or store. Do not add a publishing step or a remote.
- Do not add tests for packaging; the repository's test rules exclude it (the existing `windows/test_package.py` is the exception already present).
- Reproducibility is a goal: the tarball, `.zip` and RPM honour `SOURCE_DATE_EPOCH`; keep new outputs deterministic where the existing ones are.
- Version strings come from the workspace `Cargo.toml`; `release_version.py` is what rewrites them for a release. Release tags are the bare semver (`0.1.0-alpha.1`, no `v`); a prerelease becomes a GitHub prerelease, and the MSI and macOS bundle versions take its numeric `x.y.z` core.

### Common Patterns
- Shell scripts start with `#!/usr/bin/env bash`, `set -euo pipefail`, a usage line and `exit 2` on wrong arguments.
- Templates use `@VERSION@` (and `@DMG_SHA256@` in the cask) placeholders that the release workflow fills.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
