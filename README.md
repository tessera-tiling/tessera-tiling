# Tessera

A tiling layout manager. Tessera tells your window manager where each window should go. It is not a window manager and never replaces yours: your panel, theme and window rules keep working. Pick one of the built-in layouts, write your own in JavaScript, and tune everything from a preferences window or a YAML file.

Tessera runs on Linux (GNOME, KDE Plasma, Xfce), macOS and Windows.

This repository holds the **releases** of Tessera and nothing else. The source code is in a private repository.

## Install

Download the file for your system from the [latest release](https://github.com/tessera-tiling/tessera-tiling/releases/latest), or follow the install guide for your system on the website:

**<https://tesseratiling.app>**

Each release lists:

- Linux: `.deb`, `.rpm`, Arch `.pkg.tar.zst`, `tar.gz`, AppImage and Flatpak bundle (x86_64 and aarch64 where built);
- macOS: a universal `.dmg`;
- Windows: `.msi` and `.zip` for x64 and arm64;
- `SHA256SUMS` with the checksum of every file.

Package-manager channels (Homebrew, AUR, Flathub, winget) are listed on the website only when their package for the current release has been tested.

## Documentation and support

- User guides: <https://tesseratiling.app>
- Release notes: on each [release](https://github.com/tessera-tiling/tessera-tiling/releases)
- Bug reports and questions: open an [issue](https://github.com/tessera-tiling/tessera-tiling/issues) in this repository. Say your system, desktop and Tessera version (`tessera --version`).
- Security reports: do not open a public issue. Write to <contact@tesseratiling.app> and describe the problem; share details only after a private channel is agreed.

## License

Tessera is free to use under the Tessera End User License Agreement. It is not open source. See [LICENSE](LICENSE); the text is also in every package.
