<h1 align="center">
  <a href="https://tesseratiling.app">
    <img height="128" alt="Tessera" src="assets/icon.svg">
  </a>
  <br>
  Tessera
</h1>

<p align="center">
  <b>A tiling layout manager that tells your window manager where each window goes.</b><br>
  It never replaces your window manager: your panel, theme and window rules keep working.
</p>

<p align="center">
  <a href="https://github.com/tessera-tiling/tessera-tiling/releases"><img alt="Release" src="https://img.shields.io/github/v/release/tessera-tiling/tessera-tiling?include_prereleases&label=release&color=5fd6c8"></a>
  <img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-orange">
  <img alt="Platforms: Linux, macOS, Windows" src="https://img.shields.io/badge/platforms-Linux%20%C2%B7%20macOS%20%C2%B7%20Windows-informational">
  <a href="LICENSE"><img alt="License: Tessera EULA" src="https://img.shields.io/badge/license-Tessera%20EULA-blue"></a>
  <a href="https://tesseratiling.app"><img alt="Website" src="https://img.shields.io/badge/web-tesseratiling.app-5fd6c8"></a>
</p>

<p align="center">
  <img width="18%" alt="tall layout" src="assets/layouts/tall.svg">
  <img width="18%" alt="wide layout" src="assets/layouts/wide.svg">
  <img width="18%" alt="grid layout" src="assets/layouts/grid.svg">
  <img width="18%" alt="bsp layout" src="assets/layouts/bsp.svg">
  <img width="18%" alt="middle-wide layout" src="assets/layouts/middle-wide.svg">
</p>

<p align="center">
  <img width="88%" alt="The Layouts page of the Tessera preferences window on macOS" src="assets/screenshots/macos-layouts-dark.png">
</p>

## Why Tessera

- **Works with your desktop, not against it.** Tessera watches your windows and asks the window manager to move them. XFCE on X11 with xfwm4 is the first supported profile; GNOME, KDE Plasma, macOS and Windows are in development.
- **18 built-in layouts.** Main left, main top, columns, grid, binary space partition, fullscreen and more. Cycle them with a shortcut.
- **Write your own layout in JavaScript.** Custom layouts run in a sandboxed worker with no filesystem, environment or network access.
- **Tune everything.** A preferences window (GTK 4 or libadwaita, Qt on KDE, native on macOS and Windows) or a plain YAML file with a published JSON schema.
- **Ten languages.** English, Português (Brasil), Español, Français, Deutsch, Italiano, Русский, 简体中文, 日本語 and 한국어.

<p align="center">
  <img width="44%" alt="Tessera on macOS, Workspaces and windows page" src="assets/screenshots/macos-workspaces-dark.png">
  <img width="44%" alt="Tessera on XFCE, Workspaces and windows page" src="assets/screenshots/xfce-workspaces-light.png">
</p>

> [!IMPORTANT]
> Tessera is in **alpha**. Versions look like `0.1.0-alpha.1`, tags have no `v` prefix, and every release is marked as a pre-release. Expect rough edges.

## Install

Download the file for your system from the [latest release](https://github.com/tessera-tiling/tessera-tiling/releases), or follow the install guide for your system:

**<https://tesseratiling.app>**

| System | Files in each release |
| --- | --- |
| Linux | `.deb`, `.rpm`, portable `tar.gz`, AppImage, Flatpak bundle (x86_64 and aarch64 where built) |
| macOS | universal `.dmg` and `.zip` |
| Windows | `.msi` and `.zip` for x64 and arm64 |
| Everyone | the JSON schema of the configuration file, and `SHA256SUMS` with the checksum of every file |

Package-manager channels (Homebrew, Flathub, winget) are listed on the website only when their package for the current release has been tested. On Arch Linux, [`tessera-tiling-bin`](https://aur.archlinux.org/packages/tessera-tiling-bin) installs the released binaries and compiles nothing.

## Verify a download

```sh
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify SHA256SUMS -R tessera-tiling/tessera-tiling
```

The attestation proves that `SHA256SUMS` was produced by this repository's release workflow. When the release was signed with the release key, `SHA256SUMS.asc` is attached too. Windows builds are not signed, and macOS builds are ad-hoc signed and not notarized unless the release notes say otherwise.

## How a release is built

The [`Release`](.github/workflows/release.yml) workflow runs only when a maintainer starts it by hand. It reads the private source repository with a short-lived GitHub App token, builds every package on GitHub-hosted runners, and publishes the release here.

- The build jobs can only **read** the source.
- Only the last job can **write**: it creates the release commit and tag in the source repository, and attaches the files, their checksums and the attestation to the release.
- Build artifacts are deleted after one day.

## Documentation and support

- User guides: <https://tesseratiling.app>
- Release notes: on each [release](https://github.com/tessera-tiling/tessera-tiling/releases)
- Bug reports and questions: open an [issue](https://github.com/tessera-tiling/tessera-tiling/issues). Say your system, desktop and Tessera version (`tessera --version`).
- Security reports: do not open a public issue. Write to <contact@tesseratiling.app> and describe the problem; share details only after a private channel is agreed.

## License

Tessera is free to use under the Tessera End User License Agreement. It is not open source. See [LICENSE](LICENSE); the text is also in every package.
