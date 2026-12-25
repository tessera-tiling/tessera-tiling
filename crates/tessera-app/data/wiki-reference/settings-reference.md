# Settings reference

Made from the code, version 0.1.0-alpha.4. Do not edit by hand.

This page lists each setting of `tessera.yml`, except the shortcuts. For the place of the file and for examples, see [[Configuration reference|configuration]]. For the shortcuts, see [[Shortcuts reference|shortcuts-reference]].

| Setting | Values | Default | Description |
| --- | --- | --- | --- |
| `window-max-count` | whole number, 0 to 4294967295 | `0` | Maximum number of windows on each monitor of a workspace; 0 means unlimited. |
| `tiling-enabled` | `true`, `false` | `true` | Whether automatic window tiling management is active. |
| `layouts` | list | `["tall", "wide", "maximized", "column"]` | Ordered list of layout algorithm keys cycled through by the user. |
| `window-margins` | `true`, `false` | `false` | Whether tiled windows maintain outer margin spacing between them. |
| `smart-window-margins` | `true`, `false` | `false` | Whether window margins only apply when more than one window is visible. |
| `window-margin-size` | whole number, 0 to 4294967295 | `0` | Gap between tiled windows in pixels when window-margins is enabled. |
| `window-minimum-width` | whole number, 0 to 4294967295 | `0` | Minimum width for tiled windows in pixels; 0 disables the limit. |
| `window-minimum-height` | whole number, 0 to 4294967295 | `0` | Minimum height for tiled windows in pixels; 0 disables the limit. |
| `floating` | list | `[]` | Applications or window title patterns that float instead of tiling. |
| `floating-is-blacklist` | `true`, `false` | `true` | Whether the floating rules list acts as a blacklist (true) or whitelist (false). |
| `float-small-windows` | `true`, `false` | `true` | Whether windows smaller than small-window-size float automatically. The size judged is the one a window has on its own, never the tile Tessera gave it. |
| `small-window-size` | whole number, 1 to 4096 | `500` | Size threshold in pixels for float-small-windows; 0 reads as the default 500. |
| `screen-padding-top` | whole number, 0 to 4294967295 | `0` | Padding in pixels between the top screen edge and the tiling area. |
| `screen-padding-right` | whole number, 0 to 4294967295 | `0` | Padding in pixels between the right screen edge and the tiling area. |
| `screen-padding-bottom` | whole number, 0 to 4294967295 | `0` | Padding in pixels between the bottom screen edge and the tiling area. |
| `screen-padding-left` | whole number, 0 to 4294967295 | `0` | Padding in pixels between the left screen edge and the tiling area. |
| `hud-duration-ms` | whole number, 600 to 5000 | `1200` | How long the HUD stays on screen, in milliseconds. A value outside the limits is reported and read as 1200. |
| `centered-max-width-percent` | whole number, 30 to 100 | `60` | Widest share of the area, in percent, that a lone window takes in the centered layout. |
| `adaptive-column-min-width-mm` | whole number, 150 to 800 | `300` | Narrowest column, in millimetres, that the adaptive-columns layout makes. |
| `window-resize-step` | number, 1 to 100 | `5.0` | Percentage step for keyboard window resize operations. |
| `notify-new-version` | `true`, `false` | `false` | Check the public release list once a day and announce newer versions on this machine. |
| `mouse-follows-focus` | `true`, `false` | `false` | Whether the mouse cursor moves to the center of the newly focused window. |
| `focus-follows-mouse` | `true`, `false` | `false` | Whether moving the mouse over a window shifts active focus to it. |
| `mouse-swaps-windows` | `true`, `false` | `true` | Whether dragging a window onto another swaps their positions in the layout. |
| `mouse-resizes-windows` | `true`, `false` | `true` | Whether dragging window borders resizes tiled window panes. |
| `enables-layout-hud` | `true`, `false` | `true` | Whether the layout HUD overlay appears when cycling or selecting layouts. |
| `enables-layout-hud-on-space-change` | `true`, `false` | `true` | Whether the layout HUD overlay appears when switching workspaces. |
| `enables-window-count-hud` | `true`, `false` | `false` | Whether the layout HUD overlay shows the count of managed windows. |
| `debug-layout-info` | `true`, `false` | `false` | Whether verbose layout geometry information is logged. |
| `restore-layouts-on-launch` | `true`, `false` | `true` | Whether last-used layout assignments per output are restored at startup. |
| `independent-layouts-per-output` | `true`, `false` | `false` | Whether each output has a layout of its own; false shows one layout on every output. |
| `layout-suggestions` | `true`, `false` | `true` | Whether a layout is suggested, never applied, for an output whose shape suits one. |
| `active-layout` | text | none | Layout in use, for example wide. Tessera saves it, so that the next start resumes on it and the layouts cycle keeps its order. Empty or absent means the first layout of the cycle. A layout outside the cycle is used as it is. A key this build does not know is reported, kept in the file, and read as the first layout of the cycle. A value that is not text is reported, kept, and read as empty. |
| `new-windows-to-main` | `true`, `false` | `false` | Whether newly opened windows are inserted into the main pane. |
| `follow-space-thrown-windows` | `true`, `false` | `true` | Whether workspace focus follows windows sent to another workspace. |
| `follow-monitor-thrown-windows` | `true`, `false` | `false` | Whether focus follows a window moved to another monitor. |
| `return-windows-with-monitor` | `true`, `false` | `true` | Whether windows return to their places when a monitor returns. |
| `disable-padding-on-builtin-display` | `true`, `false` | `false` | Whether screen padding is skipped on the internal laptop screen. |
| `hide-menu-bar-icon` | `true`, `false` | `false` | Whether the Tessera icon in the system tray or menu bar is hidden. |
| `ignore-menu-bar` | `true`, `false` | `false` | Whether panels and docks are ignored, so that tiled windows can use their space. |
| `language` | `auto`, `de`, `en`, `es`, `fr`, `it`, `ja`, `ko`, `pt-BR`, `ru`, `zh-CN` | `auto` | Interface language. TESSERA_LANG wins over this setting. auto takes the first of the system's preferred languages that Tessera has, or English. An unknown value is reported, kept, and read as auto. |
| `ui-style` | `auto`, `gtk`, `adwaita`, `qt`, `appkit`, `winui`, `iced` | `auto` | Look of the interface. auto lets the session choose the best available provider; any other value names a provider. TESSERA_UI wins over this setting. An unknown or unavailable value is reported and read as auto. A change applies at the next start. |
| `theme` | `auto`, `light`, `dark` | `auto` | Light or dark appearance: auto follows the system; an unknown value is reported, kept, and read as auto. |
| `accent-follow` | `true`, `false` | `true` | Whether Preferences paints the system accent (true) or the colour of accent-color (false). |
| `accent-color` | text | none | User accent for Preferences as #rrggbb; empty means the system accent. Used only while accent-follow is false; an invalid value is reported, kept, and read as empty. |
| `notification-style` | `system`, `hud` | `system` | Notification mechanism for user feedback (system or hud). |
| `window-decorations` | `keep`, `hide-tiled` | `keep` | Window-manager title bars and borders: keep them on every window, or hide them on tiled windows (floating windows keep theirs). |
| `overflow-policy` | `move-to-output`, `float`, `shrink-neighbors`, `minimize` | `move-to-output` | What Tessera does with a window that does not fit its place in the layout. move-to-output tiles it on another monitor that has room, or floats it when none has. float takes it out of the layout. shrink-neighbors shrinks the windows around it, or floats it when that is not enough. minimize minimizes it. |
| `overflow-hud-warning` | `true`, `false` | `false` | Whether a HUD alert is displayed when the overflow policy triggers. |
| `per-workspace-layouts` | `true`, `false` | `true` | Whether each global workspace remembers its selected layout. |
| `window-sessions-launch` | `true`, `false` | `true` | Whether restoring a window session starts the installed applications that are not running. |
| `mcp-enabled` | `true`, `false` | `false` | Whether the embedded MCP server accepts AI agents. An agent can see the desktop and, in control mode, change it. The `tessera mcp` bridge the agent runs is built for Linux, macOS and Windows. |
| `mcp-mode` | `read-only`, `control` | `read-only` | What an MCP agent may do. read-only inspects windows. control can also switch layouts, resize the main pane and turn tiling on or off. It can move, focus, swap, float and stick windows too. |
| `mcp-allowed-tools` | list | `[]` | MCP tool names to expose; empty means every tool the mode allows. Never enables a tool the mode forbids. |
| `smart-gaps` | `off`, `single-tiled`, `single-or-zoomed` | `off` | When outer screen gaps collapse automatically (off, single-tiled, or single-or-zoomed). |
| `workspace-auto-back-and-forth` | `true`, `false` | `false` | Whether selecting the currently active workspace switches back to the previous workspace. |
| `tessera-output-layouts` | mapping | none | Map monitor names to layout keys. Use the name Tessera writes for the monitor, or a port such as DP-1. |
| `tessera-workspace-layouts` | mapping | none | Map of global workspace indices to their selected layout keys. |
| `tessera-desktops` | mapping | none | Map of desktop identifiers to workspace numbers, written by Tessera on Windows. It belongs to this computer and is never synced. |
| `tessera-outputs-on-every-workspace` | list | none | Outputs that show the same windows on every workspace, written by Tessera. It belongs to this computer and is never synced. |
| `topology-profiles` | mapping | none | Map of the connected outputs, joined with +, to the gap, main pane ratio, layout memory and scope last used with them, written by Tessera. It belongs to this computer and is never synced. |
| `tessera-layout-suggestions` | mapping | none | Layout suggestions you dismissed, for each monitor. Tessera writes this setting itself. |
| `workspace-assignments` | list | none | Ordered window rules assigning newly observed windows to workspaces. |
| `presets` | mapping | none | Named workspace layout presets storing layout, ratio, main pane count, splits, and weights. |
| `session-shortcuts` | mapping | none | Local shortcuts keyed by saved window session name. |
| `sync-local-keys` | list | none | Synced keys this machine keeps to itself: neither exported to nor imported from the sync folder. |
| `profiles` | list | none | Context profiles: conditions on outputs, time, focused application and network, and the base values each replaces while active. |
