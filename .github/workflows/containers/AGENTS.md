# .github/workflows/containers

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Recipes for the CI images: three digest-pinned distribution base images (Containerfiles) and four session images that run a private desktop or compositor so backend tests never touch a host display, bus or session.

## Key Files
| File | Description |
|---|---|
| `install-rust.sh` | Installs the toolchain named by `rust-toolchain.toml` with a `rustup-init` pinned by version and sha256 per architecture; exits 3 for an architecture without a pinned `rustup-init` |
| `provision-ci-image.sh` | Provisions a distribution image: build packages plus, for `LIBADWAITA=present`, the libadwaita runtime; or with `installation` only the tools of the installation test; usage `provision-ci-image.sh <distro> <present, absent or installation>` with `debian`, `fedora` or `arch`. Run by `release.yml` and `installation.yml` |
| `base-archlinux/Containerfile` | Digest-pinned `FROM` for the base image |
| `base-debian-trixie/Containerfile` | Digest-pinned `FROM` for the base image |
| `base-fedora-43/Containerfile` | Digest-pinned `FROM` for the base image |

## Subdirectories
| Directory | Purpose |
|---|---|
| `base-archlinux/` | Base CI image recipe for Arch Linux. The `Containerfile` holds the digest-pinned `FROM` line; the `images` job of `release.yml` reads that line, and Dependabot updates it |
| `base-debian-trixie/` | Base CI image recipe for Debian 13 (trixie). The `Containerfile` holds the digest-pinned `FROM` line; the `images` job of `release.yml` reads that line, and Dependabot updates it |
| `base-fedora-43/` | Base CI image recipe for Fedora 43. The `Containerfile` holds the digest-pinned `FROM` line; the `images` job of `release.yml` reads that line, and Dependabot updates it |
| `gnome-session/` | Headless GNOME Shell (Wayland) session (see `gnome-session/AGENTS.md`) |
| `kwin-session/` | Headless `kwin_wayland` session (see `kwin-session/AGENTS.md`) |
| `weston-session/` | Headless weston session (see `weston-session/AGENTS.md`) |
| `xfce-session/` | Xorg dummy plus `xfce4-session` (see `xfce-session/AGENTS.md`) |
| `test-debian-trixie/` | `Containerfile` of the local Debian test image that the mise tasks build and run (no AGENTS.md) |

## For AI Agents

### Working In This Directory
- The package lists of the builds are not defined here: they come from `.github/actions/install-distro-packages/install.sh`.
- Base image digests and the dated package snapshots (Debian `snapshot.debian.org`, Arch archive) are bumped together; Fedora is pinned by its base digest only (see the header of `provision-ci-image.sh`).
- Session entrypoints run `"$@"` inside a private display or bus and must not touch a host display, bus or home.
- `base-archlinux/`: Keep the `FROM` line digest-pinned (`@sha256:...`); `packages/release/base-images.sh` parses it. Packages are installed by `provision-ci-image.sh`, not in this file.
- `base-debian-trixie/`: Keep the `FROM` line digest-pinned (`@sha256:...`); `packages/release/base-images.sh` parses it. Packages are installed by `provision-ci-image.sh`, not in this file.
- `base-fedora-43/`: Keep the `FROM` line digest-pinned (`@sha256:...`); `packages/release/base-images.sh` parses it. Packages are installed by `provision-ci-image.sh`, not in this file.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
