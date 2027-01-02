# English messages for Tessera. English is the fallback locale and the source
# of truth for message ids; every shipped locale must define every id below.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = English

# The way text and controls run in this language: `ltr` or `rtl`. The layout
# resolves it from the negotiated locale, so a new catalog directory declares
# its own direction without a code change.
language-direction = ltr

ui-tray-state-on = Organization active
ui-tray-state-off = Organization disabled
ui-tray-organize = Arrange windows
ui-tray-give-permission = Give permission…
ui-tray-layout = Layout: { $layout }
ui-tray-layout-in = Layout in { $where }
ui-tray-profile = Profile
ui-tray-profile-automatic = Automatic
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = Organizing paused: Accessibility permission missing
ui-feedback-open-permissions = Give permission…
ui-tray-preferences = Preferences…
ui-tray-quit = Quit Tessera
ui-verbatim = { $value }
ui-tray-help = Help
ui-tray-about = About & Diagnostics
ui-tray-copy-report = Copy report
ui-tray-reset-layouts = Restore layouts from config…
ui-tray-relaunch = Restart Tessera
error-ui-clipboard-failed = could not copy the report to the clipboard ({ $reason })
error-ui-license-open-failed = could not open the license page ({ $reason })
error-ui-clipboard-no-display = could not copy the report to the clipboard: there is no display
error-ui-clipboard-not-kept = could not copy the report to the clipboard: the compositor did not keep the copied text
ui-tray-tooltip = Tessera: { $state }, layout { $layout }
ui-tray-tooltip-permission = Tessera: organizing paused, Accessibility permission missing
ui-tray-attention-name = { $label }. { $reason }
error-tray-unsupported = tray is not supported on platform: { $platform }
error-tray-service-unavailable = tray service unavailable: { $reason }
error-tray-spawn-failed = failed to spawn tray service: { $reason }

error-layout-empty-area = area is empty after applying margins
error-layout-invalid-main-pane-count = main pane count must be at least 1
error-layout-invalid-main-pane-ratio = main pane ratio must be a finite value between 0 and 1
error-layout-degenerate-geometry = area is too small for the requested layout
error-layout-floors-exceed-area = the windows do not fit the area at their minimum size
error-control-stored-no-room = the value is stored, but no window moved: the windows of the monitor do not fit


ui-workspace-name = Workspace { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = the configuration file is not valid YAML
error-config-unknown-layout = the configuration lists a layout this build does not provide
error-config-unsupported-key = Tessera does not know this setting
error-config-missing-file = no configuration file was found at the expected location
error-config-read-failed = the configuration file could not be read
error-config-save-failed = the configuration file could not be saved
error-config-serialize-failed = the configuration could not be turned back into a file
error-config-save-not-editable = the configuration file cannot be edited in place. Tessera left it unchanged
error-config-saved-unsynced = the configuration file was written, but its durability could not be confirmed. The written configuration is in effect
error-config-changed-during-save = the configuration file changed during the save. Nothing was written
error-config-invalid-regex = the window title regular expression pattern is invalid
error-config-invalid-workspace-assignment = a workspace assignment is malformed and was not applied
error-config-invalid-workspace-layout = a workspace layout option is out of range or malformed and was not applied
error-config-layout-workspace-index = a stored workspace layout is keyed by something other than a workspace number
error-config-layout-unknown = a stored workspace layout names the layout { $layout }, which this build does not provide
error-config-layout-missing = a stored workspace layout entry has no valid layout
error-config-layout-ratio = a stored workspace layout has a main pane ratio out of range: { $got }
error-config-layout-count = a stored workspace layout has a main pane count below 1: { $got }
error-config-layout-shape = a stored workspace layout entry must be a layout name or a mapping, found { $got }
error-config-layout-outputs-shape = the per-output layouts of a workspace must map output names to layouts, found { $got }
error-config-layout-splits-shape = the split positions of a workspace must map output names to lists, found { $got }
error-config-layout-splits-range = split positions must be whole numbers from { $low } to { $high }, found { $got }
error-config-layout-flips-shape = the flipped splits of a workspace must map output names to lists of true and false, found { $got }
error-config-legacy-glob-window-title = window title patterns require regular expressions. Update legacy glob patterns manually
error-config-unknown-language = the configuration names a language this build does not ship. Using the system language
error-config-unknown-preference-value = the configuration gives a setting an unknown value. Using its default
error-config-unknown-layout-shortcut = The shortcut { $field } requires a built-in layout.
error-config-invalid-shortcut = the shortcut configuration is invalid
error-config-invalid-chord-empty = the shortcut for { $field } has an empty modifier, key, or modifier group
error-config-invalid-chord-unknown-group = the shortcut for { $field } uses the undefined modifier group { $group }
error-config-invalid-chord-duplicate-group = the shortcut for { $field } uses the modifier group { $group } twice
error-config-invalid-chord-unknown-key = the shortcut for { $field } uses the undefined key { $key }
error-config-invalid-expected-mod-and-key = the shortcut for { $field } needs a modifier group and a key, both as text
error-config-invalid-expected-binding-value = the shortcut for { $field } must be false or a mapping with a modifier group and a key
error-config-invalid-extension-shadows-chord = the extra fields of { $field } must not use the names mod or key
error-config-invalid-expected-modifier-list = the modifier group { $field } must be a list
error-config-invalid-expected-modifier-strings = the modifier group { $field } must list only text values
error-config-invalid-default-binding-removed = the shortcut { $field } was removed. Disable it instead
error-config-invalid-unknown-command = { $field } is not a command this build provides
error-config-invalid-duplicate-chord = the shortcut for { $field } is already used by another command
error-config-invalid-expected-sequence = { $field } must be a list
error-config-invalid-expected-identity-or-mapping = each entry of { $field } must be an identifier or a mapping
error-config-invalid-expected-window-title-strings = the window titles in { $field } must be text
error-config-invalid-expected-window-title-sequence = the window titles in { $field } must be a list
error-config-invalid-expected-identity = each entry of { $field } needs an id or a non-empty identity
error-config-invalid-unrecognized-identity-keys = an entry of { $field } uses unknown identity keys ({ $found }). Accepted keys: { $accepted }
error-config-invalid-unmatched-extension-template = a rule in { $field } has extra fields and would be lost. Remove it explicitly first
error-config-invalid-preference-type = the setting { $field } has a value of the wrong type
error-config-invalid-preferences-unreadable = the { $field } settings cannot be read: { $detail }
error-config-invalid-percentage-out-of-range = the setting { $field } must be a percentage from { $min } to { $max }
error-config-invalid-null-value = the setting { $field } cannot be null
error-config-invalid-resize-step-refused = the setting { $field } does not accept a resize step
error-config-invalid-layouts-refused = the setting { $field } does not accept layouts
# --- Application startup and runtime diagnostics ---

error-app-config-path = the configuration file path could not be determined
error-app-config-migration = The configuration could not be moved to its new folder
error-app-config-load = the configuration file could not be loaded
error-app-config-save = the configuration file could not be saved
error-app-config-save-open = Could not save. The change applies now, and Tessera tries again. Reloading the configuration before then drops the change.
log-info-app-config-defaults = no configuration file was found. Using built-in defaults
log-info-app-config-migrated = configuration moved from { $from } to { $to }
log-info-app-config-linked = configuration linked from { $from } to { $to }
log-warning-app-config-duplicate = configuration found in { $former } and in { $current }: keeping the one in { $current }
log-warning-app-language-override = the requested language is not supported. Using English
error-app-backend = the window-management backend could not be initialized
error-app-backend-runtime = the window-management backend could not complete the operation
error-app-backend-unsupported = the window-management backend does not support this operation
error-app-output-without-window = that monitor has no window to focus
error-app-backend-unsupported-picker = window picker
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = the capability for this operation is not available in this session
error-app-backend-missing-operation = the window-management backend does not offer an operation that window organization needs
error-app-tiling-needs-permission = Tiling needs the Accessibility permission, which has not been granted yet.
error-app-kwin-service-name-taken = another process already owns app.tesseratiling.Tessera.KWin on the session bus, so the KWin script would talk to it instead of Tessera. Stop that process and restart Tessera
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = cannot connect to the X11 display
error-app-unavailable-x11-screen = the X11 setup lists no screen
error-app-unavailable-ewmh-atoms = the EWMH atoms could not be read
error-app-unavailable-wm-check-absent = no EWMH window manager is running
error-app-unavailable-wrong-wm = the window manager is { $found }, not { $expected }
error-app-unavailable-wm-query-failed = the window manager name could not be read: { $detail }
error-app-unavailable-gnome-extension = The GNOME integration is missing. Install it with `tessera gnome-extension install`, then log out and in again
error-app-unavailable-gnome-extension-incompatible = the GNOME Shell Wayland integration extension is incompatible: { $detail }
error-app-unavailable-gnome-extension-unverified = the GNOME Shell Wayland integration extension is not verified: { $detail }
error-app-gnome-extension-drifted = the installed GNOME Shell extension differs from the copy shipped with Tessera: { $detail }
error-app-gnome-extension-missing = the installed GNOME Shell extension was not found, so it cannot be compared with the shipped copy: { $detail }
error-app-gnome-extension-unreadable = the installed GNOME Shell extension cannot be read: { $detail }
error-app-unavailable-gnome-extension-refused-peer = the GNOME Shell Wayland integration extension refused this process as its controller: { $detail }
error-app-unavailable-kwin-script = The KDE Plasma integration is missing. Install it with `tessera kwin-script install`
error-app-unavailable-kwin-script-incompatible = the KWin Wayland integration script is incompatible: { $detail }
error-app-unavailable-kwin-peer-unverified = the caller of the KWin integration is not proven to be KWin: { $detail }
error-app-unavailable-missing-operation = the session lacks the { $operation } operation that window organization needs
error-app-unavailable-inspection-failed = the inspection session could not be opened: { $detail }
error-app-unavailable-win32-client = the Win32 client could not start: { $detail }
error-app-degraded-physical-outputs = Only physical display outputs are available. Logical monitor grouping is unavailable.
error-app-degraded-shortcut-inventory = xfconf-query is absent: occupied XFCE shortcuts cannot be read
error-app-degraded-accessibility-permission = macOS Accessibility permission not granted: windows cannot be moved or resized
error-app-degraded-drag-drop-polled = window drag tracking is less efficient on this display
error-app-degraded-kwin-script-drifted = the installed KWin script is from another version of Tessera: tiling works, and updating the script adds the missing functions, such as windows that return to their monitor on another port
error-app-degraded-gnome-extension-drifted = the installed GNOME Shell extension is from another version of Tessera: tiling works, and updating the extension and logging in again adds the missing functions, such as windows that return to their monitor on another port
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = { $operation } is not implemented by this adapter
error-app-unsupported-inspection-read-only = a read-only inspection session does not take snapshots
error-app-unsupported-output-not-connected = output { $output } is not connected
error-app-unsupported-undocumented-com = this is only reachable through undocumented COM interfaces, which Tessera does not use
error-app-unsupported-permission-required = needs a permission that has not been granted
error-app-unsupported-no-public-workspace-api = the platform has no public workspace API, and Tessera does not use private ones
error-app-unsupported-no-public-maximize-api = the platform has no public window-maximize API
error-app-unsupported-attribute-not-settable = { $attribute } is not settable on this window
error-app-unsupported-attribute-unsupported = { $attribute } is unsupported on this window
error-app-unsupported-platform-call = { $call } is unsupported (code { $code })
error-app-unsupported-not-applied = the operation was not applied ({ $reason })
error-app-operation-permission-required = the request was refused: a permission is required
ui-autostart-approval-title = Approval required in Login Items
error-app-autostart-requires-approval = Allow Tessera in System Settings › Login Items.
error-app-operation-request-failed = the request could not be delivered
error-app-autostart-failed = start at login could not be changed
error-app-operation-confirmation-timeout = the request was not confirmed before the deadline
error-app-operation-incomplete-observation = the request was only partly applied
error-app-operation-superseded = the request was replaced by a newer one
error-app-operation-external-change = the request was overtaken by another change
error-app-operation-decorations-refused = the title bar and border of this window cannot be changed
error-app-operation-window-fullscreen = a full-screen window cannot be moved or resized
error-app-operation-window-fixed = the window is fixed size and cannot be moved or resized
error-app-operation-extension-disabled = the window manager integration was disabled while the request was pending
error-app-operation-stale-epoch = the request belonged to an earlier connection to the window manager integration
error-app-operation-window-not-found = the window no longer exists
error-app-operation-workspace-not-found = the workspace does not exist
error-app-lifecycle = the application lifecycle could not be completed
error-app-decorations-restore = a window's title bar and border could not be restored
error-app-windows-not-back = not all windows are back in their place yet. A window of a slow application can still arrive
error-app-logging-init = the log output could not be started
error-app-command = the requested organization command could not be completed
error-command-unavailable = this build of Tessera does not include this command
error-app-application-id = the application has an unexpected application ID
error-app-already-running = Tessera is already running in this session
error-app-service-not-running = Tessera is not running in this session, so there is nothing to reload
error-app-not-running = Tessera is not running in this session. Start it and try again
error-app-starting = Tessera is still starting and could not run the command yet. Try again in a few seconds
error-app-awaiting-desktop = Tessera is not connected to the desktop yet, so it cannot arrange windows. It connects by itself; after a crash this can take half a minute. If it does not, run `tessera --debug-info` to see why
ui-app-reopen-forwarded = Tessera is already running. Opening Preferences in the running instance
error-app-usage = the command-line arguments are invalid
error-app-platform-unsupported = this platform does not support the requested feature
error-app-tray = the tray icon could not be shown
error-app-platform-unsupported-backend = this desktop session has no window-management backend
error-app-platform-unsupported-ui = this platform has no user interface provider
error-app-gui-exe-gui-only = this executable only starts Tessera. Use the tessera command for help and other commands
error-app-command-unknown-output = the requested organization command names an unknown output
error-app-command-no-window = there is no active window to act on
error-app-command-no-tiled-window = there is no organized window on the active output
error-app-command-no-output = no connected output matches the request
error-app-command-monitor-without-workspaces = this monitor shows the same windows on every workspace, so the window stays here
error-app-command-unsupported = this command is not supported on this platform
error-app-command-invalid-value = the command was given a value Tessera cannot use
error-app-command-geometry-refused = the layout cannot fit the windows in the available area
error-app-relaunch-current-exe = the running executable's path could not be read
error-app-relaunch-exec = Tessera could not restart itself
error-app-not-debug-mode = this command is not a diagnostic mode
error-service-unit-status = systemd reported an unexpected service status
error-service-timeout = the service manager did not answer in time
cli-debug-info-config-missing = missing
cli-debug-info-config-loaded = loaded, { $diagnostics ->
        [one] { $diagnostics } diagnostic
       *[other] { $diagnostics } diagnostics
    }
cli-debug-info-config-invalid = invalid: { $error }
cli-debug-info-ui-provider-none = none ({ $error })
cli-debug-info-ui-override-unused = { $forced } not used
cli-debug-info-monitor-primary = (primary)
cli-debug-info-desktops = { $count } (current { $current })
cli-debug-info-desktops-unavailable = unavailable (this system has no desktops API)
cli-debug-info-hidden-controls-none = none
cli-debug-info-not-implemented = not implemented by this adapter
cli-debug-info-stage-manager = Stage Manager is on: windows hidden in other stages may be missing from the tiling.
cli-debug-info-ui-provider = the user interface uses the { $provider } provider
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] the user interface fell back to the { $provider } provider
       *[other] { $forced } could not be used. The user interface fell back to the { $provider } provider
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    Usage: tessera [OPTIONS] [COMMAND]

    Options:
      -h, --help       Print this help message
      --version        Print version
      --preferences    Open preferences
      --autostart     Run in the background
      --debug-info    Print diagnostic information
      --log, -v       Enable verbose logging

    Commands:
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = the application could not start successfully
error-service-command = the service command could not be completed
error-service-entry-exec = the autostart entry has no usable Exec line
error-service-not-installed = the Tessera LaunchAgent is not installed. Run "tessera service install" first
cli-mcp-disabled = the MCP server is off. Set mcp-enabled: true in the configuration
cli-mcp-daemon-not-running = the Tessera daemon is not running or its MCP listener did not start, so there is nothing to connect to
cli-mcp-daemon-closed = the Tessera daemon closed the connection without answering. It may already serve its maximum number of MCP agents
cli-mcp-daemon-untrusted = the Tessera MCP socket is not trusted: its folder or the socket is not private to your user (owner or permissions), or another user's process answered. Nothing was relayed
error-service-exit-status = the service command exited with an error status
error-service-terminated = the service command was terminated before it finished
cli-service-status = Tessera LaunchAgent: { $plist ->
        [installed] installed
       *[missing] not installed
    }, { $state ->
        [running] loaded in launchd and running (pid { $pid })
        [loaded] loaded in launchd, stopped
       *[unloaded] not loaded in launchd, stopped
    }
cli-service-status-systemd = Tessera user service: { $unit ->
        [installed] installed
       *[missing] not installed
    }, { $enabled ->
        [enabled] enabled
       *[disabled] not enabled
    }, { $state ->
        [running] running
        [failed] failed
        [starting] starting
        [stopping] stopping
       *[stopped] stopped
    }
error-app-preferences-change = the preferences change could not be applied
error-app-preferences-partial = preferences are partially applied. The runtime or saved configuration may have changed
error-app-preferences-config = the preferences could not be applied to the configuration

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Tessera preferences
ui-section-layout = Layout
ui-section-scope = Organization scope
ui-section-arrangement = Arrangement
ui-section-shortcuts = Keyboard shortcuts
ui-section-actions = Actions
ui-label-layout = Default layout
ui-label-scope = Scope
ui-label-output = Output
ui-label-independent-per-output = One layout per monitor
ui-label-padding = Distance from screen edges
ui-label-padding-slider = Distance from the screen edges (slider)
ui-tooltip-padding = Same value on all four sides.
ui-disabled-padding-uneven = The four sides have different values. Change them one by one with “{ ui-label-padding-sides }”.
ui-label-padding-sides = Adjust each side
ui-tooltip-padding-sides = To leave room for a bar or panel on one side only.
ui-label-padding-each-side = Distance on each side
ui-label-padding-top = Top
ui-label-padding-right = Right
ui-label-padding-bottom = Bottom
ui-label-padding-left = Left
ui-label-hud-duration = Display duration
ui-label-hud-duration-slider = Display duration (slider)
ui-tooltip-hud-duration = From 600 to 5000 milliseconds.
ui-label-main-pane-count = Windows in main pane
ui-label-main-pane-ratio = Main pane size
ui-section-main-pane = Main pane
ui-label-small-window-threshold = Width and height smaller than
ui-tooltip-small-window-threshold = Both width and height must be below the value.
ui-disabled-small-window-threshold = Enable “{ ui-label-float-small-windows }” to set this limit.
ui-limit-minimum = The minimum is { $value }.
ui-limit-maximum = The maximum is { $value }.
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = windows
ui-unit-milliseconds = ms
ui-unit-percent = %
ui-caption-with-unit = { $label } ({ $unit })
ui-help-number-commit = Applies when you press Enter or leave the field.
ui-button-close = Close
ui-window-minimize = Minimize
ui-window-maximize = Maximize
ui-label-rule-app = Application
ui-action-scope-all-outputs = All outputs
ui-action-scope-output = One output
ui-action-scope-output-named = Output { $name }
ui-monitor-fallback-name = Monitor { $number }
ui-action-arrangement-shared = Shared layout across outputs
ui-action-arrangement-independent = Independent layout per output
error-ui-margin-invalid = Margins accept whole numbers from 0 to 4294967295.
error-ui-padding-invalid = The screen edges distance accepts whole numbers from 0 to 4294967295.
error-ui-main-pane-count-invalid = The main pane accepts 1 to 32 windows.
error-ui-main-pane-ratio-invalid = The main pane size accepts whole numbers from { $min } to { $max }.
error-ui-small-window-threshold-invalid = The small window threshold accepts whole numbers from { $min } to { $max }.
error-ui-shortcut-accelerator-invalid = Shortcuts need a modifier and a key, like <Alt>space.
error-ui-window-rule-invalid = Window rules are comma-separated non-empty patterns.
error-ui-accent-color-invalid = Colors are a # and six hexadecimal digits, like #336699.

ui-layout-tall = Main on left
ui-layout-tall-right = Main on right
ui-layout-wide = Main on top
ui-layout-two-pane = Two panes
ui-layout-two-pane-right = Two panes on right
ui-layout-three-column-left = Three columns on left
ui-layout-middle-wide = Main in center
ui-layout-three-column-right = Three columns on right
ui-layout-four-column-left = Four columns on left
ui-layout-four-column-right = Four columns on right
ui-layout-maximized = Maximized
ui-layout-column = Columns
ui-layout-row = Rows
ui-layout-floating = Floating
ui-layout-widescreen-tall = Main on left (ultrawide)
ui-layout-widescreen-tall-right = Main on right (ultrawide)
ui-layout-bsp = Binary split
ui-layout-grid = Grid
ui-layout-centered = Centered
ui-layout-adaptive-columns = Adaptive columns

hud-layout-changed = Layout: { $name }
hud-layout-changed-in = Layout: { $name } ({ $detail })
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = Layout
hud-scope-changed = Scope: { $name }
hud-arrangement-changed = Arrangement: { $name }
hud-geometry-adjusted = The window manager adjusted { $requested } to { $effective }
hud-geometry-rejected = The window manager rejected the geometry for { $layout }
hud-window-count = { $count ->
    [one] { $count } window
   *[other] { $count } windows
}
hud-window-not-placed = Could not place { $app }
hud-mcp-agent-changed = AI agents connected: { $count }

hud-window-title = Tessera HUD
ui-no-output = No output detected

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = Application
ui-header-desc-application = How Tessera presents itself: language, startup, icon and notices.
ui-tab-session = Areas and windows
ui-header-desc-session = What Tessera is organizing right now. Switch a workspace layout or move windows right here.
ui-header-desc-session-monitors = What Tessera is organizing on each monitor. Switch a layout or move windows right here.
ui-tab-layouts = Layouts
ui-tab-shortcuts = Shortcuts
ui-tab-mouse = Mouse

# General preferences pane
ui-label-window-margins = Use gaps between windows
ui-tooltip-window-margins = Turning off preserves your chosen size.
ui-label-window-margin-size = Gap size
ui-label-window-margin-size-slider = Gap size (slider)
ui-tooltip-window-margin-size = Size of the gaps between windows.
ui-label-smart-window-margins = Remove margins with a single window
ui-tooltip-smart-window-margins = Uses all the space when there is only one window.
ui-disabled-smart-window-margins = Enable “{ ui-label-window-margins }” to use this option.
ui-label-window-minimum-width = Minimum width
ui-tooltip-window-minimum-width = Minimum threshold for an arranged window. To float small windows, see { ui-tab-rules } → { ui-label-float-small-windows }.
ui-label-window-minimum-height = Minimum height
ui-tooltip-window-minimum-height = Minimum threshold for an arranged window.
ui-label-window-max-count = Maximum windows
ui-tooltip-window-max-count = Maximum number of arranged windows at once.
ui-label-new-windows-to-main = Open new windows in main pane
ui-tooltip-new-windows-to-main = New windows enter the main region of the layout.
ui-section-return-monitors = Monitors
ui-label-return-monitor = Bring windows back when a monitor returns
ui-return-monitor-workspace = Each open window goes back to the monitor, workspace and place it had.
ui-return-monitor-place = Each open window goes back to the monitor and place it had.
ui-label-follow-space-thrown-windows = Follow to destination workspace
ui-tooltip-follow-space-thrown-windows = When off, you stay where you are and the window moves on its own.
ui-tooltip-independent-per-output = When off, all monitors share the same layout.
ui-tooltip-independent-per-output-on = On, each monitor has its own layout.
ui-label-disable-padding-on-builtin-display = Remove padding on built-in display
ui-tooltip-disable-padding-on-builtin-display = Keeps the spacing on external monitors.
ui-label-restore-layouts-on-launch = Restore layouts on startup
ui-tooltip-restore-layouts-on-launch = Restores the arrangement from the last session.
ui-label-show-tray-icon = Show icon in system tray
ui-label-autostart = Start at login
ui-tooltip-show-tray-icon = Without the icon, open Tessera from the application menu.
ui-label-show-menubar-icon = Show icon in menu bar
ui-tooltip-show-menubar-icon = Without the icon, open Tessera from Finder or Spotlight.
ui-tooltip-autostart = Opens Tessera automatically when you log in to the desktop.
ui-label-ignore-menu-bar = Use area reserved by panels
ui-label-ignore-menu-bar-gnome = Use area reserved by GNOME panels
ui-label-ignore-menu-bar-plasma = Use area reserved by KDE panels
ui-label-ignore-menu-bar-xfce = Use area reserved by XFCE panels
ui-label-ignore-menu-bar-windows = Use area reserved by Windows panels
ui-tooltip-ignore-menu-bar = Windows may appear under system panels and bars.
ui-tooltip-ignore-menu-bar-macos = Can place windows under the menu bar and the Dock.
ui-label-enables-layout-hud = When switching layouts
ui-tooltip-enables-layout-hud = Shows the name and diagram of the chosen layout.
ui-label-enables-layout-hud-on-space-change = When switching workspaces
ui-tooltip-enables-layout-hud-on-space-change = Shows the name of the active workspace.
ui-label-enables-window-count-hud = Include window count
ui-tooltip-enables-window-count-hud = Adds the count to the notice.
ui-label-notification-style = Show notices in
ui-notification-style-system-help = They stay in the notification center.
ui-notification-style-system = System notifications
ui-notification-style-system-macos = macOS notifications
ui-notification-style-system-windows = Windows notifications
ui-notification-style-system-gnome = GNOME notifications
ui-notification-style-system-plasma = Plasma notifications
ui-notification-style-system-xfce = XFCE notifications
ui-notification-style-overlay-help = A brief card in the middle of the monitor, with the layout drawing.
ui-notification-style-hud = Heads-up display (HUD)
ui-label-language = Language
ui-tooltip-language = Automatic follows the system language.
ui-language-auto = Automatic (follow the system)
ui-label-theme = Theme
ui-description-theme = Follow system matches the system appearance.
ui-choice-theme-auto = Follow system
ui-choice-theme-light = Light
ui-choice-theme-dark = Dark
ui-label-accent-follow = Follow the system color
ui-description-accent-follow = Uses the operating system accent color. Turn off to pick a color.
ui-label-accent-color = Accent color
ui-description-accent-color-locked = Turn off “Follow the system color” to pick a color.
ui-description-accent-color = The color accents and previews use.
ui-label-window-decorations = Titlebars and borders
ui-window-decorations-keep = Keep on all windows
ui-window-decorations-hide-tiled = Hide on arranged windows
ui-window-decorations-hide-tiled-help = Arranged windows get the full space. Floating windows keep theirs.
ui-unavailable-workspace-move = This system offers no way to move a window to another workspace, so this is not available.
ui-workspace-assignments-unsupported = The window system gives Tessera no way to send a window to a workspace, so workspace assignments are not offered.
ui-decorations-refused-client-side = { $count ->
    [one] One organized window keeps its title bar: it draws its own title bar.
   *[other] { $count } organized windows keep their title bar: they draw their own title bar.
}
ui-decorations-refused-fullscreen = { $count ->
    [one] One organized window keeps its decorations while it is fullscreen. They are hidden later.
   *[other] { $count } organized windows keep their decorations while they are fullscreen. They are hidden later.
}
ui-decorations-refused-shaped = { $count ->
    [one] One organized window keeps its decorations: it has a custom shape, and the window manager never changes the decorations of such a window.
   *[other] { $count } organized windows keep their decorations: they have a custom shape, and the window manager never changes the decorations of such windows.
}
ui-decorations-refused-window-type = { $count ->
    [one] One organized window is of a type the window manager never decorates (desktop, dock or splash).
   *[other] { $count } organized windows are of a type the window manager never decorates (desktop, dock or splash).
}

# Layouts preferences pane
ui-label-add-layout = Add layout
ui-button-add-layout = Add layout…
ui-layouts-added = { $name } added to the end of the cycle.
ui-label-remove-layout = Remove { $name } from the cycle
ui-label-move-layout = Move { $name }
ui-layouts-move = Move…
ui-layouts-move-start = Move to start
ui-layouts-move-earlier = Move earlier
ui-layouts-move-later = Move later
ui-layouts-move-end = Move to end
ui-label-open-custom-layouts-folder = Layouts folder
ui-layouts-custom-error-title = Custom layout error
ui-button-open-custom-layouts-folder = Open folder
ui-button-relaunch-now = Restart now
ui-label-test-notification = Test notice
ui-help-test-notification = Shows a sample notice now, in the place chosen.
ui-button-test-notification = Test notice
ui-test-notification-message = Tessera notices look like this.
ui-label-window-resize-interval = Resize step
ui-tooltip-window-resize-interval = How much each shortcut expands or shrinks the main pane.
error-ui-window-resize-interval = Enter a percentage between 1 and 100.

# Floating preferences pane
ui-label-floating-is-blacklist = Unmatched windows
ui-label-float-small-windows = Float small windows
ui-tooltip-float-small-windows = Applies to any application. Both width and height must be below the threshold. The minimum to arrange is in { ui-tab-layouts } → Minimum width and height.

# Mouse preferences pane
ui-label-mouse-follows-focus = Move pointer to focused window
ui-tooltip-mouse-follows-focus = When switching windows with the keyboard, the pointer moves to its center.
ui-label-focus-follows-mouse = Focus window under pointer
ui-tooltip-focus-follows-mouse = Moving the mouse over a window changes where you type.
ui-label-mouse-swaps-windows = Swap positions when dragging a window
ui-tooltip-mouse-swaps-windows = Dropping onto another window swaps both.
ui-label-mouse-resizes-windows = Resize split when dragging an edge
ui-button-open-shortcuts = Open Shortcuts
ui-tooltip-mouse-resizes-windows = The split between windows follows your drag.
ui-diagram-mouse-follows-focus = The pointer jumps to the center of the activated window.
ui-diagram-focus-follows-mouse = The window under the pointer becomes the active one, without a click.
ui-diagram-mouse-swaps-windows = Two windows trade places.
ui-diagram-mouse-resizes-windows = The division between two windows moves.

# Debug preferences pane
ui-label-show-debug-info = Show debug info
ui-tooltip-show-debug-info = Extra technical details in the log.
ui-button-copy-debug-info = Copy report
ui-tooltip-copy-debug-info = Copy system, display and layout diagnostic data to the clipboard
ui-preferences-unconnected = These settings are not connected to this session yet. Changes cannot be saved.
error-ui-preference-number = Enter a whole number between 0 and 4294967295.
error-ui-adwaita-init-failed = libadwaita failed to initialize: { $reason }
error-notification-unsupported-platform = system notifications are not supported on this platform
error-notification-hud-unavailable = the HUD notification overlay is unavailable
error-notification-delivery-failed = failed to deliver notification ({ $reason })
error-notification-server-silent = the notification server did not answer the last delivery
ui-hint-screen-padding-asymmetric = The screen padding differs per side, so it is shown as configured and cannot be edited here. Edit the configuration file to change it.
ui-label-floating-applications = Application class patterns
error-ui-rule-empty = Enter a non-empty pattern and select an application before adding a title.
ui-debug-no-snapshot = No diagnostic snapshot has been provided by this session.
ui-feedback-retry = Try again
ui-feedback-retry-saved = Saved.
ui-change-no-answer = The session did not answer in time; the change was not applied.
ui-toast-tiling-on = Organization enabled.
ui-toast-tiling-off = Organization disabled.
ui-feedback-retry-failed = Still not saved.
ui-feedback-not-saved = Could not save
ui-feedback-not-saved-detail-hint = Your change is still on screen but has not been saved yet. The reason is in About & Diagnostics.
ui-feedback-not-saved-toast = Could not save. The change applies now but has not been written yet.
ui-feedback-rule-not-saved-toast = Could not save. The rules stay as they were.
ui-preference-draft-not-saved = Not saved or confirmed. This control's displayed value is an uncommitted draft.
ui-preference-pending = { $control }: { ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = Use GTK key combinations such as <Control><Alt>Return. Clear a field to disable the command.
ui-shortcut-disabled = Disabled
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = Shift
ui-key-super = Super
ui-key-win = Win
ui-key-space = Space
ui-key-return = Enter
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = Backspace
ui-key-delete = Delete
ui-key-insert = Insert
ui-key-home = Home
ui-key-end = End
ui-key-page-up = Page Up
ui-key-page-down = Page Down
ui-shortcut-change = Change
ui-shortcut-disable = Disable
ui-shortcut-dialog-restore = Restore default
ui-shortcuts-filter = Search shortcut
ui-shortcuts-filter-placeholder = E.g. layout or space
ui-shortcuts-group-layouts = Layouts
ui-shortcuts-group-windows = Windows
ui-shortcuts-group-monitors = Monitors
ui-shortcuts-group-areas = Workspaces
ui-shortcuts-group-session = Session
ui-shortcuts-group-conflicts = Conflicts
ui-shortcuts-not-registered-title = Shortcuts not registered
ui-shortcuts-not-registered = The shortcuts are not registered with the desktop, so conflicts could not be checked and the combinations may not work.
ui-shortcuts-integration-disconnected = The window manager integration is disconnected. Your changes are saved and the shortcuts will be registered again when it reconnects.
ui-shortcuts-filter-all = All
ui-shortcuts-filter-primary = Main
ui-shortcuts-filter-conflicts = Conflicts ({ $count })
ui-shortcuts-more = More…
ui-shortcuts-bases-title = Base combinations
ui-shortcuts-bases-summary = the modifiers that shortcuts share
ui-shortcuts-bases-hint = Each shortcut is a base combination plus one key. Changing a base combination changes every shortcut that uses it.
ui-shortcuts-base = Base combination { $number }
ui-shortcuts-base-uses = { $count ->
        [one] Used by { $count } shortcut.
       *[other] Used by { $count } shortcuts.
    }
ui-shortcuts-base-unset = Not set. Select the keys to create.
error-ui-modifier-group-empty = Base combination { $number } needs at least one key.
error-ui-modifier-group-in-use = Base combination { $number } is still used by shortcuts: { $count }.
error-ui-modifier-group-shift-only = A base combination needs Ctrl, Alt or Super.
ui-shortcuts-empty-title = No shortcut found
ui-shortcuts-empty-hint = Try another name or another key.
ui-shortcuts-bases-note = the modifiers shortcuts share
ui-shortcut-change-for = Change the shortcut for { $action }
ui-shortcut-disable-for = Disable the shortcut for { $action }
ui-shortcut-restore-default-for = Restore the default shortcut for { $action }
ui-shortcut-default-again = Back to the default shortcut, because another action uses the keys: { $names }
ui-shortcut-announce-set = Shortcut for { $action }: { $combination }
ui-shortcut-announce-disabled = Shortcut for { $action } disabled
ui-shortcut-collision-occupied = Already used by { $owner }.
ui-shortcut-collision-occupied-unknown = Already used by another application.
ui-shortcut-collision-duplicate = Another Tessera action uses the same combination.
ui-shortcut-holder-other-app = Another application
ui-shortcut-holder-tessera = Another Tessera action
ui-shortcut-collision-grabbed = Another application already holds this combination, so it does not work.
ui-shortcut-collision-system = macOS reserves this combination for a system shortcut, so it does not work.
ui-shortcut-collision-unmapped = The system does not recognize this key, so the shortcut does not work.
ui-shortcut-collision-absent = This key is missing from the current keyboard layout, so the shortcut does not work.
ui-shortcut-collision-unmodified = This key types text, so GNOME does not allow it as a global shortcut without Ctrl, Alt or Super. The entry stays in the configuration.
error-ui-shortcut-in-use = This combination is already used by { $owner }.
error-ui-page-control-untitled = The page could not be built again: the control { $control } has no title.
ui-command-cycle-layout = Cycle layout forward
ui-command-cycle-layout-backward = Cycle layout backward
ui-command-shrink-main = Shrink main pane
ui-command-expand-main = Expand main pane
ui-command-increase-main = More windows in the main pane
ui-command-decrease-main = Fewer windows in the main pane
ui-command-increase-window-max-count = Increase maximum window count
ui-command-decrease-window-max-count = Decrease maximum window count
ui-command-custom = Custom layout command { $number }
ui-command-focus-ccw = Focus previous window
ui-command-focus-cw = Focus next window
ui-command-focus-main = Focus main window
ui-command-focus-screen-ccw = Focus previous monitor
ui-command-focus-screen-cw = Focus next monitor
ui-command-swap-screen-ccw = Move window to previous monitor
ui-command-swap-screen-cw = Move window to next monitor
ui-command-swap-ccw = Swap with previous window
ui-command-swap-cw = Swap with next window
ui-command-swap-main = Swap with main window
ui-command-reevaluate-windows = Reorganize windows now
ui-command-throw-space-left = Move window to workspace on the left
ui-command-throw-space-right = Move window to workspace on the right
ui-command-throw-space = Move window to workspace { $number }
ui-command-focus-screen = Focus monitor { $number }
ui-command-throw-screen = Move window to monitor { $number }
ui-command-toggle-float = Float or organize the window
ui-command-toggle-sticky = Toggle sticky for focused window
ui-command-display-current-layout = Show current layout
ui-command-toggle-focus-follows-mouse = Toggle “activate the window under the pointer”
ui-command-toggle-tiling = Enable or disable window organization
ui-command-enable-tiling = Enable window organization
ui-command-disable-tiling = Disable window organization
ui-command-select-layout = Select { $layout } layout
ui-command-select-tall-layout = Use Main on left
ui-command-select-wide-layout = Use Main on top
ui-command-select-maximized-layout = Use Maximized
ui-command-select-column-layout = Use Columns
ui-command-relaunch = Relaunch Tessera

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = General
ui-nav-label-organization = Organization
ui-nav-label-input = Input
ui-nav-search-placeholder = Search
ui-nav-search-label = Search the preferences
ui-nav-sections-label = Sections
ui-nav-section-label = Section
ui-nav-back = Back
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = Undo
ui-nav-search-no-results = Nothing found.
ui-nav-search-no-results-hint = Try another word, or see in About & Diagnostics what this system allows.
ui-nav-search-nothing-found = Nothing found. Try another word, or see in About & Diagnostics what this system allows.
ui-nav-search-clear = Clear search
ui-nav-result-in-section = In { $section }
ui-nav-search-result-count = { $count ->
    [one] 1 result
   *[other] { $count } results
}
ui-footer-autosave-notice = Valid changes are saved automatically
# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = Your layout cycle and where each layout is used.
ui-header-desc-shortcuts = Every Tessera command can have a shortcut. Search by action or key; recording happens inline.
ui-header-desc-mouse = Each option explains what happens. Gestures have keyboard equivalents.

# Where an adjustment ends up
ui-destination-saved = Saved
ui-destination-session = This session
ui-destination-unavailable = Unavailable
ui-destination-saved-hint = This change is written to the configuration file and survives a restart.
ui-destination-session-hint = This change applies to the running session only and is forgotten on the next start.
ui-destination-unavailable-hint = This option cannot be changed yet, so it stays as it is.

# macOS Accessibility permission
ui-permissions-title = Permissions
ui-permission-accessibility-title = Accessibility
ui-permission-accessibility-purpose = Tessera needs Accessibility access to move and resize other apps' windows. Without it, no window is touched.
ui-permission-status = Status: { $state }
ui-permission-state-granted = Granted
ui-permission-state-denied = Not granted
ui-permission-state-revoked = Revoked
ui-permission-state-unknown = Unknown
ui-permission-granted = Permission granted
ui-permission-granted-tiling-on = Tessera is arranging your windows.
ui-permission-granted-tiling-off = Window organization is off. To turn it on, use the switch in the title bar.
ui-permission-revoked-hint = Access was withdrawn in System Settings. Window management is paused until it is granted again.
ui-permission-denied-hint = If you already allowed Tessera and access still shows as not granted, remove Tessera under Privacy & Security > Accessibility and add it again.
ui-permission-denied-hint-override = If you already allowed Tessera and access still shows as not granted, remove Tessera under Privacy & Security > System & App Protection Override and add it again.
ui-permission-request = Request access
ui-permission-open-settings = Open System Settings
ui-permission-benefit-arrange = Moves and resizes windows to match your layouts
ui-permission-benefit-no-recording = Never records your screen
ui-permission-benefit-local = Window information stays on your Mac

# Section groups and states
ui-section-mouse-focus = Focus & pointer
ui-section-mouse-movement = Dragging
ui-section-destination-group = { $title } ({ $destination })
ui-section-general-monitors = Monitors
ui-section-application-notifications = Notices
ui-section-application-language-look = Language & appearance
ui-section-application-startup-tray = Startup & tray
ui-section-spacing-between-windows = Between windows
ui-section-spacing-screen-edges = Screen edges
ui-section-spacing-usable-area = Usable area
ui-section-spacing-title-bars = Titlebars
ui-fold-more-options = More options
ui-fold-spacing-more-summary = Smart spacing, built-in display
ui-spacing-preview-description = Illustrative preview of the spacing
ui-spacing-preview-alt = Preview: { $layout } with a margin of { $gap } { $unit } and a border of { $edge } { $unit }
ui-hint-window-margin-stored = Kept at { $px } { $unit }. Applies again when margins are enabled.
ui-debug-report-settings = Settings
ui-section-debug-summary = Session
ui-section-debug-details = Report
ui-section-layouts-cycle = Your cycle
ui-section-layouts-initial = On startup
ui-section-layouts-new-windows = New windows and adjustments
ui-section-layouts-capacity = When windows do not fit
ui-section-layouts-monitors = Monitors
ui-section-layouts-custom = Custom layouts
ui-layouts-fold-new-windows = where they open and the shortcut step
ui-layouts-fold-capacity = limits and what to do
ui-layouts-fold-custom = scripts folder
ui-label-initial-layout = Initial layout
ui-tooltip-initial-layout = Used when there is no remembered layout.
ui-layouts-in-use = In use
ui-layouts-cycle-order = order of { $keys }
ui-layouts-add-row = + Add layout…
ui-section-layouts-available = Available layouts
ui-layout-in-cycle = Already in the layout cycle
ui-layout-mark-default = Default
ui-layout-preview-description = A schematic of the layout. It is not the applied window geometry.
ui-section-layouts-preview = Preview
ui-layouts-in-use-in = Active in { $areas }
ui-layout-tall-description = The main window stays on the left; remaining windows stack on the right.
ui-layout-tall-right-description = Main window on the right, the others stacked on the left.
ui-layout-wide-description = Main window on top, the others in a row below.
ui-layout-two-pane-description = Two windows side by side. The others stay behind the second.
ui-layout-two-pane-right-description = Main window on the right, all the others sharing the left side.
ui-layout-three-column-left-description = Main window in the left column, the others split between two columns.
ui-layout-middle-wide-description = The main window in the middle and the others in columns on both sides.
ui-layout-three-column-right-description = Main window in the right column, the others split between two columns.
ui-layout-four-column-left-description = Four columns, with the main window in the second one.
ui-layout-four-column-right-description = Four columns, with the main window in the third one.
ui-layout-maximized-description = One window at a time covers the whole screen.
ui-layout-column-description = Windows side by side; the main pane sets the width of the first ones.
ui-layout-row-description = Windows stacked; the main pane sets the height of the first ones.
ui-layout-floating-description = Tessera does not position windows in this layout.
ui-layout-widescreen-tall-description = Main windows as full-height columns on the left, the others stacked on the right.
ui-layout-widescreen-tall-right-description = Main windows as full-height columns on the right, the others stacked on the left.
ui-layout-bsp-description = Each new window splits the previous window's space in two.
ui-layout-grid-description = Every window gets an equal share of the screen.
ui-layout-centered-description = A lone window sits centered; more windows use the main area in the middle.
ui-layout-adaptive-columns-description = The number of columns follows the physical width of the monitor.
ui-section-empty-shortcuts = No shortcut is defined for this command.

# Diagnostics
ui-debug-refresh = Refresh diagnostics
ui-debug-refreshed = The snapshot was refreshed.
ui-debug-copy-confirmed = The report was copied to the clipboard.
ui-debug-privacy-warning = This report describes the running session: versions, environment, session state, window classes and geometry. It never includes window titles or absolute paths.
ui-debug-snapshot-missing = This session has not provided a snapshot yet.
ui-debug-snapshot-collected = Snapshot collected from the running session.
ui-debug-snapshot-failed = The snapshot could not be collected. The details below describe the interface instead.
ui-section-debug-problems = Issues
ui-section-debug-recovery = Recovery
ui-section-debug-advanced = Advanced log
ui-debug-recovery-relaunch-keeps = Keeps your settings and saved layouts. The windows return to their places, and Tessera organizes them again.
ui-debug-recovery-reset-layouts-keeps = Restores the layouts from the configuration file and arranges the windows again. Your settings and the file stay as they are.
ui-reset-layouts-confirm-title = Restore layouts?
ui-reset-layouts-confirm-body = The cycle and the workspace layouts return to what the configuration file defines. Rules and other preferences stay as they are.
ui-reset-layouts-confirm = Restore
ui-reset-layouts-cancel = Cancel
ui-reset-layouts-done = Layouts restored. Rules and other preferences were kept.
ui-debug-session-windows = Windows in this session: { $count }
ui-debug-session-row-layout = Layout
ui-debug-session-row-windows = Arranged windows
ui-button-debug-open-shortcuts = View in Shortcuts
ui-debug-conflicts-count = { $count ->
    [one] { $count } shortcut conflict
   *[other] { $count } shortcut conflicts
}
ui-debug-divergence-frame-mismatch = Window { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } is at { $observed } instead of { $requested }. { $exhausted ->
        [true] Tessera gave up after { $attempts ->
            [one] { $attempts } attempt
           *[other] { $attempts } attempts
        }.
       *[other] Attempt { $attempts }.
    }
ui-debug-divergence-still-mapped = Window { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } is still on screen although Tessera minimized it. { $exhausted ->
        [true] Tessera gave up after { $attempts ->
            [one] { $attempts } attempt
           *[other] { $attempts } attempts
        }.
       *[other] Attempt { $attempts }.
    }
ui-debug-divergence-wrong-workspace = Window { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } is on { $observed } instead of { $expected }. { $exhausted ->
        [true] Tessera gave up after { $attempts ->
            [one] { $attempts } attempt
           *[other] { $attempts } attempts
        }.
       *[other] Attempt { $attempts }.
    }
ui-debug-divergence-missing = Window { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } has a pending order but is no longer in the window list.
ui-debug-observation-stage-snapshot = Reading the window list failed: { $detail }
ui-debug-observation-stage-event-drain = Reading the window manager events failed: { $detail }
ui-debug-observation-stage-workspace-data = Reading the workspaces failed: { $detail }
ui-debug-observation-stage-active-window = Reading the active window failed: { $detail }
ui-debug-observation-stage-lock-modifier-masks = Reading the lock modifiers (Caps Lock, Num Lock) failed: { $detail }
ui-debug-observation-stage-window-metadata = Reading the class and type of a window failed: { $detail }
ui-debug-observation-stage-work-area = Reading the work area of a display failed: { $detail }
ui-debug-observation-stage-settle = Reading the answer to a geometry request failed: { $detail }
ui-debug-observation-stage-integration = The window-manager integration is unreachable and organization is suspended until it answers again: { $detail }
ui-debug-observation-stage-window-list = Tessera has Accessibility access but could not read the windows of any other app. Remove Tessera under System Settings > Privacy & Security > Accessibility, reopen Tessera and grant access again.
ui-debug-observation-stage-window-list-override = Tessera has Accessibility access but could not read the windows of any other app. Remove Tessera under System Settings > Privacy & Security > System & App Protection Override, reopen Tessera and grant access again.
ui-debug-observation-stage-window-read = Tessera cannot read a window that keeps failing ({ $detail }). It stopped waiting and now uses the window's last known position and size. Closing and reopening the window usually fixes this.
ui-debug-operation-absent = Window organization is off. The “{ $operation }” capability is unavailable in this session.
ui-operation-window-enumerate = listing windows
ui-operation-window-observe = watching windows
ui-operation-window-geometry-read = reading window geometry
ui-operation-window-move = moving windows
ui-operation-window-resize = resizing windows
ui-operation-window-focus-read = reading the focused window
ui-operation-output-enumerate = listing displays
ui-operation-output-geometry-read = reading display geometry
ui-operation-output-observe = watching displays
ui-debug-config-preferences-undecodable = Stored preferences could not be read, so the defaults are shown. The stored values are kept.
ui-debug-config-bindings-undecodable = Stored shortcuts could not be read, so none are shown. The stored values are kept.
ui-debug-workspace-index-out-of-range = A saved layout names workspace index { $index }, which this desktop does not have. It is ignored.
ui-debug-workspace-assignment-out-of-range = Window { $window } is assigned to workspace index { $index }, which this desktop does not have.
ui-debug-workspace-assignment-without-workspaces = Window { $window } is assigned to a workspace, but its monitor shows the same windows on every workspace.
ui-debug-rule-monitor-unavailable = The rule could not move window { $window } to its monitor.
ui-debug-rule-workspace-unavailable = The rule could not move window { $window } to its workspace.
ui-debug-rule-monitor-ambiguous = More than one connected monitor matches the rule for window { $window }.

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = spacing
ui-search-synonym-panels = bar panel dock overlaps covers
ui-search-synonym-margins = margins margin
ui-search-synonym-monitors = monitors monitor
ui-search-synonym-layouts = layouts layout
ui-search-synonym-shortcuts = shortcuts shortcut
ui-search-synonym-floating = floating float
ui-search-synonym-mouse = mouse
ui-search-synonym-debug = debug
ui-search-synonym-padding = padding paddings
ui-search-synonym-padding-sides = top right bottom left screen padding
ui-search-synonym-cycle = cycle
ui-search-synonym-language = locale translation
ui-search-synonym-notifications = notifications notification hud
ui-search-synonym-overflow = overflow policy excess
ui-search-synonym-overflow-warning = overflow warning alert announcement
ui-search-synonym-tiling = tiling tile mosaic
ui-search-synonym-main-area = main area main pane master stack
ui-search-synonym-workspaces = workspace workspaces virtual desktop

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = Move windows between workspaces
ui-search-entry-move-between-monitors = Move windows between monitors
ui-search-entry-follow-to-area = Follow to destination workspace
ui-search-entry-layouts-cycle = Layout cycle
ui-search-entry-test-rule = Test a rule with an open window
ui-search-entry-area-rules-order = Order of workspace rules
ui-search-entry-window-margins = Margins between windows
ui-search-entry-reserved-area = Area reserved by panels
ui-search-entry-swap-on-drag = Swap places when dragging
ui-search-entry-tray-icon = Tray icon
ui-search-entry-notices = Notices and on-screen display
ui-search-entry-notice-duration = On-screen notice time
ui-search-entry-version-environment = Version and environment
ui-search-entry-restore-layouts = Restore layouts

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = Move to another output
ui-overflow-policy-float = Leave floating
ui-overflow-policy-shrink-neighbors = Shrink the neighbors
ui-overflow-policy-minimize = Minimize
ui-overflow-policy-label = When limit is reached
ui-overflow-hud-warning-label = Notify when limit is reached
ui-overflow-policy-help = What to do with extra windows.
ui-overflow-hud-warning-help = Shows a notice when this behavior is applied.
hud-overflow-applied = Window limit reached: { $policy } applied to { $window }
hud-size-limit-floated = Window { $window } cannot fit its size limits and now floats
hud-windows-do-not-fit = The windows of monitor { $output } do not fit
hud-minimum-size-does-not-fit = The minimum window size in the preferences does not fit monitor { $output }
hud-resize-clamped = Window { $window } reached its size limit
hud-reorganized = { $count ->
    [one] { $count } window in place
   *[other] { $count } windows in place
}
hud-reorganized-nothing = The windows are already in place
hud-reorganized-returned = Back in the layout: { $windows }
hud-reorganized-waiting = No room in the layout: { $windows }
hud-reorganized-blocked = Monitor { $output } not arranged: { $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = No open windows were found.
ui-window-picker-unsupported = This window system cannot list the open windows. Type the application (class, bundle id or name) by hand.
ui-window-picker-failed = The open windows could not be read. { $detail }
ui-window-list-error-window-gone = A window closed while Tessera read it. Try again.
ui-window-list-error-protocol = The window system did not answer the request { $operation }: { $detail }
ui-window-list-error-malformed = A window published an invalid { $property } property: { $detail }
ui-window-list-error-other = The window system reported an error: { $detail }
ui-window-picker-no-title = (no title shown)
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = Click a window
ui-tooltip-pick-by-click = Click any window to set its application class. Escape cancels. After { $seconds ->
        [one] { $seconds } second
       *[other] { $seconds } seconds
    } the pick gives up.
ui-click-pick-waiting = Click the window to pick… Escape cancels.
ui-click-pick-cancelled = No window was picked.
ui-click-pick-failed = The window could not be picked. { $detail }
ui-click-pick-unnamed = The window does not name its application.
ui-click-pick-picked = Window picked with a click: { $app }. Escape would have cancelled the pick.

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = shortcut collision: { $chord } is already bound to { $command }
log-warning-events-session-invalidated = the session was invalidated. Organization is suspended until a validated snapshot arrives
log-warning-effects-dropped-session-resync = Windows are not being organized right now: Tessera is waiting to read them again after a change in the session. It resumes by itself.
log-warning-events-permission-revoked = the Accessibility permission was withdrawn. Window management is paused until you grant it again
log-info-events-permission-granted = the Accessibility permission was granted. Window management resumes
log-warning-events-backend-reopen-failed = the window-management backend could not be re-opened after the permission change
log-info-backend-experimental = this window-management backend is experimental and not yet supported
log-warning-shortcut-collision-duplicate = shortcut collision: { $chord } is bound to more than one Tessera action
log-warning-shortcut-collision-grabbed = shortcut collision: { $chord } is already taken by another application
log-warning-shortcut-collision-system = shortcut collision: { $chord } is reserved by a system shortcut
log-warning-shortcut-collision-unresolved = shortcut collision: { $chord } cannot be registered: { $reason }
log-warning-shortcut-unresolved-unmapped = the key has no known keysym
log-warning-shortcut-unresolved-absent = the key is absent from the current keyboard map
log-warning-shortcut-unresolved-unmodified = the key types text and has no Ctrl, Alt or Super (not supported on GNOME)

ui-label-per-workspace-layouts = Remember layout per workspace
ui-label-workspace-assignments = Window workspace assignments
ui-label-assignment-id = Application

ui-help-workspace-layouts = Each workspace keeps its own selection.
ui-disabled-per-workspace-layouts = Enable “{ ui-label-per-workspace-layouts }” to choose a layout for this workspace.
error-ui-provider-no-display = no display: DISPLAY and WAYLAND_DISPLAY are unset
error-ui-provider-winui-runtime-files-missing = the WinUI 3 runtime files are missing beside the executable
error-ui-provider-winui-framework-not-installed = the WinUI 3 runtime is not installed
error-ui-provider-not-compiled = this platform's provider is not compiled into this build
error-ui-provider-iced-renderers-failed = neither the GPU nor the software renderer could start
error-ui-provider-adwaita-cannot-load = cannot load { $path }: { $error }
error-ui-provider-adwaita-no-version = { $path } has no version: { $error }
error-ui-provider-adwaita-too-old = libadwaita { $found } is older than the minimum { $minimum }
error-ui-provider-adwaita-lacks = libadwaita { $version } lacks { $name }
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname } is not in the system library directories, which an elevated process searches alone
error-ui-provider-adwaita-unsafe = the libadwaita location { $path } was not opened because { $fault ->
    [writable] it is writable by its group or by everyone
    [owner] it belongs to another user
   *[kind] it is not the kind of file system object it must be
}
error-ui-provider-plugin-missing = the UI plugin { $path } is not installed
error-ui-provider-plugin-cannot-load = cannot load the UI plugin { $path }: { $error }
error-ui-provider-plugin-entry-no-header = the UI plugin entry function returned no header
error-ui-provider-plugin-entry-unaligned-header = the UI plugin entry function returned an unaligned header
error-ui-provider-plugin-entry-invalid-factories = the UI plugin entry function returned invalid factories
error-ui-provider-plugin-mismatch = the UI plugin { $path } is { $found }, but this build needs { $expected }
error-ui-provider-plugin-unsafe = the UI plugin location { $path } was not opened because { $fault ->
        [writable] it is writable by its group or by everyone
        [owner] it belongs to another user
       *[kind] it is not the kind of file system object it must be
    }
error-ui-provider-not-desktop-toolkit = this is not the toolkit of the { $desktop } desktop
error-ui-provider-not-desktop-toolkit-unnamed = this is not the toolkit of this session, which names no desktop
error-ui-macos-preferences-open = could not open the preferences window: { $reason }
log-ui-windows-tray-menu-build-failed = the tray menu could not be built: { $detail }
error-ui-macos-preferences-main-thread = the preferences window needs the main thread
error-ui-macos-preview-main-thread = the preview needs the main thread
error-ui-macos-preview-bitmap = the preview bitmap could not be allocated
error-ui-macos-preview-png = the preview PNG could not be encoded
error-ui-macos-preview-write = the preview PNG could not be written ({ $reason })
error-ui-adwaita-no-color-scheme = AdwStyleManager has no color-scheme property
error-ui-adwaita-no-color-scheme-value = AdwColorScheme has no value {$nick}
error-ui-adwaita-missing-symbol = libadwaita lacks the symbol {$symbol}
error-ui-win32-runtime-window-create = the runtime window could not be created
error-ui-win32-no-runtime-window = there is no runtime window to wake the interface through
error-ui-macos-pasteboard-refused = the pasteboard refused the text
error-ui-macos-pasteboard-unavailable = the clipboard is available only on macOS
error-ui-macos-preferences-unavailable = the AppKit preferences window is only available on macOS
error-ui-macos-run-loop-descriptor = the run loop could not watch the descriptor (CFFileDescriptorCreate failed)
error-ui-macos-run-loop-source = the run loop could not watch the descriptor (CFFileDescriptorCreateRunLoopSource failed)
error-ui-macos-no-run-loop = there is no current run loop
error-ui-macos-status-item-main-thread = the status item needs the main thread
error-ui-macos-status-symbol-missing = the menu bar icon image `{ $name }` could not be read
error-ui-macos-status-item-no-button = the status item has no button
error-ui-win32-clipboard-lock = the clipboard block could not be locked
error-ui-qt-watch-refused = Qt could not watch the descriptor
error-ui-adwaita-gtk-not-initialized = GTK is not initialized on this thread
error-ui-adwaita-style-manager-null = adw_style_manager_get_default returned null
log-ui-provider-adwaita-left-out = the libadwaita look is left out: { $reason }
log-ui-provider-portal-unavailable = the desktop appearance portal is unavailable. Using the GTK theme
log-warning-app-descriptor-duplicate = the backend descriptor cannot be duplicated. Polling instead
log-warning-app-descriptor-watch = the backend descriptor cannot be watched. Polling instead
log-warning-app-wake-channel-duplicate = the wake channel cannot be duplicated. Cross-thread input waits for the heartbeat
log-warning-app-wake-channel-watch = the wake channel cannot be watched. Cross-thread input waits for the heartbeat
log-warning-app-backend-retry = backend reconciliation failed. Retrying
log-warning-app-tray-unavailable = the tray is unavailable. Continuing without it
log-warning-app-autostart-state-unreadable = the autostart state could not be read
log-warning-decorations-change-failed = decoration change failed
log-warning-decorations-restore-forgotten-failed = decoration restore of a forgotten window failed
log-warning-decorations-release-failed = decoration release failed
log-warning-decorations-hold-frames-snapshot-failed = frames not held after restoring decorations
log-warning-decorations-hold-frames-reconcile-failed = frames not held after restoring decorations
log-warning-decorations-fullscreen-unfinished-at-exit = decorations of a fullscreen window not finished at exit
log-warning-decorations-restore-failed = could not restore the decorations of a window
log-warning-decorations-restore-no-frame = no frame appeared on a window in time. The saved hints stay for a later restore
log-warning-preferences-create-dir-failed = could not create the layouts folder
log-warning-preferences-open-folder-failed = could not open the folder in the file manager
log-warning-diagnostics-observation-failed = observation failed
log-warning-effects-transient-tiling-failed = transient organization effect failed
log-warning-events-shortcut-names-no-command = shortcut names no command
log-warning-events-shortcut-reregister-failed = shortcut re-registration failed
log-warning-events-shortcut-needs-accessibility = shortcut ignored: Accessibility permission is missing (System Settings > Privacy & Security > Accessibility)
log-warning-events-shortcut-needs-accessibility-override = shortcut ignored: Accessibility permission is missing (System Settings > Privacy & Security > System & App Protection Override)
log-warning-events-mouse-swap-failed = mouse swap failed
log-warning-events-mouse-resize-failed = mouse resize failed
log-debug-events-ignored-stale-shortcut-event = ignored stale shortcut event
log-debug-events-ignored-stale-geometry-outcome = ignored stale geometry outcome
log-debug-events-ignored-focus-for-vanished-window = ignored focus for vanished window
log-debug-events-pointer-resize-received = pointer resize received
log-debug-events-pointer-resize-ignored = pointer resize ignored: a later resize of the window is in the batch
log-debug-events-pointer-resize-applied = pointer resize applied to the splits
log-debug-events-pointer-resize-ratio = pointer resize recommends a main-pane ratio
log-debug-events-pointer-resize-kept = no ratio reproduces the resized frame, layout kept
log-debug-hud-pointer-unreadable = the pointer position could not be read, so the on-screen notice picks its screen without it
log-debug-overflow-learned-window-minimum-size = learned the minimum size of window
log-debug-overflow-learned-window-size-ceiling = learned a window size ceiling
log-debug-overflow-dropped-window-size-ceiling = dropped a learned window size ceiling
log-warning-overflow-ignored-move = ignored overflow move
log-warning-pick-cancel-failed = the pick by click could not be cancelled
log-warning-kwin-origin-uid-unreadable = the KWin origin gate cannot read this process's uid, so the KWin integration stays unavailable
log-warning-shortcuts-action-unsupported = unknown shortcut action
log-warning-startup-no-wake-channel = no wake channel. Tray and signals wait for the next tick
log-warning-hud-placement-unsupported = the on-screen notice cannot be positioned in this session. It appears where the compositor puts it
log-warning-hud-above-unsupported = this session cannot keep the on-screen notice above other windows. It stacks like any other window
log-warning-startup-first-layout-pass-failed = the first layout pass failed. Readiness waits for a later attempt
log-warning-kwin-hello-unverified = a KWin script Hello from { $peer } was refused: the caller is not proven to be KWin: { $detail }
log-warning-kwin-hello-incompatible = a KWin script Hello from { $peer } was refused: incompatible peer: { $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = command line parsed
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = skipped correction for vanished window
log-debug-effects-divergence = conciliation divergence observed
log-debug-effects-correction-sent = correction sent to window manager
log-debug-effects-give-up = conciliation gave up on window order
log-debug-effects-pending-confirmation = frame order delivered, awaiting confirmation
log-debug-effects-clamp-explained = frame clamped by window manager explained
log-debug-effects-settle-outcome = geometry request settled by window manager
log-debug-effects-relayout = relayout owed by the observed tick, re-tiling every output
log-debug-effects-output-plan = frame plan given to output
log-debug-feedback-relayout-rate = relayout causes in the last second
log-debug-feedback-output-change = window changed output while its frame order is unsatisfied
log-debug-feedback-short-lived = organized window gone shortly after admission
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = geometry request returned no usable observation
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = core output identity space exhausted
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = the shortcut configuration names an undefined modifier group { $modifier }
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = the shortcut configuration uses an unknown shortcut modifier { $modifier }
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = the shortcut { $operation } is pending confirmation ({ $id })
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = the shortcut { $operation } was denied ({ $reason })
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = the shortcut { $operation } is unsupported ({ $reason })
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = the shortcut { $operation } is partial ({ $detail })
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = invalid or unsupported shortcut accelerator
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = no unused modifier group can represent this shortcut without changing other bindings
error-config-shortcut-update-failed = shortcut update failed: { $registration }. Config rollback: { $config }. Active shortcut rollback: { $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = This window manager cannot register shortcuts, so this shortcut was not saved.
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = rollback succeeded
# An observation record naming the output whose geometry failed.
error-observation-output-failed = output { $id }: { $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = window { $id }: { $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = the backend reports no window metadata, so window rules and workspace assignments cannot match
# A folder path does not name an existing directory.
error-ui-folder-not-directory = not a directory
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = delivery reported failure
error-app-ui-no-provider-available = no user interface provider can serve this session
error-ui-winui-run = could not start the WinUI 3 interface ({ $reason })
error-ui-winui-callback-panicked = a WinUI 3 callback panicked ({ $reason })
error-ui-win32-hud-open = could not open the HUD window ({ $reason })
error-ui-qt-preferences-open = could not open the preferences window ({ $reason })
error-ui-qt-hud-open = could not open the HUD window ({ $reason })
error-ui-qt-qml-engine-not-running = the QML engine is not running

# About section
ui-tab-about-diagnostics = About and diagnostics
ui-header-desc-about = Version, what this system supports, and what to do if something does not work.
ui-search-synonym-about = about version license info
ui-search-synonym-environment = environment desktop wayland x11 compositor
ui-tab-spacing = Spacing
ui-header-desc-spacing = Spacing between windows, screen edges and titlebars.
ui-header-desc-spacing-no-title-bars = Spacing between windows and screen edges.
ui-search-synonym-appearance = appearance look style theme interface toolkit
ui-label-ui-style = Preferences style
ui-tooltip-ui-style = The widget toolkit used in this window.
ui-style-next-start = Takes effect the next time Tessera starts.
ui-ui-style-auto = Automatic (the best for this desktop)
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = Version
ui-label-about-license = License
ui-label-about-interface = Interface
ui-label-about-session = Environment
ui-label-about-window-manager = Window manager
ui-label-about-language = Language
ui-section-about-system = This system
ui-button-about-view-license = View license
ui-button-about-third-party-licenses = Third-party licenses
ui-button-about-copy = Copy version & environment
ui-about-copy-confirmed = Version and environment copied to the clipboard.
ui-about-unknown = Not reported
ui-about-gnome-shell-extension = GNOME Shell (Tessera extension)
ui-about-kwin-script = KWin (Tessera script)
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — report
ui-report-interface = Interface: { $value }
ui-report-session = Session: { $value }
ui-report-tiling-on = Window organizing: on
ui-report-tiling-off = Window organizing: off
ui-report-monitors = Monitors: { $count }
ui-report-windows = Windows: { $count }
ui-report-rules = Rules: { $count }
ui-report-cycle = Cycle: { $layouts }
ui-report-capability-available = { $capability }: available
ui-report-capability-unavailable = { $capability }: unavailable
ui-report-capability-workspaces = Workspaces (list and move)
ui-report-capability-click-picker = Pick a window with one click
ui-report-capability-tray = Tray icon
ui-report-capability-agents = Bridge for AI agents
ui-report-privacy = No window titles or paths.
error-mcp-listen-failed = the MCP listener could not start
ui-preferences-mcp-enabled = Allow agents to connect
ui-preferences-mcp-off-hint = Tessera does not open any connection for agents.
ui-preferences-mcp-mode = What agents can do
ui-preferences-mcp-mode-read-only = Read only
ui-preferences-mcp-mode-control = Control
ui-preferences-mcp-tools-title = Allowed tools
ui-preferences-mcp-tools-read = Read
ui-preferences-mcp-tools-control = Control
ui-preferences-mcp-tools-count = { $chosen ->
    [one] { $chosen } tool allowed of { $total }
   *[other] { $chosen } tools allowed of { $total }
}
error-ui-preferences-mcp-tools-empty = Keep at least one tool selected. To disable all tools, use the switch above.
error-mcp-socket-unsafe = the folder of the MCP socket is open to other users, so the MCP server was not started
ui-preferences-mcp-status-on = Accepting connections
ui-preferences-mcp-status-off = Disabled
ui-preferences-mcp-status-read-only = Read-only mode: the agent only sees the windows.
ui-preferences-mcp-status-control = Control mode: the agent can move, focus and float windows.
ui-preferences-mcp-status-running = The MCP server is running
ui-preferences-mcp-status-failed = The MCP server could not start
ui-preferences-mcp-status-unsupported = The MCP server is available only on Linux, macOS and Windows
ui-preferences-mcp-status-not-in-build = The MCP server is not part of this build; it comes with Tessera Pro
error-config-invalid-output-layout = the output layouts are malformed and were not applied
error-app-layout-malformed = the layout was not saved because the configuration holds a malformed value
error-config-rule-selector-unsupported = the rule selector { $field } is never filled by the { $backend } backend, so the rule never matches a window

# Rules page
ui-tab-rules = Rules
ui-header-desc-rules = What to do with windows as they open. Nothing moves right now unless you ask.
ui-search-synonym-rules = rule rules assignment
ui-label-rules-list = Window rules
ui-rules-mode-tile-unlisted = Organize
ui-rules-mode-tile-unlisted-hint = Join the layout, except for exceptions.
ui-rules-mode-float-unlisted = Leave floating
ui-rules-mode-float-unlisted-hint = Stay free, except for exceptions.
ui-rules-condition-app = all windows
ui-rules-condition-title-contains = title contains “{ $title }”
ui-rules-condition-title-exact = title is “{ $title }”
ui-rules-condition-regex = title matches { $pattern }
ui-rules-effect-float = Keep floating
ui-rules-effect-workspace = Open in { $workspace }
ui-rules-effect-both = Floats on { $workspace }
ui-rules-row-detail = { $condition } · { $effect }
ui-rules-undo = Undo
ui-rules-removed = Rule removed.
ui-rules-picked-by-click = Window chosen with a click: { $app }.
ui-rules-restored = Rule restored, with all fields and in the same position.
ui-rule-disabled-kept = Rule disabled. It stays saved.
ui-rules-empty-action = Choose window…
ui-rules-card-all = All windows of { $app }
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = Workspace: { $area }
ui-rules-badge-float = Float
ui-rules-dialog-new = New rule
ui-rules-dialog-pick = Pick an open window…
ui-rules-edit = Edit rule
ui-rules-verdict-edit = Edit
ui-rules-edit-title = Title text
ui-rules-edit-for = Edit rule for { $app }
ui-rules-remove-for = Remove rule for { $app }
ui-rules-remove = Remove rule
ui-rules-card-disabled = Disabled
ui-rules-row-disabled = { $sentence } ({ $disabled })
ui-rules-enabled-for = Rule active: { $app }
ui-rules-disabled-for = Rule disabled: { $app }
ui-rule-enabled = Rule active for the next windows.
ui-rules-new = New rule
ui-rule-editor-match-app = All from this app
ui-rule-editor-match-contains = Title contains
ui-rule-editor-match-exact = Title matches exactly
ui-rule-editor-preview-count = { $count ->
        [0] No open window matches
        [one] { $count } open window matches
       *[other] { $count } open windows match
    }
ui-rule-editor-preview-pick-app = Pick an application to see which windows the rule reaches.
ui-rule-editor-preview-future = The rule applies to the next windows of this app.
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = Which windows
ui-rule-editor-title-hint = Literal text: dots and parentheses do not become expressions.
ui-rule-editor-area-label = Send to workspace
ui-rule-editor-area-keep = Keep current workspace
ui-rule-editor-mode-label = Arrangement
ui-rule-editor-apply-existing = Also apply to these windows now
ui-rule-editor-apply-hint = When unchecked, the rule applies only to newly opened windows.
ui-rule-editor-needs-effect = Choose what the rule does before saving it.
ui-rule-editor-save = Save rule
ui-rule-editor-cancel = Cancel

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = Install the Tessera extension for GNOME Shell into { $path }? It lets Tessera list, focus, move and resize your windows on GNOME Wayland. Tessera turns it on in the list of GNOME extensions (enabled-extensions). With tiling on, your windows are arranged as soon as it runs. Nothing else is changed. Continue? [y/N]
cli-gnome-ext-consent-remove = Disable the Tessera extension and delete { $path }? Tessera will stop managing windows on GNOME Wayland. Continue? [y/N]
cli-gnome-ext-declined = Nothing was changed.
cli-gnome-ext-installed = Installed the Tessera extension in { $path }.
cli-gnome-ext-enabled = Installed and on.
cli-gnome-ext-enable-pending = GNOME did not turn it on ({ $detail }). Turn it on in the extension settings of GNOME, or run: gnome-extensions enable { $uuid }
cli-gnome-ext-removed = Removed the Tessera extension from { $path }. Log out and back in to unload it from the running GNOME Shell.
cli-gnome-ext-not-installed = The Tessera extension is not installed ({ $path }).
cli-gnome-ext-status-current = The Tessera extension is installed and matches this Tessera build ({ $path }).
cli-gnome-ext-status-drifted = The installed Tessera extension differs from this build's copy ({ $path }). Run `tessera gnome-extension install` to update it.
cli-gnome-ext-status-unreadable = The installed Tessera extension could not be read ({ $path }): { $detail }
cli-gnome-ext-cleanup-warning = A cleanup step could not be completed ({ $detail }). Check GNOME's extension settings.
error-app-gnome-extension-needs-consent = changing the GNOME Shell extension needs your consent and no terminal is available. Run the command again with --yes to agree
error-app-gnome-extension-failed = the GNOME Shell extension could not be changed

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = Install the Tessera script for KWin into { $path }? It lets Tessera list, focus, move and resize your windows on KDE Plasma Wayland. Tessera turns it on in the settings of KWin (kwinrc). With tiling on, your windows are arranged right after that. Nothing else is changed. Continue? [y/N]
cli-kwin-script-consent-remove = Remove the Tessera KWin script at { $path }? Tessera will stop managing windows on KDE Plasma Wayland. Continue? [y/N]
cli-kwin-script-declined = Nothing was changed.
cli-kwin-script-installed = Installed the Tessera KWin script in { $path }.
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] measured width
       *[estimated] estimated width
    } { $mm } mm): { $outcome ->
        [suggest] suggests { $layout }
        [off] no suggestion, layout suggestions are turned off
        [remembered] no suggestion, the configuration remembers a layout for this monitor
        [chosen] no suggestion, a layout was chosen for this monitor
        [dismissed] no suggestion, it was dismissed for this shape
        [fits] no suggestion, the current layout suits this shape
       *[seen] no suggestion, one is offered only when the monitor connects or changes shape
    }
cli-layout-suggest-applied = Applied { $layout } to { $output }
cli-kwin-script-enabled = Installed and on.
cli-kwin-script-removed = Removed the Tessera KWin script from { $path }.
cli-kwin-script-not-installed = The Tessera KWin script is not installed ({ $path }).
cli-kwin-script-status-current = The Tessera KWin script is installed and matches this Tessera build ({ $path }).
cli-kwin-script-status-drifted = The installed Tessera KWin script differs from this build's copy ({ $path }). Run `tessera kwin-script install` to update it.
cli-kwin-script-status-unreadable = The installed Tessera KWin script could not be read ({ $path }): { $detail }
error-app-kwin-script-needs-consent = changing the Tessera KWin script needs your consent and no terminal is available. Run the command again with --yes to agree
error-app-kwin-script-failed = the Tessera KWin script could not be changed

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = GNOME integration
ui-section-integration-script = KDE Plasma integration
ui-integration-gnome-title = GNOME Shell extension
ui-integration-gnome-description = Lets Tessera list, focus, move and resize windows on GNOME Wayland. It is installed only when you ask.
ui-integration-state-absent = Not installed.
ui-integration-state-installed = Integration off.
ui-integration-state-outdated = Installed, but from another version of Tessera. Update it to get every function, such as windows that return to their monitor on another port.
ui-integration-state-unreadable = The installed integration could not be read ({ $detail }).
ui-integration-state-connected = Installed and on.
ui-integration-action-install = Install…
ui-integration-action-update = Update…
ui-integration-action-remove = Remove…
ui-integration-consent-install = Install the Tessera extension for GNOME Shell into { $path }? It lets Tessera list, focus, move and resize your windows on GNOME Wayland. Tessera turns it on in the list of GNOME extensions (enabled-extensions). With tiling on, your windows are arranged as soon as it runs. Nothing else is changed.
ui-integration-consent-remove = Turn off the Tessera extension and delete { $path }? Tessera will stop arranging windows on GNOME Wayland.
ui-integration-confirm-install = Install
ui-integration-confirm-remove = Remove
ui-integration-cancel = Cancel
ui-integration-working = Applying the change…
ui-control-unavailable-mouse-resize = This system does not support resizing splits by dragging an edge.
ui-control-unavailable-unreachable = Tessera cannot reach the window manager in this session.
ui-mouse-native-tiling-title = macOS native window arrangement
ui-mouse-native-tiling-warning = Turn off macOS built-in window arrangement (System Settings → Desktop & Dock → Windows: drag to screen edges, ⌥-drag, and Stage Manager). Otherwise macOS resizes dropped windows and Tessera moves them back.
ui-integration-result-installed = Installed. Log out and in again to turn it on.
ui-integration-result-installed-unenabled = Installed, but GNOME did not turn it on ({ $detail }). Turn it on in the extension settings of GNOME.
ui-integration-result-all-off = Installed, but all extensions are turned off in GNOME. Turn them on in the extension settings of GNOME.
ui-integration-script-result-unenabled = Installed, but KWin did not turn it on ({ $detail }). Turn it on in System Settings, on the page KWin Scripts.
ui-integration-result-removed = Removed. Log out and in again to unload it from the running GNOME Shell.
ui-integration-script-result-removed = Removed. KWin no longer runs the script.
ui-integration-result-removed-warning = Removed, but a cleanup step did not finish ({ $detail }). Check the extension settings of GNOME.
ui-integration-script-result-removed-warning = Removed, but a cleanup step did not finish ({ $detail }). Check the page KWin Scripts in System Settings.
ui-integration-error-data-directory = The integration could not be changed: your data directory was not found ({ $detail }).
ui-integration-error-files = The files of the integration could not be changed ({ $detail }).
ui-integration-error-interrupted = The change was interrupted before it finished. Check the state shown here.

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = Organization active
ui-header-tiling-off = Organization disabled
ui-header-tiling-paused = Organization paused
ui-header-window-lists-unreadable = Windows unreadable
ui-header-window-lists-unreadable-hint = Tessera has Accessibility access, but it could not read the windows of any other app. Nothing is organized. Remove Tessera under System Settings > Privacy & Security > Accessibility, reopen Tessera, and grant access again.
ui-header-window-lists-unreadable-hint-override = Tessera has Accessibility access, but it could not read the windows of any other app. Nothing is organized. Remove Tessera under System Settings > Privacy & Security > System & App Protection Override, reopen Tessera, and grant access again.
ui-header-tiling-switch = Organize windows
ui-header-tiling-switch-permission = Arrange windows: missing Accessibility permission

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = Workspace
ui-areas-layout-in-use = Layout in use
ui-areas-layout-in-use-for = Active layout in { $area }
ui-areas-layout-in-use-for-on = Active layout in { $area } on { $monitor }
ui-areas-no-area = No workspace reported
ui-areas-unsupported = This window system cannot list the open windows, so none can be moved from here.
ui-areas-search = Search application or title
ui-areas-search-placeholder = Filter by application or title
ui-areas-filter-for = Filter windows in { $name }
ui-areas-select-hint = Select one or more windows
ui-areas-selected = { $count ->
        [one] { $count } selected window
       *[other] { $count } selected windows
    }
ui-areas-selected-hidden = { $count ->
        [one] { $count } selected window
       *[other] { $count } selected windows
    } · { $hidden } outside the filter
ui-areas-move = Move
ui-areas-create-rule = Create rule…
ui-areas-group = { $name } · { $count ->
        [one] { $count } window
       *[other] { $count } windows
    }
ui-areas-empty-area = No windows here
ui-areas-empty-search = No window matches the filter
ui-areas-empty-search-hint = Clear the filter to see all windows.
ui-areas-heading = Windows in { $name }
ui-areas-window-label = { $app }, { $title }, workspace { $area }
ui-areas-window-label-untitled = { $app }, workspace { $area }
ui-areas-organized = Arranged
ui-areas-floating = Floating
ui-areas-full-screen = Full screen
ui-areas-moved = { $moved ->
       *[1] { $app } moved to { $area }.
        [other] { $moved } windows moved to { $area }.
    }
ui-areas-moved-partial = { $moved ->
        [one] { $moved } window moved to { $area }.
       *[other] { $moved } windows moved to { $area }.
    } { $failed ->
        [one] { $failed } could not be moved and stays selected.
       *[other] { $failed } could not be moved and stay selected.
    }
ui-areas-move-failed = { $failed ->
        [one] The window could not be moved to { $area } and stays selected.
       *[other] { $failed } windows could not be moved to { $area } and stay selected.
    }
ui-areas-move-reason = { $result } Reason: { $reason }
ui-areas-undo = Undo
ui-areas-move-undone = Move undone.
ui-areas-count = { $count ->
        [one] { $count } window
       *[other] { $count } windows
    }
ui-areas-card-label = { $name }, { $tiled } organized, { $floating } floating, layout { $layout }
ui-areas-card-tiled = { $count ->
        [one] { $count } arranged window in { $layout }
       *[other] { $count } arranged windows in { $layout }
    }
ui-areas-card-floating = { $count ->
        [one] { $count } floating
       *[other] { $count } floating
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = You are here
ui-areas-move-to = Move to…
ui-areas-move-to-for = Move { $app } to
ui-areas-clear-selection = Clear selection
ui-areas-empty-hint = Windows opened here will appear in this list.
ui-section-areas-on-move = When moving
ui-session-main-ratio-label = Main pane size
log-warning-operation-trace-start-failed = the operation trace could not be started
log-warning-operation-trace-ndjson-write-failed = the operation trace could not write the NDJSON file
log-warning-operation-trace-csv-write-failed = the operation trace could not write the CSV file
log-warning-open-windows-snapshot-failed = the open windows could not be placed: the backend snapshot could not be read
ui-macos-menu-edit = Edit
ui-macos-menu-undo = Undo
ui-macos-menu-redo = Redo
ui-macos-menu-cut = Cut
ui-macos-menu-copy = Copy
ui-macos-menu-paste = Paste
ui-macos-menu-select-all = Select All
ui-macos-menu-window = Window
ui-macos-menu-close-window = Close Window
ui-macos-menu-minimize = Minimize
ui-macos-menu-hide = Hide Tessera
ui-macos-menu-hide-others = Hide Others
ui-macos-menu-show-all = Show All
ui-macos-fatal-title = Tessera could not start
ui-windows-fatal-title = Tessera could not start
log-error-app-panic = internal error: Tessera hit an unexpected failure. Report it with this line

# Notification permission, macOS
error-notification-permission-denied = Notifications are disabled for Tessera in System Settings.
error-notification-permission-pending = Notification permission has not been answered yet.
error-notification-no-app-bundle = Notifications need Tessera to run as an installed application.
ui-label-open-notification-settings = Notification settings
ui-button-open-notification-settings = Open System Settings
ui-label-open-autostart-settings = Login Items
ui-button-open-autostart-settings = Allow in Login Items…
ui-notification-access-title = Notification access
ui-notification-access-not-determined = Not asked yet
ui-notification-access-denied = Denied in System Settings
ui-notification-access-alerts-off = Allowed, but alerts are off
hud-permission-revoked = Tiling paused: Accessibility permission was removed
hud-shortcut-needs-accessibility = Tessera needs Accessibility: { $path }
hud-permission-granted = Tiling resumed: Accessibility permission granted
hud-focus-follows-mouse-on = Window focus follows the pointer: on
hud-focus-follows-mouse-off = Window focus follows the pointer: off
hud-tiling-off = Tiling paused
hud-tiling-on = Tiling resumed
hud-new-windows-to-main-on = New windows open in the main pane: on
hud-new-windows-to-main-off = New windows open in the main pane: off
hud-presentation-mode-on = Presentation mode: on
hud-presentation-mode-off = Presentation mode: off
hud-rule-saved = Rule saved for { $app }
hud-rule-not-saved = No rule saved: this window has no application name
hud-monitor-outside-scope = Nothing changed: the monitor is outside the organization scope
hud-scratchpad-empty = No window in the scratchpad
hud-window-maximum = { $count ->
    [0] Maximum windows: no limit
   *[other] Maximum windows: { $count }
}
hud-scratchpad-assigned = Scratchpad window: { $app }
error-ui-freedesktop-tray-stopped = the StatusNotifierItem service stopped
ui-macos-translocated-title = Move Tessera to the Applications folder
ui-macos-translocated-message = Tessera is running from a disk image or a quarantined location, where it is read-only and temporary. Quit Tessera, drag Tessera.app to the Applications folder, and open it from there. Then allow it under Privacy & Security > Accessibility.
ui-macos-translocated-message-override = Tessera is running from a disk image or a quarantined location, where it is read-only and temporary. Quit Tessera, drag Tessera.app to the Applications folder, and open it from there. Then allow it under Privacy & Security > System & App Protection Override.
ui-layouts-folder-label = Layouts folder
ui-layouts-folder-hint = Layout scripts live in this folder and appear under “Add layout”.
ui-label-about-license-named = License { $license }
ui-about-hidden-title = What this system does not support
ui-about-hidden-hint = Unsupported features are omitted from other screens. The reason stays here and in { $command }.
ui-about-hidden-none = Everything Tessera offers works on this system.
ui-about-hidden-reason-generic = This system has no way to do it.
ui-about-hidden-area-rules = { $count ->
    [one] { $count } inactive workspace rule
   *[other] { $count } inactive workspace rules
}. They remain saved in the configuration file, but this system does not let apps open windows in a chosen workspace.
ui-about-area-rules-title = { $count ->
    [one] { $count } inactive workspace rule
   *[other] { $count } inactive workspace rules
}
ui-about-area-rules-body = They remain saved in the configuration file, but this system does not let apps open windows in a chosen workspace.
ui-about-warning-save-failed-title = Saving failed
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = Workspaces (list and move)
ui-about-cap-click-pick = Pick a window with one click
ui-about-cap-mcp-bridge = Bridge for AI agents
ui-about-window-manager-macos = WindowServer (Accessibility)
ui-about-fold-report-note = no window titles or paths
ui-about-fold-recovery-note = restore layouts, restart, or quit
ui-about-fold-log-note = for troubleshooting
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = expanded
ui-about-fold-collapsed = collapsed
ui-about-license-summary = Free software under the GNU General Public License, version 3 or later. Third-party components keep their own licenses, listed after the license text. The software is provided “as is”, without warranty of any kind.
ui-section-about-help = Help
ui-debug-no-warnings = No warnings
ui-debug-recovery-hint = Restore layouts returns the cycle and the area layouts to what the configuration file defines. Rules and other preferences stay as they are.
ui-button-reset-layouts = Restore layouts…
ui-unavailable-workspaces = This system does not let an application list its workspaces.
ui-unavailable-workspaces-windows = Windows does not let an app list virtual desktops or move other apps’ windows to them.
ui-unavailable-workspaces-macos = macOS has no public API to list or control Spaces.
ui-unavailable-follow-space-thrown-windows-macos = This macOS settings window does not offer automatic following to the destination area.
ui-unavailable-usable-area = The system keeps windows below the menu bar.
ui-unavailable-builtin-display = This computer has no built-in display.
ui-unavailable-workspace-switches = This session does not report workspace changes.
ui-unavailable-window-pick = This window manager cannot pick a window with a click.
ui-unavailable-autostart-flatpak = Start at login cannot be set from inside the Flatpak sandbox.

ui-rules-test-label = Test with an open window
ui-rules-test-none = No open window
ui-rules-verdict-float = Stays floating
ui-rules-verdict-tile = Joins layout
ui-rules-verdict-area-open = Opens in { $area }
ui-rules-verdict-area-current = Opens on the workspace you are on
ui-rules-cause-rule = — exception “{ $rule }”
ui-rules-cause-small = — windows smaller than { $size } { $unit } float
ui-rules-cause-default = — default for other windows
ui-rules-cause-area-rule = — workspace rule #{ NUMBER($position, type: "ordinal") ->
    [one] { $position }
    [two] { $position }
    [few] { $position }
    *[other] { $position }
  }: “{ $rule }”
ui-rules-cause-monitor-rule = — { NUMBER($position, type: "ordinal") ->
    [one] { $position }st
    [two] { $position }nd
    [few] { $position }rd
   *[other] { $position }th
  } monitor rule: “{ $rule }”
ui-rules-cause-area-none = — no workspace rule
ui-rules-effect-tile = Organize
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = Application { $app }; match: { $condition }; action: { $effect }
ui-rules-regex-tag = regular expression
ui-rules-row-condition = · { $condition }
ui-rules-area-title = Open in workspace
ui-rules-area-hint = The first matching rule chooses the workspace.
ui-rules-monitor-title = Open on a monitor
ui-rules-monitor-hint = The first matching rule chooses the monitor.
ui-rules-order-moved = { $rule } is now workspace rule { $position }.
ui-rules-order-moved-monitor = { $rule } is now monitor rule { $position }.
ui-rules-move-earlier = Move the rule { $rule } earlier
ui-rules-move-later = Move the rule { $rule } later
ui-rules-already-first = Already the first rule.
ui-rules-already-last = Already the last rule.
ui-rules-only-rule = This is the only rule.
ui-rules-order-keys = To reorder, drag, use the buttons, or press { $modifier } and the up or down arrow while focused.
ui-rules-order-hint = To reorder, drag, use the buttons, or press { $alt }+{ $up } or { $down } while focused.
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = Exceptions to default
ui-rules-exceptions-hint = Windows that behave opposite to the default below.
ui-rules-exceptions-today = Currently, the exception is “{ $effect }”.
ui-rules-exceptions-description = Windows that behave opposite to the default below. Currently, the exception is “{ $effect }”.
ui-rules-others-title = For all other windows
ui-rules-default-flips = { $count ->
        [one] With this choice, { $count } exception now reads “{ $effect }”.
       *[other] With this choice, { $count } exceptions now read “{ $effect }”.
    }
ui-rule-editor-when = When
ui-rule-editor-then = Then
ui-rule-editor-effect-area = Open in workspace
ui-rule-editor-effect-monitor = Open on monitor
ui-rule-editor-monitor-any = Any monitor
ui-rule-editor-monitor-missing = Saved monitor not connected: { $monitor }
ui-rule-editor-monitor-ambiguous = Several connected monitors match { $monitor }
ui-rule-editor-current-workspace = Current workspace
ui-rules-badge-monitor = Monitor: { $monitor }
ui-rules-effect-on-monitor = { $effect } on { $monitor }
ui-rules-verdict-monitor-open = Opens on { $monitor }
ui-rule-editor-effect-float-help = The window stays outside the layout.
ui-rule-editor-effect-tile-help = The window joins the layout, unlike the others.
ui-rule-editor-needs-app = Specify which application the rule applies to.
ui-rule-editor-app-help = The window class. Picking an open window fills it in for you.
ui-rule-editor-app-placeholder = E.g. Firefox
ui-rule-editor-needs-title = Type the window title the rule matches.
ui-rule-editor-regex-note = Written by hand in the file. Tessera shows and keeps the expression. Here you change only what the rule does.
ui-rules-saved = Rule saved. The open windows stayed as they were.
ui-rules-saved-applied = { $count ->
    [one] Rule saved and applied to { $count } open window.
   *[other] Rule saved and applied to { $count } open windows.
}
ui-rule-editor-save-failed = Could not save the rule. Your entries are still here. Try again.
ui-rule-editor-save-failed-reason = Could not save the rule. Your entries are still here. Try again. { $reason }
ui-rule-editor-condition = Condition

ui-layouts-used-in = In use on { $places }
ui-layouts-where-title = Where to use
ui-layouts-all-areas = All workspaces
ui-layouts-all-areas-inline = all workspaces
ui-layouts-all-monitors = Every monitor
ui-layouts-use-in = Use on { $place }
ui-layouts-used-notice = { $layout } in use on { $place }. The order of the cycle did not change.
ui-layouts-sample-windows = Sample windows
ui-layouts-no-main-pane = This layout has no main pane: its count and size change nothing here.
ui-layouts-main-pane-not-in-use = Use this layout to change its main pane.
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } moved to position { $position } of { $count }.
ui-layouts-change-refused = The change was not applied. { $reason }
ui-layouts-count-no-room-on = { $count ->
        [one] { $count } does not fit: the windows on { $output } need more room.
       *[other] { $count } do not fit: the windows on { $output } need more room.
    }
ui-layouts-count-no-room = { $count ->
        [one] { $count } does not fit: the windows need more room.
       *[other] { $count } do not fit: the windows need more room.
    }
ui-layouts-add-title = Add to the cycle
ui-layouts-gallery-count = { $available } of { $total } layouts available to add.
ui-layouts-gallery-count-custom = { $available } of { $total } layouts available to add, plus custom layouts.
ui-layouts-add-layout = Add layout…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = Drag a layout to change its position, or press { $alt } + ↑ or ↓ while it has focus.
ui-layouts-reorder-hint-before-alt = Drag a layout to change its position, or press{ " " }
ui-layouts-reorder-hint-before-down = { " " }or{ " " }
ui-layouts-reorder-hint-after-down = { " " }while it has focus.
ui-layouts-main-area = Main pane
ui-layouts-row-label = Position { $position }: { $name }
ui-layouts-all-in-cycle = All layouts are already in the cycle
ui-macos-menu-about = About Tessera
ui-shortcuts-filter-clear = Clear search
ui-shortcuts-recording-prompt = Press the combination…
ui-shortcuts-recording-started = Recording. Press the combination; Esc cancels.
ui-shortcut-cancel = Cancel
ui-shortcut-cancel-for = Cancel recording the shortcut for { $action }
ui-nav-result-opened = “{ $label }” is in { $section }.
ui-test-notification-shown = Sample notice shown on screen.
ui-test-notification-sent = Sample notice sent to the system notifications.

# N-01b
ui-nav-section = Section
ui-rules-area-empty-title = No area rules
ui-rules-area-empty-hint = Create a rule and select “Open on workspace”.
ui-rules-exceptions-empty-title = No exceptions
ui-rules-exceptions-empty-hint = Start from an open window: pick the app and say what to do with it.
ui-areas-create-rule-for = Create rule for { $app }
ui-areas-move-selected-to = Move selected windows to
ui-shortcuts-conflict-system-uses = The system already uses this combination.
ui-shortcuts-group-label = Show
ui-shortcut-more-for = More options for { $action }
ui-shortcut-needs-modifier = Include { $ctrl }, { $alt } or { $super } in the combination.
ui-shortcuts-bases-saved = Saved. { $count ->
       [one] 1 shortcut changed.
       *[other] { $count } shortcuts changed.
    }
ui-about-warning-shortcut = Shortcut conflict: { $action }. { $owner } already uses the combination.
ui-about-warning-save-failed = Last save failed. { $detail }
ui-form-label = { $label }:

error-app-rule-floating-whitelist = This rule cannot float windows while the default is to leave them floating. Change the default to organize windows, then save the rule.
error-app-rule-unsupported = This rule is incomplete or its effect is unavailable in this session. Nothing was changed.
log-debug-hud-background-requested-before-map = HUD background requested before the map

ui-shortcut-row-spoken = { $action }, shortcut { $combination }
ui-shortcuts-base-key-for = { $base }, key { $key }
ui-shortcuts-count = { $count ->
    [one] 1 shortcut
   *[other] { $count } shortcuts
}
ui-layouts-removed = Removed { $layout }.
ui-shortcuts-empty-announcement = No shortcut found. Try another name or another key.

ui-rules-shadowed-warning = An earlier rule already matches this application.
ui-layouts-family-main-stack = Main and stack
ui-layouts-family-grid-columns = Grid and columns
ui-layouts-family-focus-full = Focus and full
ui-layouts-family-spiral-flow = Spiral and flow
ui-shortcut-swap = Swap shortcut
ui-preferences-mcp-undo-last-action = Undo last agent action
hud-zoom-on = Focus zoom enabled
hud-zoom-off = Focus zoom disabled
hud-profile-switched = Profile: { $profile }
hud-profile-default = Profile: default
ui-rule-editor-effect-open-in-main = Open in main pane
ui-rule-editor-effect-sticky = Pin to all workspaces
ui-rule-editor-effect-open-fullscreen = Open fullscreen

ui-command-toggle-zoom-focused = Toggle zoom for focused window
ui-command-assign-scratchpad = Assign focused window to scratchpad
ui-command-toggle-scratchpad = Toggle scratchpad window
ui-command-focus-left = Focus window to the left
ui-command-focus-right = Focus window to the right
ui-command-focus-up = Focus window above
ui-command-focus-down = Focus window below
ui-command-swap-left = Swap focused window left
ui-command-swap-right = Swap focused window right
ui-command-swap-up = Swap focused window up
ui-command-swap-down = Swap focused window down
ui-command-focus-previous-window = Focus previous window
ui-command-select-previous-workspace = Switch to previous workspace
ui-command-toggle-presentation-mode = Toggle presentation mode
ui-command-equalize-splits = Equalize splits
ui-command-flip-bsp-split = Flip BSP split
ui-command-focus-mru-back = Focus previous recent window
ui-command-focus-next-same-app = Focus next window of same app
ui-command-focus-prev-same-app = Focus previous window of same app
ui-command-save-focused-window-rule = Save rule for focused window
ui-label-smart-gaps = Smart outer gaps
ui-tooltip-smart-gaps = Collapse outer screen padding when only one tiled window is visible or a window is zoomed.
ui-smart-gaps-off = Off
ui-smart-gaps-single-tiled = Single tiled window
ui-smart-gaps-single-or-zoomed = Single or zoomed window



ui-areas-monitor-topology = Monitor topology
ui-areas-monitor-scope = Workspaces on { $monitor }
ui-areas-main-pane = Main pane
ui-areas-sticky = Pinned
ui-areas-scratchpad = Scratchpad
ui-areas-zoomed = Zoomed
ui-mouse-drag-modifier = Drag modifier
ui-mouse-shortcuts-link = Edit in Shortcuts
ui-about-health-title = Session health
ui-about-health-compositor = Window compositor
ui-about-health-shortcuts = Global shortcuts
ui-about-health-reconciliation = Reconciliation
ui-about-health-autostart = Autostart
ui-about-health-ok = Healthy
ui-about-health-compositor-attention = Needs integration
ui-about-health-compositor-unavailable = Unavailable
ui-about-health-shortcuts-collision = Shortcut conflict
ui-about-health-shortcuts-unregistered = Not registered
ui-about-health-shortcuts-disconnected = Integration disconnected
ui-about-health-reconciliation-warn = Mismatches detected
ui-about-health-reconciliation-unknown = Not checked
ui-about-health-autostart-on = Enabled
ui-about-health-autostart-off = Disabled
ui-about-health-autostart-unavailable = Unavailable


ui-shell-tiling-paused = Window organization is paused.
ui-shell-tiling-resume = Resume
ui-nav-search-showing-of = Showing { $shown } of { $total }
ui-permission-polling = Checking automatically every second…
ui-permission-step-1 = 1. Click “Open System Settings” or “Request Access” below.
ui-permission-step-2 = 2. Enable Tessera under Privacy & Security → Accessibility.
ui-permission-step-2-override = 2. Enable Tessera under Privacy & Security → System & App Protection Override.
ui-permission-step-3 = 3. Return here — Tessera detects the grant automatically.
ui-layouts-custom-fold-summary = Custom scripts: { $count }
ui-layouts-custom-status-valid = Valid
ui-layouts-custom-status-error = Error
ui-layouts-cli-new = New
ui-layouts-cli-check = Check
ui-layouts-cli-watch = Watch
ui-layouts-cli-copy = Copy command
ui-layouts-cli-title = JS Studio
ui-layouts-cli-description = Create, validate, and watch layout scripts from the terminal.
ui-layouts-cli-copied = Command copied to clipboard.
ui-shortcuts-cheat-sheet = Shortcut guide
ui-shortcuts-cheat-sheet-copy = Copy Markdown
ui-shortcuts-cheat-sheet-copied = Shortcuts copied to the clipboard.



ui-label-workspace-auto-back-and-forth = Automatic workspace back-and-forth
ui-workspace-auto-back-and-forth-description = Selecting the active workspace again switches back to the previous workspace.
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = This feature requires Tessera Pro. Activate a license key to use it.
error-access-platform-unavailable = Tessera Pro is not available on this platform.
ui-pro-ended = Tessera Pro is no longer active.
ui-custom-layout-not-restored = Custom layout not restored, its script is missing or cannot be read: { $names }
ui-custom-layout-not-restored-without-pro = Custom layout not restored, it requires Tessera Pro: { $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = Try { $layout } on { $output }
ui-layouts-suggestion-apply = Use
ui-layouts-reason-portrait = The monitor is in portrait.
ui-layouts-reason-ultrawide = The monitor is ultrawide.
ui-layouts-reason-super-ultrawide = The monitor is super ultrawide.
ui-layouts-reason-large = The monitor is large ({ $width } mm).
ui-layouts-reason-estimated = The monitor is large (about { $width } mm).
ui-layouts-suggestion-dismiss = Dismiss
ui-layouts-suggestions-switch = Suggest a layout for each monitor
ui-layouts-suggestions-switch-help = When a monitor connects or changes shape, offer a layout that suits it. Nothing changes until you apply it.
ui-layouts-suggestion-class-portrait = Portrait
ui-layouts-suggestion-class-ultrawide = Ultrawide
ui-layouts-suggestion-class-super-ultrawide = Super ultrawide
ui-layouts-suggestion-class-large = Large
ui-layouts-width-measured = { $mm } mm wide
ui-layouts-width-estimated = About { $mm } mm wide (estimated)
ui-layouts-centered-max-width = Centered layout width
ui-layouts-centered-max-width-help = How much of the monitor width the Centered layout uses.
ui-layouts-adaptive-min-column = Minimum column width
ui-layouts-adaptive-min-column-help = The narrowest column the Adaptive columns layout makes.
ui-unit-millimeters = mm
hud-layout-suggestion = A layout suggestion for { $output } is waiting in Preferences
error-layout-suggestion-none = No layout suggestion is waiting for this monitor.

ui-preferences-license-key-label = Already have a Pro key?
ui-preferences-license-remove = Remove license
error-profile-not-found = no profile named { $name } is defined in the configuration
error-profile-invalid = a profile is not valid and was not used
error-profile-overlay-key = Profile { $name } sets { $key }, which a profile cannot change, so the profile was not used.
error-profile-name-empty = The profile has no name.
error-profile-name-long = name can have at most { $max } characters.
error-profile-name-character = name can have only a to z, 0 to 9 and “-”, not “{ $got }”.
error-profile-name-taken = Another profile before this one has the same name.
error-profile-range = { $key } must be between { $min } and { $max }, not { $got }.
error-profile-number = { $key } must be a whole number from 0 up, not { $got }.
error-profile-time = { $key } must be a time between 00:00 and 23:59, not { $got }.
error-profile-day = days can have only mon, tue, wed, thu, fri, sat and sun, not { $got }.
error-profile-same-times = from and to must be different times.
error-profile-no-condition = The profile has no condition in “when”.
error-profile-empty = { $key } is empty. It needs at least one entry.
error-profile-rule-twice = The rule { $rule } is in both rules-enabled and rules-disabled.
error-profile-malformed = Tessera cannot read the value of { $key }.
error-profile-unknown-field = Tessera does not know the field { $key }.

ui-preferences-open-config-folder = Edit in configuration file


error-sync-off = sync is off: choose a sync folder first
error-sync-folder-invalid = the sync folder must be an existing folder given by its full path
error-sync-folder-inside-tessera = the sync folder cannot be inside Tessera's own configuration or state folder
error-sync-folder-unwritable = the sync folder cannot be read or written
error-sync-symlink = the sync folder holds a symbolic link where a snapshot file belongs; it is never followed
error-sync-file-too-large = a file in the sync folder is too large to read, so that computer is not synced
error-sync-session-invalid = a session file in the sync folder does not read as a saved session, so it was not taken
error-sync-snapshot-invalid = a computer in the sync folder has settings that cannot be read, so it is not synced
error-sync-file-unread = this file or folder cannot be read, is too large or is not text, so it is not synced and the other computers keep their version
error-sync-file-name-taken = another file here has this name with other upper or lower case, so this one is only on the other computers
error-sync-file-name-refused = Windows does not allow this file name, so the file is only on the other computers until it gets another name there
error-sync-conflict-not-found = no conflict is recorded for that key

ui-folder-chooser-title = Choose folder…
ui-folder-chooser-failed = Could not choose a sync folder.


ui-window-sessions-save = Save
ui-window-sessions-restore = Restore
ui-window-sessions-launch-missing = Launch missing applications
ui-window-sessions-rename = Rename
ui-window-sessions-delete = Delete
ui-window-sessions-restored = Session restored: { $name }
error-session-not-found = there is no saved session named { $name }
error-session-exists = a saved session named { $name } already exists
error-session-corrupt = the session file { $path } cannot be read, so it was left unchanged
error-session-version = the session file { $path } was saved by a newer version of Tessera
error-session-too-large = the session file { $path } is too large to read
error-session-busy = another session is being restored; wait for it to finish
error-session-selection = Choose at least one window.
error-session-name = a session name uses lowercase letters, digits and hyphens, up to 64 characters
error-session-write = the session file { $path } could not be saved; the previous file was kept
error-session-partial = the session { $name } was restored only in part

error-access-store-unavailable = The seat credential cannot be read or saved on this computer.
ui-preferences-license-deactivate = Deactivate this computer

ui-setting-on = on
ui-setting-off = off
ui-setting-changed = { $label }: { $old } → { $value }.
ui-setting-undone = Undone{ $page }: { $label } is back to { $value }.
ui-setting-empty = Nothing to undo. Preferences are as they were when this window opened.
ui-restore-page = Restore this page…
ui-restore-confirm = Restore ({ $count })
ui-restore-standard = Everything on this page is already at the default.
ui-restore-count = Settings different from the default: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = Only these settings change:
ui-restore-rules = Your rules have no default and are not part of the restore.
ui-restore-done = { $page } — Default values restored ({ $count }).
ui-setting-undo-in-area = Return to { $area } to undo this change.
ui-setting-stale = A later change was kept.
ui-restore-unreadable = Check unreadable shortcuts in the settings file.
ui-setting-unbound = No shortcut
ui-setting-cycle = Your cycle
ui-restore-safe = No rule, custom layout, session or profile will be deleted.
ui-setting-cycle-removed = “{ $name }” was removed from the cycle.
ui-setting-cycle-added = “{ $name }” was added to the cycle.
ui-setting-cycle-moved = “{ $name }” moved to position { $position } in the cycle.


ui-command-restore-window-positions = Stop arranging and put windows back
hud-windows-restored =
    Windows are back in place
    Tessera stopped arranging windows.
hud-windows-already =
    Your windows are already in place
    Tessera stopped arranging windows.
hud-windows-empty =
    There is no window to put back
    Tessera stopped arranging windows.
hud-windows-unavailable =
    Windows are not back in place yet
    Tessera stopped arranging windows but cannot read them now. Try again in a moment.
ui-arrange-again = Arrange again
hud-arrange-tray = In the tray, choose “{ $entry }”.

ui-working-progress = { $name } — { $placed } of { $total } in place
ui-working-moving = Moving { $app }
ui-working-opening = Opening { $app }
ui-working-checking = Checking what is missing
ui-working-cancel = Cancel
ui-working-done = Everything is in place.
ui-working-stopped = Canceled. Windows already moved stay where they are.
ui-working-monitor = Monitor disconnected. Using the primary monitor.
ui-working-closed = Closed and launching missing applications is off.
ui-working-missing = The application is not installed.
ui-working-timeout = No window appeared in time.
ui-working-workspace = Workspace unavailable.
ui-working-failed = Could not open or place the window.
ui-working-canceled = Canceled before this window.
ui-working-moved-by-user = You moved this window, so it stays where you put it.
ui-working-retry = Try again
ui-working-license = Opening a session requires Tessera Pro. No window changed. Your session is still saved.
ui-working-close = Close



ui-section-application-updates = Updates
ui-label-notify-new-version = Tell me about new versions
ui-help-notify-new-version = Once a day, Tessera reads the public list of versions. It sends no identifier; the server sees your internet address, as with any website.
ui-label-running-version = Version { $version }
ui-button-check-new-version = Check now
ui-new-version-never = Not checked yet.
ui-new-version-reading = Checking…
ui-new-version-none = You have the latest version.
ui-new-version-failed = Could not read the list of versions. Check your internet connection and try again.
ui-new-version-available = Tessera { $version } is available
ui-new-version-card = You use { $version }. The page with the changes opens in your browser.
ui-button-new-version-notes = See what is new
hud-new-version = You use { $version }. Tessera does not download or install anything. See About & Diagnostics.
ui-unavailable-new-version-flatpak = The Tessera Flatpak has no network access, so it does not look for new versions.

error-config-paused = Fix the file to change settings
error-window-stopped = Tessera stopped arranging: it lost contact with the window system
ui-config-back = Configuration read: tiling is back. Tessera read the corrected file, with no restart.
ui-config-off = Configuration read. Tiling stays off: the file has “tiling-enabled: false”.
ui-config-paused = Organization paused
ui-config-line = The configuration file has an error on line { $line }
ui-config-setting = The configuration file has a value that is not valid in { $setting }
ui-config-read = Tessera cannot read the configuration file
ui-config-paused-detail = Tiling is paused.
ui-config-unchanged = Tessera has not changed the file.
ui-config-open = Open the file
ui-config-preferences = Open Preferences
ui-config-unmoved = No window was moved. Tessera has not changed the file.
ui-config-tray = Tiling paused: error on line { $line }
ui-config-resumed = Tessera is arranging again
ui-config-restarted = Tessera restarted
ui-config-still = The windows stay where they are.
ui-config-retry = The file was read again and still has an error.
ui-config-retry-line = The file was read again. The error on line { $line } is still there.
ui-config-detail = Tessera does not understand this line: { $detail }
ui-config-lost = No contact with the window system: Tiling is stopped. Restart Tessera.
ui-config-no-contact = No contact
ui-config-state-paused = Paused
ui-config-stopped = Organization stopped
ui-config-tray-stopped = Tiling stopped: no contact with the window system
ui-config-login-read = Tiling paused: Tessera cannot read the configuration
ui-config-login-setting = Tiling paused: a value that is not valid in { $setting }
ui-config-login-line = Tiling paused: error on line { $line } of the configuration


hud-problem-sizes = Could not save the window sizes.
hud-problem-disk = The disk is full or the folder does not accept writes.
hud-problem-keys = { $count ->
    [one] The system refused one shortcut.
   *[other] The system refused { $count } shortcuts.
    }
hud-problem-held = Another program may already use the same keys.
hud-spoken = Tessera: { $text }
hud-spoken-warning = Tessera, warning: { $text }
hud-spoken-error = Tessera, error: { $text }
hud-notified-error = Error: { $text }
hud-problem-settings = { $count ->
    [one] One setting in the file was not used
   *[other] { $count } settings in the file were not used
    }
hud-problem-first = The first window arrangement failed.
hud-problem-start = { $count } notices at start
hud-problem-held-count = { $count } notices during the presentation
hud-problem-count = { $count } notices
hud-problem-see = See About & Diagnostics.
ui-problem-view = View issues
ui-problem-unknown = Tessera does not know “{ $setting }”.
ui-problem-unknown-title = Unknown setting in the settings file
ui-problem-value = Tessera cannot use the value of “{ $setting }”.
ui-problem-value-title = Value that is not valid in the settings file
ui-problem-rest = { $text } The other settings are in use.
ui-problem-retry = Try again
ui-problem-file = View in the file
ui-problem-arrange = Arrange again
ui-problem-log = Tessera log
ui-problem-open = Open the log folder
ui-problem-register = Register again
ui-problem-reread = I fixed it, read again
ui-problem-saved = Sizes and layouts saved.
ui-problem-failed = Still could not save.
ui-problem-registered = Shortcuts registered.
ui-problem-read = File read again, no errors.
ui-problem-arranged = Windows arranged.
ui-problem-no-answer = A window did not respond in time. The windows stayed where they were.

ui-integration-action-enable = Turn on…
ui-integration-retry = Try again…
ui-integration-result-on = Installed and on.
ui-integration-script-title = KWin script (KDE Plasma)
ui-integration-script-description = Lets Tessera list, focus, move and resize windows on KDE Plasma Wayland. It is installed only when you ask.
ui-integration-script-missing = The KDE Plasma integration is missing
ui-integration-script-question-enable = Turn on the KDE Plasma integration?
ui-integration-script-question-install = Install the KDE Plasma integration?
ui-integration-script-question-remove = Remove the KDE Plasma integration?
ui-integration-script-question-update = Update the KDE Plasma integration?
ui-integration-script-old = The KDE Plasma integration does not match this version of Tessera
ui-integration-script-off = The KDE Plasma integration is off
ui-integration-script-waiting = Waiting for KWin to answer.
ui-integration-script-consent-install = Install the Tessera script for KWin into { $path }? It lets Tessera list, focus, move and resize your windows on KDE Plasma Wayland. Tessera turns it on in the settings of KWin (kwinrc). With tiling on, your windows are arranged right after that. Nothing else is changed.
ui-integration-shell-missing = The GNOME integration is missing
ui-integration-shell-question-enable = Turn on the GNOME integration?
ui-integration-shell-question-install = Install the GNOME integration?
ui-integration-shell-question-remove = Remove the GNOME integration?
ui-integration-shell-question-update = Update the GNOME integration?
ui-integration-shell-old = The GNOME integration does not match this version of Tessera
ui-integration-shell-off = The GNOME integration is off
ui-integration-shell-waiting = Waiting for GNOME Shell to answer.
ui-integration-script-consent-remove = Turn off the Tessera script for KWin and delete { $path }? Tessera will stop arranging windows on KDE Plasma Wayland.
cli-kwin-script-enable-failed = KWin did not turn it on ({ $detail }). Turn it on in System Settings, on the page KWin Scripts.
cli-kwin-script-cleanup-warning = A cleanup step could not be completed ({ $detail }). Check the page KWin Scripts in System Settings.
cli-gnome-ext-next-login = Log out and in again to turn it on.
ui-control-unavailable-integration = Tessera cannot reach the window manager yet. See what is missing on the page "Areas and windows".
ui-integration-paused = Organization paused
cli-kwin-script-next-login = Log out and in again to turn it on.
ui-integration-missing-detail = Without it, Tessera cannot move windows in this session.
ui-integration-old-detail = With the installed version, Tessera cannot move windows in this session.
ui-integration-off-detail = While it is off, Tessera cannot move windows in this session.
ui-integration-installing = Installing the integration…
ui-integration-updating = Updating the integration…
ui-integration-enabling = Turning on the integration…
ui-integration-install-failed = Could not install the integration
ui-integration-update-failed = Could not update the integration
ui-integration-enable-failed = Could not turn on the integration
ui-integration-tray-install = Install the integration…
ui-integration-tray-update = Update the integration…
ui-integration-tray-enable = Turn on the integration…
ui-integration-confirm-update = Update
ui-integration-confirm-enable = Turn on

ui-command-show-shortcuts = Show the shortcuts on screen
ui-tray-shortcuts = Shortcuts on screen
ui-panel-hold = Hold, then press
ui-panel-toggle = opens and closes
ui-panel-close = closes
ui-panel-change = Change shortcuts…
ui-panel-active = in use
ui-panel-title = Shortcuts
ui-panel-layouts = Layouts
ui-panel-windows = Windows
ui-panel-monitors = Monitors
ui-panel-areas = Monitors and workspaces
ui-panel-line-size = Main area: smaller · larger
ui-panel-line-count = Main windows: more · fewer
ui-panel-line-focus = Focus: previous · next
ui-panel-line-swap = Swap: previous · next
ui-panel-line-focus-main = Focus the main one
ui-panel-line-swap-main = Swap with the main one
ui-panel-line-float = Float or tile
ui-panel-line-tiling = Turn tiling on or off
ui-panel-line-focus-side = Focus: previous · next
ui-panel-line-focus-number = { $count ->
        [2] Focus monitor { $first } or { $last }
       *[other] Focus monitor { $first } to { $last }
    }
ui-panel-line-move-side = Move: previous · next
ui-panel-line-move-number = { $count ->
        [2] Move to monitor { $first } or { $last }
       *[other] Move to monitor { $first } to { $last }
    }
ui-panel-line-area-side = Move to adjacent workspace
ui-panel-line-area-number = { $count ->
        [2] Move to workspace { $first } or { $last }
       *[other] Move to workspace { $first } to { $last }
    }



ui-welcome-title = Welcome to Tessera
ui-welcome-intro = Tessera arranges your open windows so that none covers another.
ui-welcome-before = Before
ui-welcome-after = After: { $layout }
ui-welcome-five = Five shortcuts to start
ui-welcome-all = All shortcuts
ui-welcome-login = Open Tessera when I log in
ui-welcome-arrange = Arrange my windows
ui-welcome-later = Not now
ui-welcome-permission = Give permission…
ui-welcome-missing = The Accessibility permission is missing
ui-welcome-missing-detail = Without it, Tessera cannot move windows.
ui-welcome-missing-asked = In System Settings, turn on Tessera under Privacy & Security → Accessibility.
ui-welcome-missing-asked-override = In System Settings, turn on Tessera under Privacy & Security → System & App Protection Override.
ui-welcome-connecting = Waiting for the window manager to respond.
ui-welcome-wait = Waiting for your answer
ui-welcome-granted = No window has moved yet. Tessera waits for your answer.
hud-tiling-left-off = Tessera is open, with tiling off
hud-first-arrangement = Your windows are arranged
ui-welcome-tray = Tessera menu in the tray
ui-welcome-menu = Tessera menu in the menu bar
ui-welcome-tooltip = Tessera: waiting for your answer to arrange the windows
ui-welcome-unavailable = Start at login is unavailable.
ui-welcome-installed = Integration installed
ui-welcome-relogin = Log out and in again to turn it on. Then open Tessera to arrange your windows.
ui-welcome-open = Open the welcome
ui-swap-offer-title = This swap does not fit here
ui-swap-conflict-column = { $first } and { $second } do not fit in the same column.
ui-swap-conflict-row = { $first } and { $second } do not fit in the same row.
ui-swap-conflict-one-column = The { $app } windows do not fit in the same column.
ui-swap-conflict-one-row = The { $app } windows do not fit in the same row.
ui-swap-conflict-anonymous = An application
ui-swap-conflict-single = { $app } does not fit in its assigned space.
ui-swap-conflict-unknown = These windows do not fit together here.
ui-swap-offer-fits = In this other layout, they do.
ui-swap-offer-outside = This layout is not in your cycle.
ui-swap-offer-incomplete = Tessera could not finish checking other layouts.
ui-swap-offer-no-fit = { $count ->
    [one] No other layout has room for the window.
   *[other] No other layout has room for the { $count } windows.
    }
ui-swap-offer-apply = Use this layout and swap
ui-swap-offer-dismiss = Dismiss
ui-swap-offer-undo = Undo
ui-swap-offer-receipt = { $first } and { $second } swapped places.
ui-swap-offer-receipt-one = The { $app } windows swapped places.
ui-swap-offer-now = Now
ui-swap-offer-suggested = Suggested
ui-swap-offer-description-now = Current layout: { $layout }.
ui-swap-offer-description-suggested = Suggested layout: { $layout }.
ui-swap-offer-open-layouts = Open Layouts to respond.

error-profile-time-missing = The time has no { $key }.
