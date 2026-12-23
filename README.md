<h1 align="center">
  <a href="https://github.com/tessera-tiling/tessera-tiling">
    <img height="120" alt="Tessera" src="crates/tessera-ui/assets/icons/app.tesseratiling.Tessera.svg">
  </a>
  <br>
  Tessera
  <br>
  <a href="https://github.com/tessera-tiling/tessera-tiling/actions/workflows/ci.yml">
    <img alt="CI" src="https://github.com/tessera-tiling/tessera-tiling/actions/workflows/ci.yml/badge.svg">
  </a>
  <a href="LICENSE">
    <img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg">
  </a>
  <img alt="Rust 1.100+" src="https://img.shields.io/badge/rust-1.100%2B-orange.svg">
  <img alt="Platform: Linux, macOS, Windows" src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-informational.svg">
  <img alt="Status: in development" src="https://img.shields.io/badge/status-in%20development-yellow.svg">
</h1>

A tiling layout manager. It asks your window manager or compositor to arrange your windows and never replaces it.

<p align="center">
  <img width="19%" alt="tall layout" src="crates/tessera-ui/assets/layouts/tall.svg">
  <img width="19%" alt="wide layout" src="crates/tessera-ui/assets/layouts/wide.svg">
  <img width="19%" alt="grid layout" src="crates/tessera-ui/assets/layouts/grid.svg">
  <img width="19%" alt="bsp layout" src="crates/tessera-ui/assets/layouts/bsp.svg">
  <img width="19%" alt="middle-wide layout" src="crates/tessera-ui/assets/layouts/middle-wide.svg">
</p>

Tessera watches the windows of your session and tells the window manager where
each one should go. It is **not** a window manager and never competes with yours:
your panel, theme and window rules keep working. Pick one of 20 built-in layouts,
write your own in JavaScript, and tune everything from a preferences window (GTK 4 or
libadwaita, or Qt on KDE) or a YAML file.

The preferences window has nine pages, in this order: **Tessera** (Application, AI agents),
**Organization** (Workspaces and windows, Layouts, Rules, Spacing), **Input** (Shortcuts,
Mouse) and, last and without a group title, **About and diagnostics**.

> [!IMPORTANT]
> Tessera is in development. The XFCE on X11 (Xfwm4), GNOME, KDE Plasma, macOS and
> Windows backends are verified.

## Install

Prebuilt packages are published as releases at https://github.com/tessera-tiling/tessera-tiling/releases (see https://tesseratiling.app). To build from source you need Rust 1.100+ and, on
Linux, the GTK 4.18+ development files.

```sh
git clone https://github.com/tessera-tiling/tessera-tiling.git
cd tessera-tiling
cargo build -p tessera-app -p tessera-ui-plugin-gtk
TESSERA_UI_PLUGIN_DIR="$PWD/target/debug" target/debug/tessera
```

The GTK interface is a run-time plugin (`libtessera_ui_plugin_gtk.so`). The `tessera`
binary links no UI toolkit. A plain `cargo run` builds only the binary, which then
reports that no interface provider is available. The plugin directory must not be
writable by group or others. Without `TESSERA_UI_PLUGIN_DIR`, Tessera looks in
`/usr/lib/tessera`. The [install guide](https://tesseratiling.app/en/docs/install/) has the details.

## Verify a download

```sh
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify SHA256SUMS -R tessera-tiling/tessera-tiling
```

The attestation proves that `SHA256SUMS` was produced by this repository's release workflow.

Run-time minimums: GTK 4.18 and libadwaita 1.5 for the GTK interface; Qt 6.11.2,
KDE Frameworks 6.29 and Kirigami 6.29 for the Qt interface. The packages are tested
on Ubuntu 26.10. Ubuntu 24.04 ships GTK 4.14 and is not supported.

Try it in a disposable session first, not over unsaved work. See the
[install guide](https://tesseratiling.app/en/docs/install/) for packages,
dependencies and desktop integration.

## Documentation

Everything else lives in the [documentation](https://tesseratiling.app):

- [User guide](https://tesseratiling.app/en/docs/user-guide/): daily use, shortcuts, tray, diagnostics
- [Layouts](https://tesseratiling.app/en/docs/layouts/) and [custom layouts](https://tesseratiling.app/en/docs/custom-layouts/)
- [Configuration](https://tesseratiling.app/en/docs/configuration/)
- [Troubleshooting on XFCE](https://tesseratiling.app/en/docs/troubleshooting-xfce/)
- [Platform support](https://tesseratiling.app/en/docs/support/)
- [AI agents (MCP)](https://tesseratiling.app/en/docs/ai-agents/): optional, off-by-default MCP server for AI agents

## Contributing

Contributions are welcome. Ask questions and report bugs on the
[issue tracker](https://github.com/tessera-tiling/tessera-tiling/issues), and read
[AGENTS.md](AGENTS.md#commits) before opening a pull request. Please follow the
[Code of Conduct](CODE_OF_CONDUCT.md). To report a vulnerability, see
[SECURITY.md](SECURITY.md).

## License

The core of Tessera is free software under the [GNU General Public License, version 3 or later](LICENSE), with the [additional permission](LICENSE-EXCEPTION.md) for the Microsoft Windows App SDK. The folder [crates/tessera-pro](crates/tessera-pro/README.md), Tessera Pro, is not under the GPL: its source is under the [Elastic License 2.0](crates/tessera-pro/LICENSE), which lets you read, use, change and pass it on, but not change or go around the license key functionality, or offer it as a hosted service. The official binaries are covered by the [Tessera End User License Agreement](crates/tessera-pro/EULA.txt); for the core inside them, the GPL prevails. Third-party components keep their own licenses, listed in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) and in the About window. The GNOME Shell extension and the KWin script are GPL-2.0-or-later.
