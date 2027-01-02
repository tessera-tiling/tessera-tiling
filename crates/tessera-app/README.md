# tessera-app

The composition root: it loads configuration, selects the backend session, and
runs the single-instance application of the UI provider the registry of
`tessera-ui` selects. The binary links no UI toolkit; GTK and libadwaita come
from the run-time plugin `tessera-ui-plugin-gtk`
(`libtessera_ui_plugin_gtk.so`, built on `tessera-ui-gtk`).

## Running

```sh
cargo build -p tessera-app -p tessera-ui-plugin-gtk
TESSERA_UI_PLUGIN_DIR="$PWD/target/debug" target/debug/tessera
TESSERA_UI_PLUGIN_DIR="$PWD/target/debug" target/debug/tessera --preferences  # show the preferences window
TESSERA_UI_PLUGIN_DIR="$PWD/target/debug" target/debug/tessera --autostart    # controller only, no window
```

Plain `cargo run` builds only the binary; without the plugin it reports that
no interface provider is available. Without `TESSERA_UI_PLUGIN_DIR`, Tessera
looks in `/usr/lib/tessera`. The plugin directory must not be writable by
group or others. See [the install guide](https://tesseratiling.app/en/docs/install/).

`tessera` is the installed binary name.

## Configuration

Tessera reads and writes its YAML configuration document in one place on every
system: `$XDG_CONFIG_HOME/tessera/tessera.yml` when that variable is an absolute
path, else `~/.config/tessera/tessera.yml`. The custom layouts folder is beside it.

A start of the desktop program that finds no file there moves `tessera.yml`, the
custom layouts and the first start records once from the former folder (macOS
`~/Library/Application Support/Tessera`, Windows
`%APPDATA%\Tessera`). A linked file stays a link; behind a linked folder the files
stay and are linked. With a file in both places the new one is used and the log
names both. A command never moves them: until that start it reads the former
file. State, the licence and logs stay in the system's own folders.

A missing file is not a failure: the application starts with built-in defaults
and prints one localized informational diagnostic. An unreadable or malformed
file is a startup failure and prints a localized error with the offending
detail.

## Language

The language is the first link that answers: `TESSERA_LANG`, then the
`language` preference (Preferences → Application → Language, or `language:` in the
configuration file; `language: auto`, the default, skips it), then `LC_ALL`,
`LC_MESSAGES` and `LANG`, then English. Blank links are skipped. Accepted
`TESSERA_LANG` values are the shipped languages and their regional variants
(`es`, `es_MX`, `pt_PT`, `zh_SG`), plus `C`/`POSIX` for English; any other
value but `auto` falls back to English and produces a localized warning.
`--help`, `--version`, and fatal startup errors follow the environment only.

- `TESSERA_LANG` accepts the shipped languages and their regional variants,
  plus `C`/`POSIX`. Any other value falls back to English and produces a
  localized warning; it does not pass on to the next link. `auto` (any case)
  is the same as leaving it unset.
- `language` is `auto` (the default) or a shipped locale (`en`, `pt-BR`, `es`,
  `fr`, `de`, `it`, `ru`, `zh-CN`, `ja`, `ko`). An unknown value is reported,
  kept in the file, and passes on to the POSIX variables like `auto`; a blank
  value is `auto`, without a report.
- The file is read after the command line: `--help`, `--version` and any error
  raised before the load use the environment alone. After it, the controller,
  its fatal errors, the tray, the HUD, the preferences window and
  `--debug-info` use the configured language
  (`tessera_app::wiring::apply_configured_language`). A reload (`SIGHUP`)
  works the language out again and switches to a changed answer
  (`tessera_app::wiring::reload_configuration`).

## Desktop and autostart entries

`crates/tessera-app/data/` ships two freedesktop entries; both carry the same
the desktops whose support profile is verified (today XFCE only), and neither
starts a panel applet or a second window manager:

| File | Purpose | Command |
|---|---|---|
| `crates/tessera-app/data/app.tesseratiling.Tessera.desktop` | Application-menu entry; opens preferences | `tessera --preferences` |
| `crates/tessera-app/data/app.tesseratiling.Tessera-autostart.desktop` | XDG autostart; starts one controller | `tessera --autostart` |

Install them where the session looks for them, for example:

```sh
install -Dm644 crates/tessera-app/data/app.tesseratiling.Tessera.desktop \
  ~/.local/share/applications/app.tesseratiling.Tessera.desktop
install -Dm644 crates/tessera-app/data/app.tesseratiling.Tessera-autostart.desktop \
  ~/.config/autostart/app.tesseratiling.Tessera-autostart.desktop
```

On Linux, a second Tessera start leaves the running controller in charge.
If you run `tessera --preferences`, the existing controller opens or raises
Preferences. If the request is refused, the command fails without starting
another controller.

## Tests

```sh
cargo test -p tessera-app
```

`tests/startup.rs` is headless: locale precedence and fallback, XDG
configuration-path resolution, localized fatal messages, startup-argument
parsing, and the shipped desktop entries. Tests that build a GTK application
live in `crates/tessera-ui-gtk-toolkit/tests/`; they need an X display (a virtual Xvfb
with xfwm4 is enough) and a D-Bus session.
