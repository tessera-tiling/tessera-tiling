error-custom-layout-invalid-request = the custom layout request is invalid
error-custom-layout-protocol-version = the custom layout worker uses an incompatible protocol version
error-custom-layout-js-exception = the custom layout script failed
error-custom-layout-invalid-geometry = the custom layout returned invalid window geometry
error-custom-layout-timeout = the custom layout exceeded its execution time limit
error-custom-layout-unsupported-operation = the custom layout operation is not supported
error-custom-layout-internal = the custom layout worker failed
error-custom-layout-sandbox-unavailable = the custom layout operating-system sandbox is unavailable
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = could not load a custom layout script
log-warning-custom-layout-too-large = custom layout script exceeds the size limit
log-warning-mcp-allowed-tool-unknown = configured MCP allowed tool is unknown to this build
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = window frame is empty
# A script extends a native layout this build does not know.
error-layout-unknown-extension = unknown native layout extension { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = invalid window id { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = layout { $layout } does not expose { $command }
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = the layout evaluation thread panicked
ui-tab-agents = AI agents
ui-header-desc-agents = Let Claude, Codex or another agent work with your windows. You decide what it sees and changes.
ui-search-entry-agents = AI agents (MCP)
ui-preferences-mcp-enabled-help = Only programs that you open on this computer can connect.
ui-search-synonym-mcp = AI agents MCP assistant
ui-mcp-permission-title = Permission
ui-mcp-connect-title = Connect an agent
ui-mcp-command-copied = Text copied.
ui-button-mcp-copy = Copy
ui-mcp-activity-title = What the agents did
ui-mcp-activity-undo-title = Last layout change
ui-mcp-connect-format-cli = CLI command
ui-mcp-connect-format-json = mcpServers JSON
ui-mcp-connect-format-label = Connection format
# Pro page
ui-tab-activate = Activate
ui-header-desc-pro = Your license key and the features it unlocks.
error-license-malformed = This license key is not in a valid format.
error-license-unknown-key-id = This license key was signed with a key this version does not know. Update Tessera and try again.
error-license-bad-signature = This license key has an invalid signature.
error-license-unsupported-version = This license key uses a format this version does not support. Update Tessera and try again.
error-license-id-not-allowed = This license key is no longer accepted.
error-license-no-pro-entitlement = This license key does not include Tessera Pro.
error-license-too-large = This license key is too long.
error-license-file-unreadable = The license file { $path } cannot be read or holds no valid key. It was left unchanged.
error-license-file-write = The license file { $path } could not be written.
error-license-removed-meanwhile = The license was removed from this computer during the activation, so the key was not stored. To use Pro, activate the key again.
error-license-backup-exists = The license file { $path } could not be set aside because its backup already exists. Try again in a moment.
cli-license-status = Tessera Pro: { $status ->
        [licensed] active
       *[free] not active
    } (license file { $path })
cli-license-mismatch = Warning: this command reads { $path } and finds Tessera Pro { $status ->
        [licensed] active
       *[free] not active
    }, unlike the running Tessera. The two may use different state folders.
# Pro page.
ui-pro-about-license-summary = This program is under the Tessera End User License Agreement. Its core is free software under the GNU General Public License, version 3 or later. Third-party components keep their own licenses. The software is provided "as is", without warranty of any kind.
ui-pro-heading = Tessera Pro
ui-pro-description = Individual license. Pay once, no subscription.
ui-pro-features-heading = What Pro unlocks
ui-pro-feature-custom-layouts = Custom layout scripts
ui-pro-feature-mcp = MCP automation
ui-pro-feature-presets = Saved layout presets
ui-pro-feature-custom-layouts-detail = Write your own rules for placing windows.
ui-pro-feature-mcp-detail = Control Tessera with compatible agents and tools.
ui-pro-feature-presets-detail = Save combinations of layouts to reuse.
ui-pro-feature-context-profiles-detail = Switch settings as your work context changes.
ui-pro-feature-sync-detail = Use the same settings on all your computers, through a folder of yours.
ui-pro-feature-window-sessions-detail = Save what is open and where each window is, and open it all again later.
ui-pro-license-heading = Your license
ui-pro-status-free = Free mode
ui-pro-status-licensed = Licensed to { $name }
ui-pro-status-licensed-generic = Licensed
ui-pro-key-activate = Activate
ui-pro-remove-confirm = Remove the license from this computer
ui-pro-remove-effect = The Pro pages go away and their features stop. Nothing is deleted.
ui-pro-buy = Buy Tessera Pro
ui-pro-recover = Recover key
cli-profile-list-empty = No profiles are defined in the configuration.
cli-profile-status-active = Active profile: { $name }
cli-profile-status-none = No profile is active: the base configuration applies.
cli-profile-status-manual = Chosen by hand. Run "tessera profile auto" to let the conditions choose again.
cli-profile-status-automatic = Chosen automatically from the profile conditions.
cli-profile-used = The profile { $name } is in use until you run "tessera profile auto".
cli-profile-auto = The profile conditions choose the active profile again.
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = Context profiles
ui-header-desc-profiles = A profile changes some settings while its conditions are true. When they stop, the base configuration comes back.
ui-profiles-heading = Profiles
ui-profiles-order-hint = In automatic, the first one with everything true becomes active. The move buttons change the order.
ui-profiles-use-now = Use now
ui-profiles-active = Active profile: { $name }
ui-profiles-default = No profile is active: the base configuration applies.
ui-profiles-invalid = Ignored, with an error in the file: { $reason }
ui-profiles-in-use = In use
ui-profiles-changes = Changes { $changes }
ui-profiles-set = { $name }: { $value }
ui-profiles-reason = { $reason ->
        [manual] Chosen by you. It stays until you go back to automatic.
        [matched] It is the first in the list with everything true now.
        [settling] Another profile applies once the conditions stay stable.
        [held] Another profile waits for the focused application to settle.
       *[none] No profile has all its conditions met.
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] The connected monitors
        [time] The local time
        [focused-app] The focused application
       *[network] The network
    } cannot be read here, so conditions on it do not hold.
ui-pro-feature-context-profiles = Context profiles
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = Sync: off
cli-sync-folder = Sync: on, through { $folder }
cli-sync-machine = This machine: { $label } ({ $machine })
cli-sync-last-export = Last export: { $when }
cli-sync-last-import = Last import: { $when }
cli-sync-never = never
cli-sync-ago = { $seconds } s ago
cli-sync-machines = Machines seen: { $machines }
cli-sync-waiting = Waiting for the sync client: { $machines }
cli-sync-conflict = Conflict on { $key }: this machine has { $local }, { $label } has { $remote }
cli-sync-absent = (absent)
cli-sync-last-error = Last error: { $error }
ui-tab-sync = Sync
ui-header-desc-sync = Keep your settings the same on every machine through a shared folder.
ui-sync-heading = Sync between computers
ui-sync-description = Use the same settings on macOS, Windows and Linux through a folder of yours.
ui-sync-folder-unset = No folder chosen
ui-sync-disable = Turn off
ui-sync-status-idle = Up to date
ui-sync-status-waiting-client = Waiting for the sync client to deliver: { $machines }
ui-sync-take-local = Keep this one
ui-sync-take-remote = Use the one from { $label }
ui-sync-restored = These files or folders were missing, so Tessera brought back what it last synced.
ui-sync-conflict-notice = Nothing was lost: until you choose, each computer keeps its own value. The other changes from both are already in.
ui-sync-privacy-note = The folder holds your settings as plain, unencrypted files. Saved sessions name the applications you use.
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = Window sessions
ui-header-desc-window-sessions = Save your open applications and where each window is, and restore them later.
ui-window-sessions-heading = Save current session
ui-window-sessions-name = Name
ui-window-sessions-name-help = Lowercase letters, digits and hyphens.
ui-window-sessions-launch-missing-help = When restoring, opens installed applications that are not running.
ui-window-sessions-saved-heading = Saved sessions
ui-window-sessions-empty = No saved sessions
ui-window-sessions-misnamed = Files not listed: { $files }. A session name can have only the lowercase letters a to z, digits and hyphens, and at most 64 characters.
ui-window-sessions-delete-confirm = The session “{ $name }” will be deleted. Applications and windows do not change.
ui-window-sessions-entries = { $count ->
    [one] { $count } window
   *[other] { $count } windows
}
ui-window-sessions-saved-at = { $entries } · saved { $date }
ui-window-sessions-report = Last restore: { $name }
ui-window-sessions-outcome-placed = Placed
ui-window-sessions-outcome-already-placed = Already in place
ui-window-sessions-outcome-launched = Launched and placed
ui-window-sessions-outcome-not-launchable = Not found to launch
ui-window-sessions-outcome-not-running = Not running
ui-window-sessions-outcome-unmanaged = Not an application window; skipped
ui-window-sessions-outcome-timed-out = Did not appear in time
ui-window-sessions-outcome-output-missing = Monitor missing; placed on the main monitor
ui-window-sessions-outcome-workspace-unsupported = Workspace not supported on this system or monitor
ui-window-sessions-outcome-failed = Could not be placed
ui-tray-restore-session = Restore session
cli-session-list-empty = No window sessions are saved.
error-lease-pending = This license key needs online activation on this computer.
error-lease-too-large = The seat lease is too long.
error-lease-malformed = The seat lease is not in a valid format. Activate the key again.
error-lease-unknown-key-id = The seat lease was signed with a key this version does not know. Update Tessera.
error-lease-bad-signature = The seat lease has an invalid signature. Activate the key again.
error-lease-unsupported-version = The seat lease uses a format this version does not support. Update Tessera.
error-lease-seat-mismatch = The seat lease belongs to another computer or seat. Activate the key again.
error-lease-lifetime-too-long = The seat lease lasts longer than allowed. Activate the key again.
error-lease-future-issued = The seat lease was issued in the future. Check the system clock.
error-lease-expired = The seat lease has expired. Connect to the internet so Tessera can renew it.
error-lease-clock-rollback = The system clock is behind the last trusted time. Correct the clock. If it is already correct, connect to the internet to use Tessera Pro.
error-seat-damaged = The installation record is damaged. Activate the key again.
error-seat-confirm = Activate again even though this may use another of your 3 seats?
ui-pro-install-yes = Yes
error-seat-store-locked = The system credential store is locked. Unlock it and try again.
error-seat-store-waiting = Waiting for the system credential store. Respond to any access prompt.
error-seat-store-denied = The system credential store could not be accessed. Check its access settings and try again.
error-seat-issuer-unreachable = The activation service cannot be reached. Check the internet connection and try again.
error-seat-issuer-uncertain = The activation service did not answer in time. Try again: the same request is resumed.
error-seat-issuer-unavailable = The activation service is unavailable. Try again later.
error-seat-invalid-key = The activation service does not know this license key.
error-seat-update-required = This version of Tessera can no longer renew its seat. Update Tessera.
error-seat-rate-limited = Too many activation requests. Try again in a few minutes.
error-seat-license-inactive = This license is no longer active.
error-seat-exists = This computer already holds a seat for this key, but its local credential is missing. It is released when its lease ends; try again then, or use the recovery page.
error-seat-limit-reached = All 3 seats of this license are in use. Deactivate Tessera on another computer and try again when its lease has ended, { $time } at the earliest.
error-seat-cloned = This seat was copied to another computer, so it was suspended. Activate the key again on this computer.
error-seat-inactive = This computer's seat was released. Activate the key again to use Tessera Pro here.
ui-pro-activation-note = Activation goes online and uses one of the license's 3 seats. Tessera renews the seat every 7 days and works offline.
ui-pro-license-waiting = Waiting for the system credential store or the activation service. The system may ask you to unlock the store. Tessera continues to arrange your windows.
ui-pro-lease-until = Seat lease valid until { $time }
ui-pro-deactivate-confirm = Release this computer's seat
ui-pro-data-retained = Did you use Pro on this computer before? Your sessions, profiles, custom layouts and presets are still stored, and they come back when you activate.
ui-pro-remove-note = Removing the key works offline and does not release the seat; deactivate first to free it for another computer.
cli-license-lease = Seat lease valid until { $time }

ui-mcp-tool-description-get-tiling-state = Current layout, main-pane ratio and count, and tiling state.
ui-mcp-tool-description-list-windows = Managed windows and placement; window titles are not exposed.
ui-mcp-tool-description-list-workspaces = Workspaces known to the backend.
ui-mcp-tool-description-list-outputs = Connected displays with ids and geometry.
ui-mcp-tool-description-get-active-window = The focused window, if any.
ui-mcp-tool-description-get-capabilities = What the running backend can observe and change.
ui-mcp-tool-description-get-reconciliation = Whether observed window frames match requested positions.
ui-mcp-tool-description-select-layout = Select a layout by key.
ui-mcp-tool-description-select-custom-layout = Select a custom layout by key.
ui-mcp-tool-description-cycle-layout = Switch to the next or previous configured layout.
ui-mcp-tool-description-set-main-ratio = Set the main-pane ratio.
ui-mcp-tool-description-adjust-main-pane = Grow or shrink the main pane by its configured step.
ui-mcp-tool-description-focus-direction = Focus the neighboring window in a direction.
ui-mcp-tool-description-swap-direction = Swap the focused window with its neighbor in a direction.
ui-mcp-tool-description-focus-main = Focus the main pane.
ui-mcp-tool-description-swap-main = Swap the focused window with the main pane, or back.
ui-mcp-tool-description-swap-windows = Swap two windows by id. Two tiled windows on different displays also trade displays.
ui-mcp-tool-description-move-window-to-output = Move a window to another display.
ui-mcp-tool-description-throw-focused-to-workspace = Move the focused window to a workspace.
ui-mcp-tool-description-set-tiling = Turn tiling on or off.
ui-mcp-tool-description-focus-window = Focus a window by id.
ui-mcp-tool-description-set-window-floating = Set a window's floating state.
ui-mcp-tool-description-set-window-sticky = Show a window on every workspace.
ui-mcp-tool-description-move-window-to-workspace = Move a window to a workspace.
ui-mcp-tool-description-restore-last-arrangement = Restore the arrangement before the previous agent change.
ui-mcp-tool-description-assign-scratchpad = Assign the focused window as the floating scratchpad.
ui-mcp-tool-description-toggle-scratchpad = Show or hide the assigned scratchpad.
ui-mcp-tool-description-toggle-zoom-focused = Expand or restore the focused tiled window.
ui-mcp-tool-description-focus-previous-window = Focus the previously focused window.
ui-mcp-tool-description-select-previous-workspace = Return to the previously active workspace.
ui-mcp-tool-description-toggle-presentation-mode = Toggle presentation mode: silence the HUD, hide the scratchpad, and use smart gaps.
ui-mcp-tool-description-list-presets = List saved layout presets.
ui-mcp-tool-description-save-preset = Save the current workspace arrangement as a named preset.
ui-mcp-tool-description-apply-preset = Apply a saved preset to the active workspace.
ui-mcp-tool-description-equalize-splits = Reset pane and split ratios to equal defaults.
ui-mcp-tool-description-flip-bsp-split = Flip the focused BSP split orientation.
ui-mcp-tool-description-set-main-pane-count = Set the number of main-pane windows.
ui-mcp-tool-description-focus-same-app = Focus the next or previous window from the same app.
ui-mcp-tool-description-save-focused-window-rule = Save a floating or tiling rule for the focused window.
ui-mcp-tool-description-apply-batch = Apply up to 8 mutating commands atomically.
ui-mcp-tool-description-session-rules = Floating and workspace rules; window title patterns are hidden.
ui-mcp-tool-description-config-current = The preferences in effect.
ui-profiles-automatic = Choose the profile automatically
ui-sync-folder = Folder
ui-sync-now = Sync now
ui-sync-conflicts = Changed on both computers
ui-pro-feature-window-sessions = Window sessions
# The usage lines `tessera --help` lists for each subcommand of the official build. They are command syntax, the same in every language.
cli-help-license =
    license activate <file>|-
    license status|deactivate|remove
cli-help-layout =
    layout new <slug>
    layout check|watch <file>
cli-help-mcp = mcp
cli-help-profile = profile list|status|use <name>|auto
cli-help-session =
    session list|show <name>
    session save|restore|delete <name>
    session rename <old> <new>
cli-help-sync =
    sync status|disable|now
    sync set-folder <path>
    sync resolve <key> --take local|remote
ui-sync-change = Change folder…
ui-sync-start = Sync starts when you choose a folder that your cloud service already copies, such as Syncthing, iCloud Drive or OneDrive.
ui-sync-saved = Last saved on { $date }
ui-sync-update-other = Update Tessera on that computer. Until then, nothing is exchanged with it and nothing is lost.
ui-sync-retire = No longer use that computer? Delete the folder that starts with { $id } in { $path }.
ui-sync-newer = Uses a newer version of Tessera
ui-sync-received = Last change received { $minutes } min ago
ui-sync-unreachable = Tessera cannot find the folder
ui-sync-missing-detail = Your settings still apply here. What you change goes to the folder when it returns.
ui-sync-retry = Look again
ui-sync-out-of-reach = Out of reach
ui-sync-wait-folder = Waiting for the folder
ui-sync-update-here = Update Tessera on this computer. Until then, nothing is exchanged with the newer computer and nothing is lost.
ui-sync-wait-update = Waiting for the other computers to be updated
ui-sync-computers = Computers
ui-sync-alone = On the other computer, also with Tessera Pro, choose this same folder.
ui-sync-gap = Gap between windows
ui-sync-layouts = Layouts and cycle
ui-sync-cycle = Your layout cycle
ui-sync-this = This computer · { $status }
ui-sync-choice = Your choice is needed on settings that changed on both
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = Base combination 1 becomes the right key on each system:
ui-sync-monitors-note = Which ones, and the layout of each
ui-sync-edges-note = The one of this computer and of each monitor
ui-sync-style-note = Each system has its own
ui-sync-tiling-note = Turning it on or off here does not change the other computers
ui-sync-unknown = Unknown layout
ui-sync-unknown-id = Unknown layout ({ $id })
ui-sync-empty-cycle = No layouts
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = No other computer yet
ui-sync-here = Here: { $value }
ui-sync-there = { $label }: { $value }
ui-sync-removed = Characters that cannot be shown were left out here. The saved value keeps them.
ui-sync-shared = Goes to every computer
ui-sync-rules = Window rules
ui-sync-shortcuts = Shortcuts
ui-sync-sessions = Window sessions and context profiles
ui-sync-local = Stays on this computer
ui-sync-monitors = Monitors
ui-sync-edges = Distance from screen edges
ui-sync-style = Preferences style
ui-sync-tiling = Arrange windows
ui-sync-paths = Folder and file paths
ui-sync-permissions = License key and agent permissions
ui-mcp-action-apply-batch = Join changes
ui-mcp-action-list-windows = See windows, without titles
ui-mcp-action-get-active-window = See the focused window
ui-mcp-action-focus-window = Focus a window
ui-mcp-action-focus-direction = Focus the window beside it
ui-mcp-action-focus-main = Focus the main pane
ui-mcp-action-focus-previous-window = Go back to the previous window
ui-mcp-action-focus-same-app = Focus another window of the same app
ui-mcp-action-swap-direction = Swap with the window beside it
ui-mcp-action-swap-main = Swap with the main pane
ui-mcp-action-swap-windows = Swap two windows
ui-mcp-action-set-window-floating = Float or tile
ui-mcp-action-set-window-sticky = Pin to all workspaces
ui-mcp-action-toggle-zoom-focused = Zoom the focused window
ui-mcp-action-assign-scratchpad = Put the window in the drawer
ui-mcp-action-toggle-scratchpad = Show or hide the drawer
ui-mcp-action-get-tiling-state = See the current layout
ui-mcp-action-list-presets = See presets
ui-mcp-action-get-reconciliation = Check that windows are in place
ui-mcp-action-select-layout = Choose a layout
ui-mcp-action-select-custom-layout = Choose a custom layout
ui-mcp-action-cycle-layout = Go to the next layout
ui-mcp-action-apply-preset = Use a saved arrangement
ui-mcp-action-set-main-ratio = Set the main pane size
ui-mcp-action-adjust-main-pane = Grow or shrink the main pane
ui-mcp-action-set-main-pane-count = Set how many windows the main pane has
ui-mcp-action-equalize-splits = Make sizes equal
ui-mcp-action-flip-bsp-split = Flip the split
ui-mcp-action-restore-last-arrangement = Undo the last agent change
ui-mcp-action-list-workspaces = See workspaces
ui-mcp-action-list-outputs = See monitors
ui-mcp-action-move-window-to-output = Move to another monitor
ui-mcp-action-move-window-to-workspace = Move a window to a workspace
ui-mcp-action-throw-focused-to-workspace = Send the focused window to a workspace
ui-mcp-action-select-previous-workspace = Go back to the previous workspace
ui-mcp-action-session-rules = See rules
ui-mcp-action-config-current = See preferences
ui-mcp-action-get-capabilities = See what this system allows
ui-mcp-action-save-focused-window-rule = Create a rule for the window
ui-mcp-action-save-preset = Save the arrangement
ui-mcp-action-set-tiling = Turn tiling on or off
ui-mcp-action-toggle-presentation-mode = Presentation mode
ui-mcp-subject-windows = Windows
ui-mcp-subject-layouts = Layouts
ui-mcp-subject-places = Workspaces and monitors
ui-mcp-subject-settings = Tessera settings
ui-mcp-subject-monitors = Monitors
ui-mcp-level-none = Nothing
ui-mcp-level-see = See
ui-mcp-level-change = Change
ui-mcp-tools-title = What an agent may do
ui-mcp-enabled-off = Off: no agent can reach Tessera.
ui-mcp-all-see = An agent sees these subjects and changes nothing.
ui-mcp-all-see-off = Once on, an agent sees these subjects and changes nothing.
ui-mcp-change-subject = An agent sees and changes: { $subject }.
ui-mcp-change-off = Once on, an agent sees and changes: { $subject }.
ui-mcp-see-subject = An agent only sees: { $subject }.
ui-mcp-see-off = Once on, an agent only sees: { $subject }.
ui-mcp-only-see = Only sees: { $subject }.
ui-mcp-no-subject = No access: { $subject }.
ui-mcp-exceptions = With exceptions: { $subject }.
ui-mcp-partial = Only a part: { $count } of { $total } actions.
ui-mcp-word-windows = windows
ui-mcp-windows-none = Does not see your windows.
ui-mcp-windows-see = Sees which ones are open, without titles.
ui-mcp-windows-change = Sees, focuses, swaps, zooms and puts away windows.
ui-mcp-word-layouts = layouts
ui-mcp-layouts-none = Does not see the current layout.
ui-mcp-layouts-see = Sees the current layout and the presets.
ui-mcp-layouts-change = Sees and switches the layout, and changes sizes.
ui-mcp-word-places = workspaces and monitors
ui-mcp-places-none = Does not see your workspaces or monitors.
ui-mcp-places-see = Sees which ones exist.
ui-mcp-places-change = Sees them, and moves windows between them.
ui-mcp-word-settings = settings
ui-mcp-settings-none = Does not see your settings.
ui-mcp-settings-see = Sees your rules and preferences.
ui-mcp-settings-change = Sees them, creates rules and presets that stay saved, and pauses tiling.
ui-mcp-word-monitors = monitors
ui-mcp-monitors-none = Does not see your monitors.
ui-mcp-monitors-change = Sees them, and moves windows between them.
ui-mcp-keep-one = Keep one permission. Use the switch above to block all access.
ui-mcp-batch-help = Up to 8 allowed changes, excluding custom layouts and undo.
ui-mcp-unknown-title = Names Tessera does not know
ui-mcp-no-access = Grants no access
ui-mcp-remove = Remove
ui-mcp-undo = Undo
ui-mcp-undone = Undone
ui-mcp-retry = Try again
ui-mcp-choose = Choose yours and copy one text to it.
ui-mcp-connect-button = Connect an agent…
ui-mcp-which = Which agent do you use?
ui-mcp-other = Another agent
ui-mcp-terminal = Run this in the terminal.
ui-mcp-open-claude = Open a new Claude Code session.
ui-mcp-open-codex = Open a new Codex session.
ui-mcp-file = In Claude, open Settings, Developer, Edit Config. Add this to the file.
ui-mcp-open-desktop = Quit Claude fully and open it again.
ui-mcp-server = Paste this in your agent’s MCP server settings.
ui-mcp-restart = Restart the agent.
ui-mcp-keep-others = If mcpServers already exists, add only the “tessera” part and keep the others.
ui-mcp-path-refused = Tessera is in a folder whose path has one of these signs: $ ` % “ ” „. The Windows terminals change them, so there is no command to copy. Move Tessera to a folder without these signs.
ui-mcp-check = To check the connection, run
ui-mcp-active = Active

ui-mcp-none-connected = No agent connected
ui-mcp-connected = Connected: { $names }
ui-mcp-away = { $name } is not connected. Last seen { $time }. It reconnects when used.
ui-mcp-reported = Each agent reports its own name.
ui-mcp-another = Connect another…
ui-mcp-unnamed = Unnamed agent
ui-mcp-now = just now
ui-mcp-minutes = { $count ->
    [one] { $count } minute ago
   *[other] { $count } minutes ago
    }
ui-mcp-wait = Waiting for a connection. It will appear here.
ui-mcp-arrived = { $name } connected. You can close this window.

ui-mcp-recent = { $count ->
    [one] { $count } recent action
   *[other] { $count } recent actions
    }
ui-mcp-see-all = See all…
ui-mcp-done = Done
ui-mcp-no-change = Already so
ui-mcp-refused = Refused
ui-mcp-unconfirmed = Not confirmed
ui-mcp-history = Agent activity
ui-mcp-history-note = The last 50 actions since Tessera started. Window titles are never kept.
ui-mcp-kept = What you changed later stays as it is.
ui-mcp-refused-count = { $count ->
    [one] { $count } refused
   *[other] { $count } refused
}

ui-working-open = Open
ui-working-set = Set shortcut
ui-working-change = Change
ui-working-remove = Remove
ui-working-choose = Save what is open now…
ui-working-windows = Open windows
ui-working-windows-help = Choose which windows go in the session.
ui-working-none = There is no open window to save.
ui-working-set-for = Set shortcut for { $name }
ui-working-change-for = Change shortcut for { $name }
ui-working-remove-for = Remove shortcut for { $name }
ui-working-pick = Choose a window
ui-working-one = Save 1 window
ui-working-save = Save { $count } windows
ui-working-replace = Saving replaces this session’s windows and keeps its shortcut.
ui-working-space = Sessions use the current workspace on this system.
ui-working-refused = The system refused this shortcut.



ui-pe-new = New profile…
ui-pe-edit = Edit profile
ui-pe-fix = Fix…
ui-pe-up = Move up
ui-pe-down = Move down
ui-pe-file = See in the configuration file
ui-pe-empty = No profiles yet. Start with your current monitors, layouts and spacing.
ui-pe-name = Name
ui-pe-slug = In the file · { $value }
ui-pe-when = When all of these are true
ui-pe-connected = Monitor { $value } connected
ui-pe-missing = Monitor { $value } disconnected
ui-pe-monitors = Connected monitors
ui-pe-net = Network
ui-pe-network = Network · { $value }
ui-pe-mac = macOS hides the Wi-Fi name. Any network on this interface matches.
ui-pe-windows = Tessera cannot read the network on Windows.
ui-pe-offline = No network available
ui-pe-app = Application in focus
ui-pe-time = Time of day
ui-pe-from = Start (hh:mm)
ui-pe-to = End (hh:mm)
ui-pe-mon = Mon
ui-pe-tue = Tue
ui-pe-wed = Wed
ui-pe-thu = Thu
ui-pe-fri = Fri
ui-pe-sat = Sat
ui-pe-sun = Sun
ui-pe-changes = What changes
ui-pe-layout = Layout on { $value }
ui-pe-gap = Gap between windows (px)
ui-pe-pad = Screen margin (px)
ui-pe-kept = Written by hand in the file
ui-pe-unknown = Tessera does not know these fields. When you save, they become comments in the file:
ui-pe-preview = What goes in the file
ui-pe-save = Save profile
ui-pe-delete = Delete profile
ui-pe-confirm = Delete “{ $value }”?
ui-pe-warning = This also removes handwritten settings.
ui-pe-failed = Nothing changed. { $value }
ui-pe-now = Applies now
ui-pe-true = Its conditions are true now
ui-pe-false = Does not apply now
ui-pe-manual = Chosen by you, but its conditions are not true now
ui-pe-first = Its conditions are true, but “{ $value }” comes first.
ui-pe-because = { $verdict }: { $reasons }.
ui-pe-and = { $first } and { $next }
ui-pe-comma = { $first }, { $next }
ui-pe-is-connected =
    { $count ->
        [one] { $names } connected
       *[other] { $names } connected
    }
ui-pe-not-connected =
    { $count ->
        [one] { $names } not connected
       *[other] { $names } not connected
    }
ui-pe-none-connected = none of { $names } is connected
ui-pe-at-least = monitors connected: { $count }, at least { $limit } needed
ui-pe-at-most = monitors connected: { $count }, at most { $limit } allowed
ui-pe-in-time = { $now } is in { $range }
ui-pe-out-of-time = { $now } is outside { $range }
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }, { $days }
ui-pe-every-day = every day
ui-pe-weekdays = Mon to Fri
ui-pe-in-focus = { $name } in focus
ui-pe-not-in-focus = { $name } is not in focus
ui-pe-on-network = network { $name }
ui-pe-other-network = the network is not { $name }
ui-pe-on-interface = network through { $name }
ui-pe-other-interface = the network does not go through { $name }
ui-pe-no-network = no network
ui-pe-name-hidden = macOS does not tell the Wi-Fi name ({ $name })
ui-pe-name-unread = Tessera cannot read the Wi-Fi name on this system ({ $name })
ui-pe-unread = { $fact } ({ $reason })
ui-pe-known = Known
ui-pe-pending = Not yet observed
ui-pe-permission = Permission missing
ui-pe-service = Service unavailable
ui-pe-unsupported = Unavailable on this system
ui-pe-need-name = Give the profile a name.
ui-pe-long = Use up to 64 characters.
ui-pe-duplicate = This name is in use.
ui-pe-bad-time = Choose different start and end times.
ui-pe-need-day = Select at least one day.
ui-pe-need-when = Select at least one condition.
ui-pe-need-set = Select at least one change.
ui-pe-bad-px = Spacing must be 0 to 100 px.
ui-pe-invalid = Check the handwritten fields.

ui-pe-range-overnight = from { $from } to { $to } the next day, starting { $days }

ui-pe-in-range = the time is in { $range }

ui-pe-out-of-range = the time is outside { $range }
