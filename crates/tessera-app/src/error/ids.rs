// SPDX-License-Identifier: GPL-3.0-or-later
//! The message ids this crate renders through [`tessera_i18n`].

use tessera_i18n::{Message, ids};

/// Message ids this crate renders through [`tessera_i18n`].
///
/// The catalogs are owned by `tessera-i18n`; a missing id resolves to the id
/// itself, never to panicking or to English prose defined here.
///
/// Renaming a constant is a source change; renaming its value needs a matching
/// catalog change in every shipped locale.
pub mod message_ids {
    use super::{Message, ids};

    // Declares the ids and [`ALL`], so a new id cannot be left out of the list the parity tests walk.
    macro_rules! declare_ids {
        ($($(#[$meta:meta])* pub const $name:ident: Message = $id:path;)*) => {
            $($(#[$meta])* pub const $name: Message = $id;)*
            /// Every message id declared in this module.
            pub const ALL: &[Message] = &[$($name),*];
        };
    }

    declare_ids! {
    /// No absolute `XDG_CONFIG_HOME` and no `HOME`: the configuration location
    /// cannot be derived.
    pub const CONFIG_PATH: Message = ids::ERROR_APP_CONFIG_PATH;
    /// Both legacy and Windows configuration files exist; the collision must
    /// be resolved explicitly.
    pub const CONFIG_PATH_COLLISION: Message = ids::ERROR_APP_CONFIG_PATH_COLLISION;
    /// On Windows, `%APPDATA%` is missing and no existing legacy configuration file exists.
    pub const CONFIG_PATH_APPDATA: Message = ids::ERROR_APP_CONFIG_PATH_APPDATA;
    /// The configuration could not be moved from its legacy folder to the native one.
    pub const CONFIG_MIGRATION: Message = ids::ERROR_APP_CONFIG_MIGRATION;
    /// The configuration was moved from its legacy folder to the native one.
    pub const CONFIG_MIGRATED: Message = ids::LOG_INFO_APP_CONFIG_MIGRATED;
    /// A configuration file exists in the legacy and in the native folder; the native one is kept.
    pub const CONFIG_DUPLICATE: Message = ids::LOG_WARNING_APP_CONFIG_DUPLICATE;
    /// The configuration file exists but could not be loaded.
    pub const CONFIG_LOAD: Message = ids::ERROR_APP_CONFIG_LOAD;
    /// The configuration file could not be saved.
    pub const CONFIG_SAVE: Message = ids::ERROR_APP_CONFIG_SAVE;
    /// The same, while the change applies and its save is tried again.
    pub const CONFIG_SAVE_OPEN: Message = ids::ERROR_APP_CONFIG_SAVE_OPEN;
    /// The short sentence a preferences window shows when a valid change
    /// could not be written; the system error stays out of it.
    pub const CHANGE_NOT_SAVED: Message = ids::UI_FEEDBACK_NOT_SAVED;
    /// Built-in defaults are in use because no configuration file exists yet.
    pub const CONFIG_DEFAULTS: Message = ids::LOG_INFO_APP_CONFIG_DEFAULTS;
    /// A shortcut binding names an undefined modifier group, or a group lists
    /// a modifier Tessera does not know; the detail names which.
    pub const CONFIG_SHORTCUT: Message = ids::ERROR_CONFIG_INVALID_SHORTCUT;
    /// `TESSERA_LANG` named a language that is not shipped.
    pub const LANGUAGE_OVERRIDE: Message = ids::LOG_WARNING_APP_LANGUAGE_OVERRIDE;
    /// The configuration location could not be checked for a legacy file.
    pub const CONFIG_PATH_CHECK_FAILED: Message = ids::LOG_WARNING_APP_CONFIG_PATH_CHECK_FAILED;
    /// The backend's readiness descriptor cannot be duplicated: the loop polls.
    pub const DESCRIPTOR_DUPLICATE: Message = ids::LOG_WARNING_APP_DESCRIPTOR_DUPLICATE;
    /// The backend's readiness descriptor cannot be watched: the loop polls.
    pub const DESCRIPTOR_WATCH: Message = ids::LOG_WARNING_APP_DESCRIPTOR_WATCH;
    /// The wake channel cannot be duplicated: cross-thread input waits for the heartbeat.
    pub const WAKE_CHANNEL_DUPLICATE: Message = ids::LOG_WARNING_APP_WAKE_CHANNEL_DUPLICATE;
    /// The wake channel cannot be watched: cross-thread input waits for the heartbeat.
    pub const WAKE_CHANNEL_WATCH: Message = ids::LOG_WARNING_APP_WAKE_CHANNEL_WATCH;
    /// A backend reconciliation failed and is retried on the next tick.
    pub const BACKEND_RETRY: Message = ids::LOG_WARNING_APP_BACKEND_RETRY;
    /// A mouse-window swap could not be completed.
    pub const LOG_EVENTS_MOUSE_SWAP_FAILED: Message = ids::LOG_WARNING_EVENTS_MOUSE_SWAP_FAILED;
    /// The tray icon could not be spawned; the controller runs without it.
    pub const TRAY_UNAVAILABLE: Message = ids::LOG_WARNING_APP_TRAY_UNAVAILABLE;
    /// The autostart state could not be read; the setting is shown as off.
    pub const AUTOSTART_STATE_UNREADABLE: Message = ids::LOG_WARNING_APP_AUTOSTART_STATE_UNREADABLE;
    /// No backend could be started: the registry selected no session at
    /// start-up. Start-up only; a failure of a backend that did start is
    /// [`BACKEND_RUNTIME`], and an operation it has no facet for is
    /// [`BACKEND_UNSUPPORTED`].
    pub const BACKEND: Message = ids::ERROR_APP_BACKEND;
    /// The running backend could not complete an operation: reading the
    /// inventory or the events, registering shortcuts, sending a frame or
    /// another effect.
    pub const BACKEND_RUNTIME: Message = ids::ERROR_APP_BACKEND_RUNTIME;
    /// The running backend has no facet for the requested effect; the detail
    /// names the effect.
    pub const BACKEND_UNSUPPORTED: Message = ids::ERROR_APP_BACKEND_UNSUPPORTED;
    /// The focus was sent to an output with no window to take it.
    pub const OUTPUT_WITHOUT_WINDOW: Message = ids::ERROR_APP_OUTPUT_WITHOUT_WINDOW;
    /// The backend has no window picker facet.
    pub const BACKEND_UNSUPPORTED_PICKER: Message = ids::ERROR_APP_BACKEND_UNSUPPORTED_PICKER;
    /// The backend reports no window metadata, so window rules and workspace assignments cannot match.
    pub const OBSERVATION_WINDOW_METADATA_UNSUPPORTED: Message = ids::ERROR_OBSERVATION_WINDOW_METADATA_UNSUPPORTED;
    /// One window of the inventory could not be observed.
    pub const OBSERVATION_WINDOW_FAILED: Message = ids::ERROR_OBSERVATION_WINDOW_FAILED;
    /// One output of the inventory could not be observed.
    pub const OBSERVATION_OUTPUT_FAILED: Message = ids::ERROR_OBSERVATION_OUTPUT_FAILED;
    /// The outputs outnumber the identities the session can give them.
    pub const OUTPUT_IDENTITY_SPACE_EXHAUSTED: Message = ids::ERROR_APP_OUTPUT_IDENTITY_SPACE_EXHAUSTED;
    /// The backend is unusable after a failed observation.
    pub const BACKEND_UNUSABLE_OBSERVATION: Message = ids::ERROR_APP_BACKEND_UNUSABLE_OBSERVATION;
    /// The capability behind an operation is not available in this session:
    /// the integration is missing, the permission was refused, or the session
    /// was invalidated.
    pub const BACKEND_CAPABILITY_UNAVAILABLE: Message = ids::ERROR_APP_BACKEND_CAPABILITY_UNAVAILABLE;
    /// The backend cannot tile: it does not offer an operation the tiling
    /// minimum requires.
    pub const BACKEND_MISSING_OPERATION: Message = ids::ERROR_APP_BACKEND_MISSING_OPERATION;
    /// The preferences window's sentence for tiling refused until the
    /// Accessibility permission is granted (the only permission refusal a
    /// backend reports, macOS).
    pub const TILING_NEEDS_PERMISSION: Message = ids::ERROR_APP_TILING_NEEDS_PERMISSION;
    /// Another process already owns the KWin script endpoint's bus name, so the KWin script
    /// would talk to it instead of the daemon.
    pub const KWIN_SERVICE_NAME_TAKEN: Message = ids::ERROR_APP_KWIN_SERVICE_NAME_TAKEN;
    /// `tessera gnome-extension` needs the user's consent and has no terminal to ask on.
    pub const GNOME_EXTENSION_NEEDS_CONSENT: Message = ids::ERROR_APP_GNOME_EXTENSION_NEEDS_CONSENT;
    /// The GNOME Shell extension files could not be read, written or removed.
    pub const GNOME_EXTENSION_FAILED: Message = ids::ERROR_APP_GNOME_EXTENSION_FAILED;
    /// `tessera kwin-script` needs the user's consent and has no terminal to ask on.
    pub const KWIN_SCRIPT_NEEDS_CONSENT: Message = ids::ERROR_APP_KWIN_SCRIPT_NEEDS_CONSENT;
    /// The KWin script files could not be read, written or removed.
    pub const KWIN_SCRIPT_FAILED: Message = ids::ERROR_APP_KWIN_SCRIPT_FAILED;
    /// The operation exists and was refused by permission or policy.
    pub const OPERATION_PERMISSION_REQUIRED: Message = ids::ERROR_APP_OPERATION_PERMISSION_REQUIRED;
    /// The request never reached the window manager.
    pub const OPERATION_REQUEST_FAILED: Message = ids::ERROR_APP_OPERATION_REQUEST_FAILED;
    /// The start-at-login switch could not be changed; the detail names why.
    pub const AUTOSTART_FAILED: Message = ids::ERROR_APP_AUTOSTART_FAILED;
    /// The confirmation deadline elapsed before the change was observed.
    pub const OPERATION_CONFIRMATION_TIMEOUT: Message = ids::ERROR_APP_OPERATION_CONFIRMATION_TIMEOUT;
    /// The observed state satisfies only part of the requested change.
    pub const OPERATION_INCOMPLETE_OBSERVATION: Message = ids::ERROR_APP_OPERATION_INCOMPLETE_OBSERVATION;
    /// A newer intent replaced the operation.
    pub const OPERATION_SUPERSEDED: Message = ids::ERROR_APP_OPERATION_SUPERSEDED;
    /// The window changed because of an external gesture.
    pub const OPERATION_EXTERNAL_CHANGE: Message = ids::ERROR_APP_OPERATION_EXTERNAL_CHANGE;
    /// The window manager or the client refused to change the decorations.
    pub const OPERATION_DECORATIONS_REFUSED: Message = ids::ERROR_APP_OPERATION_DECORATIONS_REFUSED;
    /// The compositor does not move or resize a full-screen window.
    pub const OPERATION_WINDOW_FULLSCREEN: Message = ids::ERROR_APP_OPERATION_WINDOW_FULLSCREEN;
    /// The compositor marks the window fixed size, so it cannot be moved or resized.
    pub const OPERATION_WINDOW_FIXED: Message = ids::ERROR_APP_OPERATION_WINDOW_FIXED;
    /// The compositor integration was disabled while the request was pending.
    pub const OPERATION_EXTENSION_DISABLED: Message = ids::ERROR_APP_OPERATION_EXTENSION_DISABLED;
    /// The request belonged to an integration session that was replaced.
    pub const OPERATION_STALE_EPOCH: Message = ids::ERROR_APP_OPERATION_STALE_EPOCH;
    /// The target window no longer exists in the compositor.
    pub const OPERATION_WINDOW_NOT_FOUND: Message = ids::ERROR_APP_OPERATION_WINDOW_NOT_FOUND;
    /// The target workspace does not exist in the compositor.
    pub const OPERATION_WORKSPACE_NOT_FOUND: Message = ids::ERROR_APP_OPERATION_WORKSPACE_NOT_FOUND;
    /// The daemon lifecycle could not advance: signal delivery or the systemd
    /// notification protocol failed.
    pub const LIFECYCLE: Message = ids::ERROR_APP_LIFECYCLE;
    /// A window's decorations could not be given back when the controller
    /// stopped.
    pub const DECORATIONS_RESTORE: Message = ids::ERROR_APP_DECORATIONS_RESTORE;
    /// Windows that a put-back moved do not show their first place.
    pub const WINDOWS_NOT_BACK: Message = ids::ERROR_APP_WINDOWS_NOT_BACK;
    /// The log subscriber could not be installed; the command still runs.
    pub const LOGGING_INIT: Message = ids::ERROR_APP_LOGGING_INIT;
    /// A command was rejected by the tiling core.
    pub const COMMAND: Message = ids::ERROR_APP_COMMAND;
    /// A command no extension of this build runs: its feature is not in this build.
    pub const COMMAND_UNAVAILABLE: Message = ids::ERROR_COMMAND_UNAVAILABLE;
    /// `tessera profile use` named a profile the configuration does not define.
    pub const PROFILE_NOT_FOUND: Message = ids::ERROR_PROFILE_NOT_FOUND;
    /// A profile name or entry is not valid.
    pub const PROFILE_INVALID: Message = ids::ERROR_PROFILE_INVALID;
    /// The GTK application does not carry [`crate::APPLICATION_ID`].
    pub const APPLICATION_ID: Message = ids::ERROR_APP_APPLICATION_ID;
    /// Another controller of this session already runs, and this platform has no
    /// `GApplication` bus name to forward to it.
    pub const ALREADY_RUNNING: Message = ids::ERROR_APP_ALREADY_RUNNING;
    /// `tessera service reload` found no running controller to signal.
    pub const SERVICE_NOT_RUNNING: Message = ids::ERROR_APP_SERVICE_NOT_RUNNING;
    /// The command line found no running controller to answer it.
    pub const NOT_RUNNING: Message = ids::ERROR_APP_NOT_RUNNING;
    /// The running controller is still starting, so it answers no command yet.
    pub const STARTING: Message = ids::ERROR_APP_STARTING;
    /// The controller runs, but the compositor's side of the connection is not there yet.
    pub const AWAITING_DESKTOP: Message = ids::ERROR_APP_AWAITING_DESKTOP;
    /// A second launch handed Preferences to the instance already running.
    pub const REOPEN_FORWARDED: Message = ids::UI_APP_REOPEN_FORWARDED;
    /// Command-line arguments were not understood.
    pub const USAGE: Message = ids::ERROR_APP_USAGE;
    /// The GTK event loop could not start or exited with a failure code.
    pub const GTK: Message = ids::ERROR_APP_GTK;
    /// No user interface provider can serve this session; the typed refusals list why each was passed over.
    pub const UI_NO_PROVIDER_AVAILABLE: Message = ids::ERROR_APP_UI_NO_PROVIDER_AVAILABLE;
    /// UI provider refusal: its platform's provider is not compiled into the build.
    pub const UI_UNAVAILABLE_NOT_COMPILED: Message = ids::ERROR_UI_PROVIDER_NOT_COMPILED;
    /// UI provider refusal: the session has no display to draw on.
    pub const UI_UNAVAILABLE_NO_DISPLAY: Message = ids::ERROR_UI_PROVIDER_NO_DISPLAY;
    /// UI provider refusal: the plugin library is not installed, with `$path`.
    pub const UI_UNAVAILABLE_PLUGIN_MISSING: Message = ids::ERROR_UI_PROVIDER_PLUGIN_MISSING;
    /// UI provider refusal: the plugin library did not load, with `$path` and `$error`.
    pub const UI_UNAVAILABLE_PLUGIN_CANNOT_LOAD: Message = ids::ERROR_UI_PROVIDER_PLUGIN_CANNOT_LOAD;
    /// UI provider refusal: the plugin was built for another ABI, compiler or `tessera-ui`,
    /// with `$path`, `$found` and `$expected`.
    pub const UI_UNAVAILABLE_PLUGIN_MISMATCH: Message = ids::ERROR_UI_PROVIDER_PLUGIN_MISMATCH;
    /// UI provider refusal: the plugin location is not trusted, with `$path` and `$fault`
    /// (`writable`, `owner` or `kind`: [`tessera_ui::LocationFault::token`]).
    pub const UI_UNAVAILABLE_PLUGIN_UNSAFE: Message = ids::ERROR_UI_PROVIDER_PLUGIN_UNSAFE;
    /// UI provider refusal: the provider is not the session desktop's toolkit, with `$desktop`.
    pub const UI_UNAVAILABLE_NOT_DESKTOP_TOOLKIT: Message = ids::ERROR_UI_PROVIDER_NOT_DESKTOP_TOOLKIT;
    /// UI provider refusal: the provider is not the toolkit of a session that names no desktop.
    pub const UI_UNAVAILABLE_NOT_DESKTOP_TOOLKIT_UNNAMED: Message = ids::ERROR_UI_PROVIDER_NOT_DESKTOP_TOOLKIT_UNNAMED;
    /// A preferences change could not be applied yet.
    pub const PREFERENCES_CHANGE: Message = ids::ERROR_APP_PREFERENCES_CHANGE;
    /// No layout suggestion is pending for the output named in the detail.
    pub const LAYOUT_SUGGESTION_NONE: Message = ids::ERROR_LAYOUT_SUGGESTION_NONE;
    /// The preference was saved or its runtime effect was attempted, but a later stage failed.
    pub const PREFERENCES_PARTIAL: Message = ids::ERROR_APP_PREFERENCES_PARTIAL;
    /// The preferences could not be written to the configuration.
    pub const PREFERENCES_CONFIG: Message = ids::ERROR_APP_PREFERENCES_CONFIG;
    /// A layout was not remembered because the configuration holds a malformed
    /// value under the extension key named by the detail.
    pub const LAYOUT_MALFORMED: Message = ids::ERROR_APP_LAYOUT_MALFORMED;
    /// The running platform has no provider for an autostart or tray request.
    pub const PLATFORM_UNSUPPORTED: Message = ids::ERROR_APP_PLATFORM_UNSUPPORTED;
    /// The tray icon could not be published.
    pub const TRAY: Message = ids::ERROR_APP_TRAY;
    /// The desktop session has no window-manager backend; the detail is the
    /// `XDG_CURRENT_DESKTOP` and `XDG_SESSION_TYPE` that were detected.
    pub const PLATFORM_UNSUPPORTED_BACKEND: Message = ids::ERROR_APP_PLATFORM_UNSUPPORTED_BACKEND;
    /// The platform has no compiled-in UI provider.
    pub const PLATFORM_UNSUPPORTED_UI: Message = ids::ERROR_APP_PLATFORM_UNSUPPORTED_UI;
    /// `tessera-gui` was given a console command (`--help`, `--version`, `debug`, `service`,
    /// `mcp`, ...): it has no console to print to, so those run in `tessera`.
    pub const GUI_EXE_GUI_ONLY: Message = ids::ERROR_APP_GUI_EXE_GUI_ONLY;
    /// A command named an output the state does not know; the detail is its id.
    pub const COMMAND_UNKNOWN_OUTPUT: Message = ids::ERROR_APP_COMMAND_UNKNOWN_OUTPUT;
    /// A headless diagnostic run was asked for a mode that is not one.
    pub const NOT_DEBUG_MODE: Message = ids::ERROR_APP_NOT_DEBUG_MODE;
    /// Failures raised while managing the user service (systemd unit or LaunchAgent).
    pub const SERVICE_COMMAND_ERROR: Message = ids::ERROR_SERVICE_COMMAND;
    /// A service command exited with a failure code; the code is the detail.
    pub const SERVICE_EXIT_STATUS: Message = ids::ERROR_SERVICE_EXIT_STATUS;
    /// A service command ended without an exit code (killed by a signal).
    pub const SERVICE_TERMINATED: Message = ids::ERROR_SERVICE_TERMINATED;
    /// `systemctl --user is-enabled` answered a state Tessera does not know;
    /// the detail is that answer.
    pub const SERVICE_UNIT_STATUS: Message = ids::ERROR_SERVICE_UNIT_STATUS;
    /// A managed autostart entry has no usable `Exec=` line.
    pub const SERVICE_ENTRY_EXEC: Message = ids::ERROR_SERVICE_ENTRY_EXEC;
    /// `systemctl --user` did not answer within its bound and was killed.
    pub const SERVICE_TIMEOUT: Message = ids::ERROR_SERVICE_TIMEOUT;
    /// `tessera mcp`: `mcp-enabled` is off, so the bridge does not connect.
    pub const MCP_DISABLED: Message = ids::CLI_MCP_DISABLED;
    /// `tessera mcp`: nothing listens on the daemon's socket; the detail is its path.
    pub const MCP_DAEMON_NOT_RUNNING: Message = ids::CLI_MCP_DAEMON_NOT_RUNNING;
    /// `tessera mcp`: the daemon hung up without answering (connection cap
    /// reached, or this process was refused).
    pub const MCP_DAEMON_CLOSED: Message = ids::CLI_MCP_DAEMON_CLOSED;
    /// `tessera mcp`: the socket or its directory is not this user's, or the
    /// process behind it is not; nothing was relayed.
    pub const MCP_DAEMON_UNTRUSTED: Message = ids::CLI_MCP_DAEMON_UNTRUSTED;
    /// The MCP listener could not start; the detail is the cause.
    pub const MCP_LISTEN_FAILED: Message = ids::ERROR_MCP_LISTEN_FAILED;
    /// The MCP socket directory is open to other users, so the listener did
    /// not start; the detail is the cause.
    pub const MCP_SOCKET_UNSAFE: Message = ids::ERROR_MCP_SOCKET_UNSAFE;
    /// `--debug-info`: no configuration file.
    pub const DEBUG_CONFIG_MISSING: Message = ids::CLI_DEBUG_INFO_CONFIG_MISSING;
    /// `--debug-info`: the configuration loaded, with `$diagnostics`.
    pub const DEBUG_CONFIG_LOADED: Message = ids::CLI_DEBUG_INFO_CONFIG_LOADED;
    /// `--debug-info`: the configuration is unusable, with `$error`.
    pub const DEBUG_CONFIG_INVALID: Message = ids::CLI_DEBUG_INFO_CONFIG_INVALID;
    /// `--debug-info`: no UI provider can serve, with `$error`.
    pub const DEBUG_UI_NONE: Message = ids::CLI_DEBUG_INFO_UI_PROVIDER_NONE;
    /// Experimental backend notice: the `--debug-info` marker and the one-time log line.
    pub const BACKEND_EXPERIMENTAL: Message = ids::LOG_INFO_BACKEND_EXPERIMENTAL;
    /// `--debug-info`: the `$forced` UI override was not honoured.
    pub const DEBUG_UI_OVERRIDE_UNUSED: Message = ids::CLI_DEBUG_INFO_UI_OVERRIDE_UNUSED;
    /// `--debug-info`: the marker of the primary monitor.
    pub const DEBUG_MONITOR_PRIMARY: Message = ids::CLI_DEBUG_INFO_MONITOR_PRIMARY;
    /// `--debug-info`: the desktop count and current desktop index.
    pub const DEBUG_DESKTOPS: Message = ids::CLI_DEBUG_INFO_DESKTOPS;
    /// `--debug-info`: the system exposes no desktops (macOS has no public Spaces API).
    pub const DEBUG_DESKTOPS_UNAVAILABLE: Message = ids::CLI_DEBUG_INFO_DESKTOPS_UNAVAILABLE;
    /// `--debug-info`: no controls are hidden by capability facets.
    pub const DEBUG_HIDDEN_CONTROLS_NONE: Message = ids::CLI_DEBUG_INFO_HIDDEN_CONTROLS_NONE;
    /// `--debug-info`: an operation the adapter does not implement (the line names the op).
    pub const DEBUG_NOT_IMPLEMENTED: Message = ids::CLI_DEBUG_INFO_NOT_IMPLEMENTED;
    /// `--debug-info`: Stage Manager is on and may hide windows from the tiling.
    pub const DEBUG_STAGE_MANAGER: Message = ids::CLI_DEBUG_INFO_STAGE_MANAGER;
    /// The UI provider that draws this process (startup log).
    pub const UI_PROVIDER: Message = ids::CLI_DEBUG_INFO_UI_PROVIDER;
    /// The UI provider is not the first choice, and why (startup log).
    pub const UI_PROVIDER_FALLBACK: Message = ids::CLI_DEBUG_INFO_UI_PROVIDER_FALLBACK;
    /// Prefix of the single stderr line a fatal failure prints, with `$message`.
    pub const ERROR_PREFIX: Message = ids::CLI_ERROR_PREFIX;

    /// Probe refusal: the X11 display could not be opened.
    pub const UNAVAILABLE_X11_CONNECTION: Message = ids::ERROR_APP_UNAVAILABLE_X11_CONNECTION;
    /// Probe refusal: the X11 setup lists no screen.
    pub const UNAVAILABLE_X11_SCREEN: Message = ids::ERROR_APP_UNAVAILABLE_X11_SCREEN;
    /// Probe refusal: the EWMH atoms could not be read.
    pub const UNAVAILABLE_EWMH_ATOMS: Message = ids::ERROR_APP_UNAVAILABLE_EWMH_ATOMS;
    /// Probe refusal: no EWMH window manager is running.
    pub const UNAVAILABLE_WM_CHECK_ABSENT: Message = ids::ERROR_APP_UNAVAILABLE_WM_CHECK_ABSENT;
    /// Probe refusal: another window manager owns the session.
    pub const UNAVAILABLE_WRONG_WM: Message = ids::ERROR_APP_UNAVAILABLE_WRONG_WM;
    /// Probe refusal: the window manager name could not be read.
    pub const UNAVAILABLE_WM_QUERY_FAILED: Message = ids::ERROR_APP_UNAVAILABLE_WM_QUERY_FAILED;
    /// Probe refusal: the GNOME Shell integration extension is absent.
    pub const UNAVAILABLE_GNOME_EXTENSION: Message = ids::ERROR_APP_UNAVAILABLE_GNOME_EXTENSION;
    /// Probe refusal: the GNOME Shell extension reported an incompatible protocol version.
    pub const UNAVAILABLE_GNOME_EXTENSION_INCOMPATIBLE: Message = ids::ERROR_APP_UNAVAILABLE_GNOME_EXTENSION_INCOMPATIBLE;
    /// Probe refusal: the GNOME Shell extension is not proven genuine (peer or installed copy).
    pub const UNAVAILABLE_GNOME_EXTENSION_UNVERIFIED: Message = ids::ERROR_APP_UNAVAILABLE_GNOME_EXTENSION_UNVERIFIED;
    /// Probe refusal: the installed `extension.js` differs from the shipped copy.
    pub const GNOME_EXTENSION_DRIFTED: Message = ids::ERROR_APP_GNOME_EXTENSION_DRIFTED;
    /// Probe refusal: the installed `extension.js` is not found, so it cannot be compared.
    pub const GNOME_EXTENSION_MISSING: Message = ids::ERROR_APP_GNOME_EXTENSION_MISSING;
    /// Probe refusal: the installed `extension.js` cannot be read.
    pub const GNOME_EXTENSION_UNREADABLE: Message = ids::ERROR_APP_GNOME_EXTENSION_UNREADABLE;
    /// Probe refusal: the GNOME Shell extension refused this process (slot taken or foreign executable).
    pub const UNAVAILABLE_GNOME_EXTENSION_REFUSED_PEER: Message = ids::ERROR_APP_UNAVAILABLE_GNOME_EXTENSION_REFUSED_PEER;
    /// Probe refusal: the KWin integration script is absent.
    pub const UNAVAILABLE_KWIN_SCRIPT: Message = ids::ERROR_APP_UNAVAILABLE_KWIN_SCRIPT;
    /// Probe refusal: the KWin integration script reported an incompatible protocol or plugin id.
    pub const UNAVAILABLE_KWIN_SCRIPT_INCOMPATIBLE: Message = ids::ERROR_APP_UNAVAILABLE_KWIN_SCRIPT_INCOMPATIBLE;
    /// Probe refusal: a caller of the KWin script endpoint is not proven to be KWin.
    pub const UNAVAILABLE_KWIN_PEER_UNVERIFIED: Message = ids::ERROR_APP_UNAVAILABLE_KWIN_PEER_UNVERIFIED;
    /// Probe refusal: the session lacks an operation tiling needs.
    pub const UNAVAILABLE_MISSING_OPERATION: Message = ids::ERROR_APP_UNAVAILABLE_MISSING_OPERATION;
    /// Probe refusal: the inspection session could not be opened.
    pub const UNAVAILABLE_INSPECTION_FAILED: Message = ids::ERROR_APP_UNAVAILABLE_INSPECTION_FAILED;
    /// Probe refusal: the Win32 client could not start.
    pub const UNAVAILABLE_WIN32_CLIENT: Message = ids::ERROR_APP_UNAVAILABLE_WIN32_CLIENT;

    /// Degradation: physical outputs are available without logical monitor grouping.
    pub const DEGRADED_PHYSICAL_OUTPUTS: Message = ids::ERROR_APP_DEGRADED_PHYSICAL_OUTPUTS;
    /// Degradation: `xfconf-query` is absent, so occupied XFCE shortcuts cannot be listed.
    pub const DEGRADED_SHORTCUT_INVENTORY: Message = ids::ERROR_APP_DEGRADED_SHORTCUT_INVENTORY;
    /// Degradation: the macOS Accessibility permission was not granted.
    pub const DEGRADED_ACCESSIBILITY_PERMISSION: Message = ids::ERROR_APP_DEGRADED_ACCESSIBILITY_PERMISSION;
    /// Degradation: window drags are tracked by polling the pointer.
    pub const DEGRADED_DRAG_DROP_POLLED: Message = ids::ERROR_APP_DEGRADED_DRAG_DROP_POLLED;

    /// Degradation: the installed KWin script differs from the shipped one.
    pub const DEGRADED_KWIN_SCRIPT_DRIFTED: Message = ids::ERROR_APP_DEGRADED_KWIN_SCRIPT_DRIFTED;
    /// Degradation: the installed GNOME Shell extension differs from the shipped one.
    pub const DEGRADED_GNOME_EXTENSION_DRIFTED: Message =
        ids::ERROR_APP_DEGRADED_GNOME_EXTENSION_DRIFTED;

    /// Unsupported operation: the adapter does not implement it; `$operation`.
    pub const UNSUPPORTED_NOT_IMPLEMENTED: Message = ids::ERROR_APP_UNSUPPORTED_NOT_IMPLEMENTED;
    /// Unsupported operation: a read-only inspection session cannot snapshot.
    pub const UNSUPPORTED_INSPECTION_READ_ONLY: Message = ids::ERROR_APP_UNSUPPORTED_INSPECTION_READ_ONLY;
    /// Unsupported operation: no connected output has the id `$output`.
    pub const UNSUPPORTED_OUTPUT_NOT_CONNECTED: Message = ids::ERROR_APP_UNSUPPORTED_OUTPUT_NOT_CONNECTED;
    /// Unsupported operation: only reachable through undocumented COM interfaces.
    pub const UNSUPPORTED_UNDOCUMENTED_COM: Message = ids::ERROR_APP_UNSUPPORTED_UNDOCUMENTED_COM;
    /// Unsupported operation: it needs a permission the user has not granted.
    pub const UNSUPPORTED_PERMISSION_REQUIRED: Message = ids::ERROR_APP_UNSUPPORTED_PERMISSION_REQUIRED;
    /// Unsupported operation: the platform has no public window-maximize API.
    pub const UNSUPPORTED_NO_PUBLIC_MAXIMIZE_API: Message = ids::ERROR_APP_UNSUPPORTED_NO_PUBLIC_MAXIMIZE_API;
    /// Unsupported operation: the platform has no public workspace API.
    pub const UNSUPPORTED_NO_PUBLIC_WORKSPACE_API: Message = ids::ERROR_APP_UNSUPPORTED_NO_PUBLIC_WORKSPACE_API;
    /// Unsupported operation: `$attribute` is not settable on the window.
    pub const UNSUPPORTED_ATTRIBUTE_NOT_SETTABLE: Message = ids::ERROR_APP_UNSUPPORTED_ATTRIBUTE_NOT_SETTABLE;
    /// Unsupported operation: the window lacks `$attribute`.
    pub const UNSUPPORTED_ATTRIBUTE_UNSUPPORTED: Message = ids::ERROR_APP_UNSUPPORTED_ATTRIBUTE_UNSUPPORTED;
    /// Unsupported operation: the platform call `$call` answered unsupported (`$code`).
    pub const UNSUPPORTED_PLATFORM_CALL: Message = ids::ERROR_APP_UNSUPPORTED_PLATFORM_CALL;
    /// Unsupported operation: the mutation was not applied, for `$reason`.
    pub const UNSUPPORTED_NOT_APPLIED: Message = ids::ERROR_APP_UNSUPPORTED_NOT_APPLIED;
    /// A command waited out because the session resyncs: its effects were dropped.
    pub const EFFECTS_DROPPED_SESSION_RESYNC: Message = ids::LOG_WARNING_EFFECTS_DROPPED_SESSION_RESYNC;
    }
}

/// Catalog ids for the core failures `AppError::command` maps.
pub(super) const COMMAND_NO_WINDOW: Message = ids::ERROR_APP_COMMAND_NO_WINDOW;
pub(super) const COMMAND_NO_TILED_WINDOW: Message = ids::ERROR_APP_COMMAND_NO_TILED_WINDOW;
pub(super) const COMMAND_NO_OUTPUT: Message = ids::ERROR_APP_COMMAND_NO_OUTPUT;
pub(super) const COMMAND_UNSUPPORTED: Message = ids::ERROR_APP_COMMAND_UNSUPPORTED;
pub(super) const COMMAND_INVALID_VALUE: Message = ids::ERROR_APP_COMMAND_INVALID_VALUE;
pub(super) const COMMAND_GEOMETRY_REFUSED: Message = ids::ERROR_APP_COMMAND_GEOMETRY_REFUSED;
