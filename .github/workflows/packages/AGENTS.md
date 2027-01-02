# .github/workflows/packages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Packaging recipes and scripts for every distribution channel: Debian, RPM, Arch, Flatpak, AppImage and tarball, macOS, Windows, Homebrew and winget. Scripts and recipes refer to each other by the `.github/workflows/packages/...` path.

## Key Files
| File | Description |
|---|---|
| `package.py` | Local-only native packages; `--help` lists reproducible commands (the RPM prebuilt recipe documents `package.py rpm --output DIR`) |
| `portable.py` | Stages the tarball, AppDir and Flatpak payload trees (`stage`) and writes a reproducible `.tar.gz` (`tarball`); driven by `linux/package-portable.sh` |
| `release_version.py` | Synchronizes package and AppStream versions to a selected release, `x.y.z` or a prerelease `x.y.z-<id>.N` such as `x.y.z-beta.N` (`0.1.0_alpha.1` in the PKGBUILDs, `0.1.0~alpha.1` in the Debian and RPM recipes) |
| `write-build-info.sh` | Writes `BUILD-INFO.txt` for a release leg and copies it to `dist/`; reads `RELEASE_VERSION` |
| `collect-debs.sh` | Copies the base and UI-provider `.deb` files of one version into a destination; a missing package fails the build |
| `check-provider-debs.sh` | Checks each UI-provider `.deb` exists and pins `tessera (= <version>)` in `Depends` |
| `find-native-package.sh` | Prints the single base native package (`deb`, `rpm` or `pacman`) in a directory; zero or several matches fail |
| `assert-native-install.sh` | Asserts the installed base binary links no UI toolkit and can load a UI plugin; shared by the deb, rpm and arch install legs |
| `check-edition.sh` | Checks an installed `core` or `official` program: the `tessera-layout-worker` companion and the license commands in `--help` must match the edition |
| `check-package-licence.py` | Verifies a finished package or generated manifest against its edition. Checks the licence field where the format has one, packaged licence bytes, and the layout worker. |
| `test-edition.sh` | Self-test of `check-edition.sh` with fake programs |
| `arch/PKGBUILD.bin` | Installs the portable Linux tarballs of the release (x86_64, aarch64) and the release's `tessera.service`; splits into `tessera-tiling-bin`, `tessera-tiling-ui-gtk-bin` and `tessera-tiling-ui-qt-bin`; the release workflow replaces the `SKIP` checksums and generates `.SRCINFO`; publishing to the AUR is manual |
| `arch/PKGBUILD.worktree` | Builds from `TESSERA_SOURCE_DIR`. The official descriptor supplies the Arch licence label. A Core export keeps the GPL default. |
| `flatpak/app.tesseratiling.Tessera.yml` | Flatpak manifest; `linux/package-portable.sh` stages the payload and runs `flatpak-builder` |
| `homebrew/tessera.rb` | Cask template; the release workflow fills `@VERSION@` and `@DMG_SHA256@` |
| `homebrew/README.md` | Tap README, including the unsigned-app note |
| `rpm/tessera-source.spec` | Compiles the workspace from a source tarball of a checkout; used by `linux/package.sh` |
| `rpm/tessera-prebuilt.spec` | Repackages an already staged payload and compiles nothing; used by `package.py rpm --output DIR` |
| `winget/TesseraTiling.Tessera.yaml` | Version manifest |
| `winget/TesseraTiling.Tessera.installer.yaml` | Installer manifest (WiX `.msi`) |
| `winget/TesseraTiling.Tessera.locale.en-US.yaml` | Default-locale manifest |
| `notices.list` | Names of the licence and notice files that every package installs |

## Subdirectories
| Directory | Purpose |
|---|---|
| `arch/` | Arch Linux package recipes. The installed program is `tessera`; the AUR package name is `tessera-tiling-bin` (prebuilt binaries, no source build) |
| `debian/` | `debian/` source tree for `dpkg-buildpackage` (see `debian/AGENTS.md`) |
| `flatpak/` | Flatpak recipe that repackages the staged payload written by `portable.py stage flatpak` (next to this file as `payload/`). Permissions are minimal: no `--filesystem`, `--device`, session or system bus socket, or network share |
| `flathub/` | Flathub manifest template: the release tarball as extra-data, filled by `release/fill-manifests.sh` |
| `homebrew/` | Review copy of the Homebrew cask and README for the tap `tessera-tiling/homebrew-tessera-tiling`. Nothing is published from here |
| `linux/` | Linux packaging and portable build scripts, launcher, AppImage runtime notice (see `linux/AGENTS.md`) |
| `macos/` | App bundle, signing, `.zip`/`.dmg` scripts, `Info.plist`, icon; the `*.lproj` folders hold localized `InfoPlist.strings` (data, no AGENTS.md) (see `macos/AGENTS.md`) |
| `rpm/` | Source and prebuilt RPM spec files |
| `windows/` | Windows `.zip`/`.msi` packaging, pinned runtime, WiX source (see `windows/AGENTS.md`) |
| `winget/` | winget manifest templates (version, installer, `en-US` default locale). The `@VERSION@` placeholder and checksums are replaced by the release workflow; the `.msi` is not Authenticode-signed |
| `release/` | Scripts of the release workflow steps (see `release/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Recipes are templates or reviewable copies: nothing here publishes to an external registry, tap, AUR or store. Do not add a publishing step or a remote.
- Do not add tests for packaging; the repository's test rules exclude it (the self-tests that `mise.toml` runs are the exception already present).
- Reproducibility is a goal: the tarball, `.zip` and RPM honour `SOURCE_DATE_EPOCH`; keep new outputs deterministic where the existing ones are.
- Version strings come from the workspace `Cargo.toml`; `release_version.py` is what rewrites them for a release. Release tags are the bare semver (`0.1.0-alpha.1`, no `v`); a prerelease becomes a GitHub prerelease, and the MSI and macOS bundle versions take its numeric `x.y.z` core.

### Common Patterns
- Shell scripts start with `#!/usr/bin/env bash`, `set -euo pipefail`, and, where they take arguments, a usage line; several exit 2 on wrong arguments.
- Templates use `@VERSION@` (and `@DMG_SHA256@` in the cask) placeholders that the release workflow fills.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
