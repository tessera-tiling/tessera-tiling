# Commands reference

Made from the code, version 0.1.0-alpha.4. Do not edit by hand.

This page lists each command of `tessera` and its options. Square brackets show what you can leave out. For examples, and for the commands `mcp` and `license`, see [[CLI and diagnostics|cli-and-diagnostics]].

## General options

| Option | Description |
| --- | --- |
| `--help`, `-h` | Print the command-line help and exit. |
| `--version`, `-V` | Print the version and exit. |
| `--preferences` | Open the preferences window. This is what running `tessera` without arguments does. |
| `--autostart` | Run in the background without opening a window. The autostart entry uses this. |
| `--preferences-window` | Open only the preferences window, as a client of the running Tessera. Tessera starts this process itself. |
| `--debug-info` | Print diagnostic information and exit. |
| `--include-apps` | With `--debug-info`, include the applications the report knows about. |
| `--log` | Enable verbose logging. |
| `--verbose`, `-v` | Enable verbose logging. |
| `--json` | Print the `--debug-info` report as JSON. |
| `--tiling-enabled` | Turn tiling on for this run, over the configuration file. |
| `--tiling-disabled` | Turn tiling off for this run, over the configuration file. |
| `--window-margins` | Use margins between windows for this run, over the configuration file. |
| `--no-window-margins` | Use no margins between windows for this run, over the configuration file. |
| `--window-max-count <window-max-count>` | Set the `window-max-count` setting for this run, over the configuration file. |
| `--window-margin-size <window-margin-size>` | Set the `window-margin-size` setting for this run, over the configuration file. |

## service

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera service install` | `[--json]` | Install the Tessera background service: a systemd user unit on Linux, a LaunchAgent on macOS. |
| `tessera service uninstall` | `[--json]` | Remove the background service. |
| `tessera service status` | `[--json]` | Say whether the background service is installed and running. |
| `tessera service start` | `[--json]` | Start the background service. |
| `tessera service stop` | `[--json]` | Stop the background service. |
| `tessera service enable` | `[--json]` | Start the background service at each login. |
| `tessera service disable` | `[--json]` | Do not start the background service at login. |
| `tessera service reload` | `[--json]` | Make the running Tessera read its configuration again. |
| `tessera service restart` | `[--json]` | Restart Tessera. This is the only `service` command that works on Windows. |

## debug

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera debug windows` | `[--include-unmanaged]` `[--redact-window-titles]` `[--json]` | Print the windows the window system reports. Field names and JSON keys are not translated, so bug reports read the same in every language. |
| `tessera debug apps` | `[--include-unmanaged]` `[--json]` | Print the applications the window system reports. |

## gnome-extension

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera gnome-extension install` | `[--yes]` | Install the Tessera extension for GNOME Shell. The command asks first; `--yes` gives the consent up front. |
| `tessera gnome-extension remove` | `[--yes]` | Remove the Tessera extension for GNOME Shell. The command asks first; `--yes` gives the consent up front. |
| `tessera gnome-extension status` |  | Say whether the extension is installed and matches this build. |

## kwin-script

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera kwin-script install` | `[--yes]` | Install the Tessera KWin script for KDE Plasma. The command asks first; `--yes` gives the consent up front. |
| `tessera kwin-script remove` | `[--yes]` | Remove the Tessera KWin script for KDE Plasma. The command asks first; `--yes` gives the consent up front. |
| `tessera kwin-script status` |  | Say whether the script is installed. |

## layout

The core build refuses these commands: `layout new`, `layout check`, `layout watch`. See [[Tessera Pro|tessera-pro]].

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera layout new` | `<slug>` `[--json]` | Needs Tessera Pro. Write a documented custom JavaScript layout template named `<slug>.js`. It never overwrites an existing file. The slug uses lowercase letters, digits, `-` and `_`. |
| `tessera layout check` | `<file>` `[--json]` | Needs Tessera Pro. Validate a custom layout against 1 to 8 synthetic windows. |
| `tessera layout watch` | `<file>` `[--json]` | Needs Tessera Pro. Check the layout whenever the file changes, and reload the running daemon when the edit is valid. |
| `tessera layout suggest` | `[--output <key>]` `[--apply]` `[--json]` | Show, for each monitor, its shape, whether its width is measured or estimated, and the layout Tessera suggests for it or why there is none. `--apply` applies the pending suggestion; nothing changes without it. |

## config

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera config doctor` | `[--json]` | Check the configuration file and report its diagnostics. |
| `tessera config diff` | `[--json]` | List the settings whose value differs from the built-in default. |

## sync

The core build refuses these commands: `sync status`, `sync set-folder`, `sync disable`, `sync now`, `sync resolve`. See [[Tessera Pro|tessera-pro]].

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera sync status` |  | Print whether configuration sync is on, the sync folder, this machine, the last export and import, the other machines seen and any conflict. It asks the running daemon. |
| `tessera sync set-folder` | `<path>` | Needs Tessera Pro. Sync the configuration through `<path>`, a folder another program, such as Syncthing or a cloud drive client, keeps in step between machines. The path must be absolute. |
| `tessera sync disable` |  | Stop syncing. Nothing in the sync folder is deleted. |
| `tessera sync now` |  | Needs Tessera Pro. Export this machine's configuration and import the other machines' at once. |
| `tessera sync resolve` | `<key>` `--take local\|remote` | Needs Tessera Pro. Settle a conflict on a setting or layout file by keeping this machine's value or the other machine's. |

## do

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera do` | `<action>` `[--json]` | Run an action, such as `cycle-layout` or `focus-cw`, on the running daemon. |

## profile

The core build refuses these commands: `profile list`, `profile status`, `profile use`, `profile auto`. See [[Tessera Pro|tessera-pro]].

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera profile list` | `[--json]` | List the context profiles of the running daemon. |
| `tessera profile status` | `[--json]` | Say which context profile is active and whether it was chosen by hand. |
| `tessera profile use` | `<name>` `[--json]` | Use the named profile until `profile auto`. |
| `tessera profile auto` | `[--json]` | Give the choice back to the profile conditions. |

## session

The core build refuses these commands: `session save`, `session restore`, `session list`, `session show`, `session delete`, `session rename`. See [[Tessera Pro|tessera-pro]].

| Command | Arguments and options | Description |
| --- | --- | --- |
| `tessera session save` | `<name>` `[--replace]` `[--json]` | Needs Tessera Pro. Save the open windows as a session. `--replace` overwrites a session of the same name. |
| `tessera session restore` | `<name>` `[--no-launch]` `[--json]` | Needs Tessera Pro. Put the windows of a session back and print what happened to each one. `--no-launch` places only the windows that are already open. The exit status is 5 when any window is not in place. |
| `tessera session list` | `[--json]` | List the saved window sessions with their window counts. |
| `tessera session show` | `<name>` `[--json]` | List the applications that one session places. |
| `tessera session delete` | `<name>` `[--force]` `[--json]` | Delete a session. `--force` removes a file that does not read. |
| `tessera session rename` | `<from>` `<to>` `[--json]` | Needs Tessera Pro. Rename a session. |
