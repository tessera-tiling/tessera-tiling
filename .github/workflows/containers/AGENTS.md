# .github/workflows/containers

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Recipes for the CI images: three digest-pinned distribution base images (Containerfiles) and four session images that run a private desktop or compositor so backend tests never touch a host display, bus or session.

## Key Files
| File | Description |
|---|---|
| `install-rust.sh` | Installs the toolchain named by `rust-toolchain.toml` with a `rustup-init` pinned by version and sha256 per architecture; exits 3 for an architecture without a pinned `rustup-init` |
| `provision-ci-image.sh` | Provisions a distribution image: build packages plus, for `LIBADWAITA=present`, the libadwaita runtime; or with `installation` only the tools of the installation test; usage `provision-ci-image.sh <distro> <present, absent or installation>` with `debian`, `fedora` or `arch`. Run by the Containerfiles and by the release build matrix |

## Subdirectories
| Directory | Purpose |
|---|---|
| `base-archlinux/` | `Containerfile` for the Arch base image (see `base-archlinux/AGENTS.md`) |
| `base-debian-trixie/` | `Containerfile` for the Debian 13 base image (see `base-debian-trixie/AGENTS.md`) |
| `base-fedora-43/` | `Containerfile` for the Fedora 43 base image (see `base-fedora-43/AGENTS.md`) |
| `gnome-session/` | Headless GNOME Shell (Wayland) session (see `gnome-session/AGENTS.md`) |
| `kwin-session/` | Headless `kwin_wayland` session (see `kwin-session/AGENTS.md`) |
| `weston-session/` | Headless weston session (see `weston-session/AGENTS.md`) |
| `xfce-session/` | Xorg dummy plus `xfce4-session` (see `xfce-session/AGENTS.md`) |
| `test-debian-trixie/` | `Containerfile` of the local Debian test image that the mise tasks build and run (no AGENTS.md) |

## For AI Agents

### Working In This Directory
- Package lists are not defined here: they come from `.github/actions/install-distro-packages/install.sh`.
- Base image digests and the dated package snapshots (Debian `snapshot.debian.org`, Arch archive) are bumped together; Fedora is pinned by its base digest only (see the header of `provision-ci-image.sh`).
- Session entrypoints run `"$@"` inside a private display or bus and must not touch a host display, bus or home.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
