// SPDX-License-Identifier: GPL-3.0-or-later
//! Cross-crate adapter for the Tessera controller.
//!
//! This is the module that connects the UI facade, configuration, the core
//! reducer, and the backend registry, so an interface change in a sibling crate
//! is reconciled here instead of across the composition root.
//!
//! The X11 protocol itself never appears here: geometry, focus, and workspace
//! work reach the window manager only through the backend traits.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendRegistry, BackendSession, GeometryStatus,
    ObservationFailure, ObservationStage, OpFailure, OutputId as BackendOutputId,
};
use tessera_config::{AppConfig, ConfigDiagnostic, ConfigOverrides};
use tessera_core::WorkspaceId as BackendWorkspaceId;
use tessera_core::commands::{MAX_MAIN_RATIO, MIN_MAIN_RATIO};
use tessera_core::conciliation::{
    Correction, Order, Reconciliation, SettleOutcome, SettleStatus, StateOrder,
};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::observed::Window;
use tessera_core::rules::should_float_with_title_and_size;
use tessera_core::{
    ArrangementMode, Command, CoreError, Effect, OutputId, Session, TilingScope,
    WorkspaceId as CoreWorkspaceId,
};
use tessera_i18n::Localizer;
use tessera_settings::{FloatingBundle, NotificationStyle};
use tessera_ui::{
    ApplicationHandle, ArrangementChoice, ChangeFailure, Hud, HudMessage, Margins, Notifier,
    PreferencesChange, PreferencesModel, RuleFields, ScopeChoice, SessionChange, SessionChanges,
    UiSelection, parse_rule_list,
};

pub(crate) use tessera_ui::PREFERENCES_ACTION;
use tessera_ui::hud::HudNotice;
use tessera_ui::tray::{TrayAction, TrayMenuModel};

use std::time::{Duration, Instant};

use crate::ActiveCustomLayout;
use crate::platform::SignalSource;
use crate::runtime::daemon::DaemonNotifier;
use crate::runtime::poller;
use crate::{AppError, message_ids};
use tessera_core::actions::CUSTOM_LAYOUT_ACTION_PREFIX;
use tessera_core::geometry::translate_frame;

/// A request from the session to the process around it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum ProcessRequest {
    /// Set by `Effect::Relaunch`; honoured by [`run_mode`] once the loop has quit.
    Relaunch,
    ShowShortcuts,
    /// Set by the About page's "Quit Tessera"; honoured by the poll loop like the tray's Quit.
    Quit,
    /// Set by the agents page's undo button; the poll loop restores the last arrangement.
    UndoAgentAction,
    /// Set by a reload; the poll loop puts the language of the configuration in force, outside
    /// the borrow of the session, because the language listeners read it.
    FollowLanguage,
    /// Set by the MCP switch turned on after a start that failed; the listener tries again.
    RetryMcp,
}

/// The MCP side of the session the preferences show.
#[derive(Default)]
struct McpFacts {
    /// What the MCP listener was last observed to do.
    listener: tessera_ui::preferences::McpListenerState,
    /// Why the listener failed to start, worded; `None` unless it failed.
    failure: Option<String>,
    /// Revision observed by providers that poll listener state.
    revision: u64,
    activity: tessera_core::mcp::activity::AgentActivity,
    undo: tessera_core::mcp::activity::AgentUndo,
}

/// The session's values an open preferences window shows.
struct PreferencesSeen {
    last_write_failure: Option<String>,
    welcome: Option<tessera_ui::preferences::Welcome>,
    reached: bool,
    waiting: bool,
    workspace: CoreWorkspaceId,
    policy: Arc<tessera_core::Policy>,
    layouts: BTreeMap<tessera_core::model::LayoutAddress, tessera_core::model::SlotLayout>,
    profile_covers: BTreeMap<OutputId, tessera_core::model::SlotLayout>,
    config: AppConfig,
}

/// The computer outside the windows: the start-at-login state it verified, and what acts on it.
struct Host {
    autostart: tessera_ui::autostart::AutostartState,
    services: HostServices,
}

/// The controller session: configuration, core state, backend and UI bindings, owned by the main loop.
pub struct App {
    /// The finished startup language, kept with the session so UI helpers and
    /// diagnostics agree.
    ///
    /// `apply_configured_language` pins the session localizer and `tessera-ui`'s
    /// own localizer to the same answer (`TESSERA_LANG`, the `language`
    /// preference, then the POSIX variables), so the preferences window and the HUD
    /// speak what the controller speaks.
    localizer: Localizer,
    /// The configuration file and the configuration in effect.
    store: ConfigStore,
    attempted_effects: std::cell::Cell<u64>,
    state: Session,
    effects: Vec<Effect>,
    /// Pending retiles and the windows handled in this drain.
    overflow: OverflowDrain,
    feedback: Vec<HudNotice>,
    problems: problem_notices::ProblemNotices,
    /// The session's time source: the conciliator's deadlines and the
    /// scheduled workspace return read it.
    clock: Box<dyn Clock>,
    /// The frame plan, the observation and the conciliator they feed.
    frames: FrameConciliation,
    recovery: recovery::Recovery,
    monitors: monitor_return::MonitorReturn,
    /// The backend was re-opened, or the session stopped, and the loop has not yet asked for
    /// the readiness descriptor that is valid now ([`App::take_backend_reopened`]).
    backend_reopened: bool,
    /// Observation failures, per-workspace layout warnings and workspace assignment warnings.
    diagnostics: Diagnostics,
    observed_once: bool,
    /// The saved workspace layouts wait for a workspace count: the start read none (a
    /// compositor script that connects after the daemon).
    workspace_layouts_unseeded: bool,
    output_layouts_unseeded: bool,
    /// A Space switch the backend reported as a change of its one workspace (macOS): its
    /// layout announcement waits for the inventory read after it, which says whether the
    /// focused window went fullscreen.
    space_change_announcement_owed: bool,
    /// Translates backend snapshots and invalidations into core `ObservedChange`s.
    translator: observe::ObservationTranslator,
    /// What changed in the session since an open preferences window last asked; `tessera-ui`
    /// decides what the window does about it.
    preferences_changes: SessionChanges,
    /// The values the preferences show, as of the last call that took the changes.
    preferences_seen: Option<PreferencesSeen>,
    /// Kept alive for the whole run: dropping the session closes the window
    /// manager connection and the controller stops observing windows.
    backend: BackendSession,
    /// The window manager the backend named when it opened, for the About pane: it changes
    /// only when the backend is (re)opened, and the macOS `environment` enumerates every window.
    window_manager: String,
    shortcuts: ShortcutState,
    /// The registry the backend came from, so a permission change can re-open it.
    backends: BackendRegistry,
    /// The custom layouts and their evaluations.
    layouts: Box<dyn crate::CustomLayoutPort>,
    /// The scripts of the last discovery and whether each one works, `None` until the engine
    /// answers: a page snapshot reads no file and runs no script.
    discovered_layouts: Vec<(String, Option<Result<(), custom_layouts::ScriptFailure>>)>,
    /// The outputs whose latest custom-layout evaluation failed, with its report.
    failed_layouts: BTreeMap<OutputId, String>,
    script_readmissions: BTreeMap<OutputId, custom_layouts::ScriptReadmission>,
    script_exchange: Option<custom_trials::ScriptExchange>,
    swap_search: Option<crate::swap_search::SwapSearch>,
    swap_search_generation: u64,
    swap_search_outcome: Option<crate::swap_search::SwapSearchOutcome>,
    swap_acceptance: Option<swap_acceptance::Pending>,
    swap_confirmation: Option<swap_acceptance::Confirmation>,
    swap_undo: Option<swap_acceptance::Undo>,
    pending_overflow_moves: std::collections::VecDeque<overflow::PendingOverflowMove>,
    /// What the session asked of the process; the poll loop honours each.
    process_requests: BTreeSet<ProcessRequest>,
    /// What the platform last verified about start-at-login, kept so the poll does
    /// not call systemctl again; `Unavailable` when it could not be read.
    host: Host,
    first_question: bool,
    login_pending: bool,
    welcome_requested: bool,
    revisiting: bool,
    welcome_visible: bool,
    welcome_login: bool,
    welcome_failures: Vec<String>,
    /// The last tray registration result, independent of the icon visibility preference.
    tray_availability: tessera_ui::tray::TrayAvailability,
    /// The workspace the user is scheduled to be brought back to, when a throw
    /// asked for it.
    ///
    /// The core states the delay; the session owns the clock.
    pending_workspace_return: Option<tessera_core::workspace::PendingReturn>,
    /// Where the pick by click of the rule editors stands.
    pick: PickState,
    /// The `window-decorations` policy and what it knows of each window.
    decorations: decorations::DecorationPolicy,
    /// The UI the controller runs on.
    ui: UiBinding,
    /// The platform the session runs on.
    platform: Option<tessera_ui::Platform>,
    /// The MCP side of the session the preferences show.
    mcp: McpFacts,
    /// The access the licence port resolved; only that port reads it.
    access: crate::extensions::LicenseState,
    /// What the extensions of this build add to the core.
    extensions: crate::Extensions,
    /// The window whose pointer resize last ran into a size limit, and when the
    /// drag last reported: events within one second of each other are one gesture.
    resize_notice: Option<(WindowId, std::time::Instant)>,
    /// The same for the last drag no layout value could keep, which the log reports.
    resize_loss: Option<(WindowId, std::time::Instant)>,
    /// A drop held back while the system's own drag tiling places the window.
    drop_hold: tessera_backend::events::drop_hold::DropHold,
    /// The window the pointer drags and its place when the drag began.
    drag_origin: Option<tessera_core::model::DragOrigin>,
    /// Saved arrangement profiles keyed by connected monitor topology.
    topology_profiles: tessera_core::model::TopologyProfileStore,
    /// Most recently observed connected monitor topology key.
    current_topology_key: Option<tessera_core::model::TopologyKey>,
    updates: new_version::Check,
    /// Folder sync: export, poll, merge and conflict records.
    sync: sync::SyncFollower,
    /// The layout offered for each output and what keeps new offers away.
    layout_suggestions: layout_suggestions::LayoutSuggestions,
    /// What the parts outside the session were last given ([`apply_live_settings`]).
    live_settings: live_settings::LiveSettings,
    /// The context-profile follower of this build.
    profiles: Box<dyn crate::ContextProfilePort>,
    /// The window session restore in progress and the report of the last one.
    window_sessions: window_sessions::WindowSessions,
}

impl App {
    /// What the extensions of this build add to the core.
    pub(crate) fn extensions(&self) -> &crate::Extensions {
        &self.extensions
    }

    /// Records the UI provider, toolkit, integration and session environment
    /// the controller started with.
    pub fn bind_ui(&mut self, ui: UiBinding) {
        self.ui = ui;
    }

    /// Records what the MCP listener was observed to do (the tick follows it) and, for a start
    /// that failed, why. An open preferences window reads a new observation.
    pub fn set_mcp_listener(
        &mut self,
        state: tessera_ui::preferences::McpListenerState,
        failure: Option<String>,
    ) {
        if self.mcp.listener != state || self.mcp.failure != failure {
            self.mcp.listener = state;
            self.mcp.failure = failure;
            self.record_preferences_change(SessionChange::Values);
        }
    }

    pub fn set_agent_activity(
        &mut self,
        activity: tessera_core::mcp::activity::AgentActivity,
    ) -> bool {
        // Connected peers have no visible timestamp. Publish their last request on departure.
        let prior = &self.mcp.activity;
        if prior.joins == activity.joins
            && prior.latest == activity.latest
            && prior.actions == activity.actions
            && prior.agents.len() == activity.agents.len()
            && prior
                .agents
                .iter()
                .zip(&activity.agents)
                .all(|(a, b)| a == b || (a.connected && b.connected && a.name == b.name))
        {
            return false;
        }
        self.mcp.revision = self.mcp.revision.wrapping_add(1);
        self.mcp.activity = activity;
        self.record_preferences_change(SessionChange::Values);
        true
    }
    pub(crate) fn set_agent_undo(&mut self, undo: tessera_core::mcp::activity::AgentUndo) {
        if self.mcp.undo == undo {
            return;
        }
        self.mcp.undo = undo;
        self.mcp.revision = self.mcp.revision.wrapping_add(1);
        self.record_preferences_change(SessionChange::Values);
    }

    /// The drawn values every surface of this process is built with: the one place the
    /// composition root sets them, handed to the HUD, the preferences model, the
    /// tray and the notifier. They are the block of the design the UI was bound with.
    pub(crate) fn drawn(&self) -> tessera_ui::toolkit::drawn::DrawnValues {
        tessera_ui::toolkit::drawn::DrawnValues::for_design(self.ui.design)
    }
}

/// What the controller knows about the UI it runs on; the preferences window
/// and the About pane state it. A session built for a test names its design
/// through [`UiBinding::new`], so it never reads the process.
pub struct UiBinding {
    /// The UI provider this session runs on, as `run_mode` selected it.
    pub choice: Option<tessera_ui::UiChoice>,
    /// The system design the provider draws in on this platform.
    pub design: tessera_ui::Design,
    /// What the selected provider names as its toolkit and version (`GTK 4.24.1`);
    /// `None` when it names none.
    pub toolkit: Option<String>,
    /// The opt-in integration the Diagnostics page can install and remove; `None` where the
    /// platform has none.
    pub integration: Option<std::sync::Arc<dyn tessera_ui::IntegrationProvider>>,
    /// The session facts (desktop, session type) the controller started in;
    /// the About pane states them.
    pub environment: crate::platform::SessionEnvironment,
    /// The session the running OS names for itself when the XDG facts name none (Windows
    /// 10/11); read once by the composition root, `Unreported` until then.
    pub native_session: tessera_ui::preferences::SessionKind,
    /// The macOS Settings pane that holds the window-control grant, read once with the
    /// session; `Accessibility` off macOS.
    pub permission_pane: tessera_ui::preferences::pages::permission::PermissionPane,
}

impl UiBinding {
    /// A binding in `design` that names no provider, toolkit or integration.
    pub fn new(design: tessera_ui::Design) -> Self {
        Self {
            choice: None,
            design,
            toolkit: None,
            integration: None,
            environment: crate::platform::SessionEnvironment::default(),
            native_session: tessera_ui::preferences::SessionKind::default(),
            permission_pane: tessera_ui::preferences::pages::permission::PermissionPane::default(),
        }
    }
}

/// The global shortcut registration of a session.
#[derive(Default)]
struct ShortcutState {
    panel_waker: Option<crate::platform::LoopWaker>,
    returning_focus: Option<(WindowId, Instant)>,
    pending: bool,
    notice_decided: bool,
    /// Accepted registrations can still hold grabs after a failed replacement.
    release_due: bool,
    /// Last collision report for Preferences, absent on failure or before registration.
    registration: Option<Vec<tessera_backend::BindingCollision>>,
    /// Set when the controller started (it asked for the global shortcuts) and
    /// cleared when it shuts down: a backend re-opened in between starts
    /// without grabs, so the shortcuts are registered on it again. A
    /// preferences-only session never sets it and never grabs a key.
    wanted: bool,
    /// The window manager integration went away (its script reloaded or went silent) and took
    /// its grabs with it: the next validated snapshot registers the shortcuts again.
    disconnected: bool,
    /// Shown the "needs Accessibility" notice for the current denied grant:
    /// the first shortcut press that finds the grant withheld says why, the
    /// rest say nothing. A grant ends the condition and arms it again.
    accessibility_notice_shown: bool,
}

/// The time source of a session: the backend's injected clock. Production reads
/// [`SystemClock`]; a test hands the session a clock it moves by hand, so a
/// deadline is reached without sleeping.
pub use tessera_backend::operation::{Clock, SystemClock};

/// Compile-time guard: the session's clock must stay `Send + Sync`.
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync + ?Sized>() {}
    assert_send_sync::<dyn Clock>();
};

enum EffectFailure {
    Transient(AppError),
    Fatal(AppError),
}

impl From<AppError> for EffectFailure {
    fn from(error: AppError) -> Self {
        Self::Fatal(error)
    }
}

impl EffectFailure {
    /// The fatal failure; a transient one (a window that vanished) is logged
    /// at debug level as `what` and dropped.
    fn fatal(self, what: &str) -> Option<AppError> {
        match self {
            Self::Transient(error) => {
                tracing::debug!(%error, "{what}");
                None
            }
            Self::Fatal(error) => Some(error),
        }
    }

    fn into_app_error(self) -> AppError {
        match self {
            Self::Transient(error) | Self::Fatal(error) => error,
        }
    }
}

/// A failed effect: the backend classifies it ([`OpFailure`]); the one id
/// table ([`AppError::backend_operation`]) maps it either way.
fn effect_backend_error(error: BackendError) -> EffectFailure {
    match OpFailure::from(error) {
        OpFailure::Transient(error) => {
            EffectFailure::Transient(AppError::backend_operation(&error))
        }
        OpFailure::Fatal(error) => EffectFailure::Fatal(AppError::backend_operation(&error)),
    }
}

/// A workspace setting the session could not apply, listed in the Debug tab.
///
/// A closed set the Debug tab maps to catalog ids with an exhaustive `match`.
///
/// Stays here, not in core: it is the app's Debug-tab view of `Diagnostics`, built from
/// session state (`WindowId`, desktop workspace count) that core does not own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WorkspaceWarning {
    /// A saved per-workspace layout names an index the desktop does not have.
    LayoutIndexOutOfRange {
        index: u32,
    },
    /// An assignment rule sends a new window to an index the desktop does not
    /// have.
    AssignmentOutOfRange {
        window: WindowId,
        index: u32,
    },
    /// An assignment rule sends a new window to a workspace, and its monitor
    /// shows the same windows on every one.
    AssignmentWithoutWorkspaces {
        window: WindowId,
    },
    AssignmentCapability {
        window: WindowId,
        operation: BackendOperation,
    },
    AssignmentAmbiguousMonitor {
        window: WindowId,
    },
}

/// A change worth announcing in the heads-up display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Announcement {
    /// The selected layout changed.
    Layout(LayoutId),
    /// The tiling scope changed; `None` means every output.
    Scope(Option<String>),
    /// The arrangement mode changed.
    Arrangement(ArrangementChoice),
    /// The reader asked for a test notice from the preferences window.
    TestNotice,
}

mod config_apply;
pub use config_apply::ProjectionCause;

mod config_store;
use config_store::ConfigStore;

pub(crate) struct StartupConfig {
    store: ConfigStore,
    diagnostics: Vec<ConfigDiagnostic>,
}

impl StartupConfig {
    pub(crate) fn load(path: PathBuf, overrides: &ConfigOverrides) -> Result<Self, AppError> {
        let (store, diagnostics) = ConfigStore::load(path, overrides)?;
        Ok(Self { store, diagnostics })
    }

    pub(crate) fn config(&self) -> &AppConfig {
        &self.store.config
    }

    fn into_parts(self) -> (ConfigStore, Vec<ConfigDiagnostic>) {
        (self.store, self.diagnostics)
    }
}

mod custom_layouts;
mod custom_trials;
mod swap_acceptance;
pub(crate) use custom_trials::{ControlSwapResult, is_swap};

mod decorations;

mod diagnostics;
use diagnostics::Diagnostics;

pub mod operation_trace;

mod effects;

mod frame_conciliation;
use frame_conciliation::FrameConciliation;

mod events;

mod input;
pub use input::{Handled, Input, Reply};

mod language;
pub(crate) use language::follow_configured_language;
pub use language::{
    apply_configured_language, apply_language, apply_language_switch, configured_hud_timeout,
    relocalize_tray,
};

mod layout_arrangement;
mod layout_memory;
mod layout_splits;
mod layout_workspaces;

mod layout_suggestions;

mod new_version;
pub use new_version::ReleaseReader;
mod session_component;

mod stacking;
pub use stacking::SessionStacking;

mod lifecycle;
mod monitor_names;
mod monitor_return;
mod recovery;
pub use lifecycle::{AutostartSource, HostServices, OperationTraceSpec, StartupEnv};

mod license;

mod live_settings;
pub(crate) use live_settings::apply_live_settings;

mod observe;

mod overflow;
// The facts and operations the session lends the contributed pages.
mod pages;

mod pick;
pub use pick::{PickState, click_picker};

use tessera_core::overflow::OverflowDrain;

mod placement;
pub use placement::open_windows::open_windows_model;

mod preferences;
use preferences::apply_change;

pub(crate) use preferences::model::unavailable_controls;
pub use preferences::model::{
    observation_stage_message_id, observation_stage_message_id_in, preferences_model,
    shortcut_collision_holder, shortcut_collision_text,
};

mod profiles;

mod panel;
mod shortcuts;
use shortcuts::{
    apply_command_shortcut_change, apply_modifier_group_change, apply_shortcut_change,
};

mod tray;
pub use tray::{tray_model, tray_tree};

mod startup;
mod sync;
pub(crate) use startup::run_mode_with_config;
#[cfg(test)]
pub(crate) use startup::terminal_backend_result;
pub use startup::{
    REOPEN_BACKEND_ACTION, claim_application, configure_preferences, install_reopen_action,
    preferences_on_change, reload_configuration, run_mode,
};
pub use sync::SyncError;

mod problem_notices;
mod wakeup;

mod session_keys;
mod window_sessions;

mod workspace;
use workspace::assignments::AssignmentBatch;

#[cfg(test)]
pub(crate) mod session_helpers {
    use super::*;
    pub(crate) use tessera_app_test_support::{
        ISOLATED_FACTORY, IsolatedFactory, KWIN_WAYLAND_SLUG, MACOS_LIKE_FACTORY, MACOS_SLUG,
        NO_WINDOW_MOVE_FACTORY, NO_WORKSPACE_MOVE_FACTORY, NamedFactory, RecordingAdapter, Script,
        XFWM4_SLUG, settle_tracing,
    };

    pub(super) fn scripted_session(
        path: PathBuf,
        factory: &'static dyn tessera_backend::BackendFactory,
    ) -> App {
        let registry = BackendRegistry::new().register(factory);
        App::load_with_registry(path, "en", &registry)
            .expect("scripted fake backend session")
            .0
    }

    pub(super) fn isolated_session(path: PathBuf) -> App {
        scripted_session(path, &ISOLATED_FACTORY)
    }

    pub(crate) fn session_with_config(extra_yaml: &str) -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, format!("layouts:\n  - tall\n{extra_yaml}")).unwrap();
        (dir, isolated_session(path))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn mcp_activity_only_changes_once() {
        let (_dir, mut app) = super::session_helpers::session_with_config("");
        let mut view = tessera_core::mcp::activity::AgentActivity::default();
        assert!(!app.set_agent_activity(view.clone()));
        view.joins = 1;
        assert!(app.set_agent_activity(view.clone()));
        assert!(!app.set_agent_activity(view.clone()));
        view.agents.push(tessera_core::mcp::activity::Agent {
            name: "A".into(),
            connected: true,
            seen: std::time::Instant::now(),
        });
        assert!(app.set_agent_activity(view.clone()));
        view.agents[0].seen += std::time::Duration::from_secs(1);
        assert!(!app.set_agent_activity(view.clone()));
        view.agents[0].connected = false;
        assert!(app.set_agent_activity(view));
        let revision = app.mcp.revision;
        app.set_agent_undo(app.mcp.undo);
        assert_eq!(app.mcp.revision, revision);
    }

    use super::*;

    #[test]
    fn a_vanished_window_is_dropped_and_any_other_failure_surfaces_with_the_table_id() {
        let gone = effect_backend_error(BackendError::WindowGone {
            window: WindowId::new(3),
        });
        assert!(matches!(gone, EffectFailure::Transient(_)));
        assert!(gone.fatal("window gone").is_none());

        let denied = effect_backend_error(BackendError::PermissionRequired {
            operation: tessera_backend::BackendOperation::WindowMove,
        });
        assert!(matches!(denied, EffectFailure::Fatal(_)));
        let surfaced = denied.fatal("permission").expect("fatal surfaces");
        assert_eq!(
            surfaced.message_id(),
            message_ids::OPERATION_PERMISSION_REQUIRED
        );
    }
}
