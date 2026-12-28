// SPDX-License-Identifier: GPL-3.0-or-later
//! App lifecycle: loading the configuration, applying commands, and
//! persisting what the user changed.
//!
//! These are the entry points the rest of the composition root calls: the
//! session is created here, commands are applied and executed here, and the
//! configuration is written back from here. The modules beside this one own
//! the details of a single area (effects, events, preferences, layouts); this
//! one owns the order in which those pieces are driven.

use super::config_apply::{apply_config, initial_layout, settings_policy};
use super::*;
use crate::runtime::hud_controller::{report, report_diagnostic, report_shortcut_collisions};
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_core::LayoutMemory;
use tessera_ui::autostart::{
    AutostartError, AutostartProvider, AutostartState, UnsupportedAutostartProvider,
};

const LOG_OPERATION_TRACE_START_FAILED: &str = "log-warning-operation-trace-start-failed";
pub(super) const LOG_BACKEND_REOPEN_FAILED: &str = "log-warning-events-backend-reopen-failed";
pub(super) const LOG_BACKEND_EXPERIMENTAL: tessera_i18n::Message =
    crate::message_ids::BACKEND_EXPERIMENTAL;

/// Builds the start-at-login provider of a session; its errors speak the given locale.
pub type AutostartSource =
    std::rc::Rc<dyn Fn(&'static str) -> Result<Box<dyn AutostartProvider>, AppError>>;

/// What a session can do to the computer outside its windows.
pub struct HostServices {
    /// What changes start at login.
    pub autostart: AutostartSource,
    /// Opens a folder in the file manager.
    pub opener: std::rc::Rc<dyn tessera_ui::Opener>,
    /// Shows the notification settings of the system.
    pub open_notification_settings: fn() -> Result<(), tessera_ui::NotificationError>,
}

impl HostServices {
    /// Refuses every request, so the session leaves the computer as it is.
    pub fn unsupported() -> Self {
        Self {
            autostart: std::rc::Rc::new(|_| {
                Ok(Box::new(UnsupportedAutostartProvider::new(
                    std::env::consts::OS,
                )))
            }),
            opener: std::rc::Rc::new(tessera_ui::UnsupportedOpener),
            open_notification_settings: || Err(tessera_ui::NotificationError::UnsupportedPlatform),
        }
    }
}

/// Host facts a session starts with, read once by the composition root
/// (`startup.rs::load_session`) so the loaders never reach the platform or
/// the process environment.
///
/// Pattern: none; a plain value.
pub struct StartupEnv {
    pub releases: Option<super::ReleaseReader>,
    pub update_state: Option<PathBuf>,
    /// Where the settings that were not used are remembered; `None` remembers them in the session.
    pub told_settings: Option<PathBuf>,
    pub first_question: bool,
    /// The login autostart state; `Unavailable` when the platform cannot say.
    pub autostart: AutostartState,
    /// What the session can do to the computer.
    pub host: HostServices,
    /// The operation trace the harness asked for, if any.
    pub operation_trace: Option<OperationTraceSpec>,
    /// The UI, toolkit, integration and environment the controller runs on.
    pub ui: UiBinding,
    /// The platform the session runs on; `None` when no provider is written for it.
    pub platform: Option<tessera_ui::Platform>,
    /// The folder-sync state directory; `None` keeps sync off, as a headless
    /// test needs.
    pub sync_state: Option<PathBuf>,
    /// Where window sessions are saved; `None` when the platform has no such folder.
    pub sessions_dir: Option<PathBuf>,
    /// Private crash recovery file, absent in hermetic sessions.
    pub monitor_arrangements: Option<PathBuf>,
    pub first_frames: Option<PathBuf>,
    /// What a restore launches missing applications with.
    pub launcher: std::rc::Rc<dyn tessera_core::saved_session::Launcher>,
    /// What the extensions of this build add to the core.
    pub extensions: crate::Extensions,
}

impl StartupEnv {
    /// No autostart entry, no trace, no licence port, no sessions folder and no launcher: what a
    /// headless test starts with.
    pub fn hermetic() -> Self {
        Self {
            first_question: false,
            autostart: AutostartState::Disabled,
            host: HostServices::unsupported(),
            operation_trace: None,
            ui: UiBinding::new(tessera_ui::Design::Gnome),
            platform: tessera_ui::Platform::from_os(std::env::consts::OS),
            releases: None,
            update_state: None,
            told_settings: None,
            sync_state: None,
            first_frames: None,
            monitor_arrangements: None,
            sessions_dir: None,
            launcher: std::rc::Rc::new(tessera_core::saved_session::UnsupportedLauncher),
            extensions: crate::Extensions::none(),
        }
    }
}

/// Where and under which name the operation trace is written.
#[derive(Clone, Debug)]
pub struct OperationTraceSpec {
    pub dir: PathBuf,
    pub name: String,
}

enum StartupConfigSource<'a> {
    Path {
        path: PathBuf,
        overrides: &'a ConfigOverrides,
    },
    Preloaded(Box<super::StartupConfig>),
}

impl App {
    /// Loads the configuration (defaults when the file is missing) and selects
    /// the backend session.
    ///
    /// Returns the informational and warning diagnostics the caller must render;
    /// a missing file is never an error.
    pub fn load(
        config_path: PathBuf,
        locale: &str,
        overrides: &ConfigOverrides,
        env: StartupEnv,
    ) -> Result<(Self, Vec<ConfigDiagnostic>), AppError> {
        // The platform seam picks the backend registry from the session;
        // selection opens one session and no protocol detail crosses it.
        let trace = env.operation_trace.clone();
        let (mut session, diagnostics) = Self::load_with_overrides(
            config_path,
            locale,
            overrides,
            &crate::platform::backend_registry()?,
            env,
        )?;
        session.start_operation_trace(trace);
        Ok((session, diagnostics))
    }

    /// Writes the operation trace when the harness requested one.
    fn start_operation_trace(&mut self, spec: Option<OperationTraceSpec>) {
        let Some(spec) = spec else { return };
        if let Err(error) =
            self.enable_operation_trace(&spec.dir, &spec.name, self.backend.driver().trace_clock())
        {
            tracing::warn!(%error, "{}", self.localizer.text(LOG_OPERATION_TRACE_START_FAILED));
        }
    }

    pub(super) fn load_from_startup_config(
        startup: super::StartupConfig,
        locale: &str,
        registry: &BackendRegistry,
        env: StartupEnv,
    ) -> Result<(Self, Vec<ConfigDiagnostic>), AppError> {
        let trace = env.operation_trace.clone();
        let (mut session, diagnostics) = Self::load_with_overrides_and_clock(
            StartupConfigSource::Preloaded(Box::new(startup)),
            locale,
            registry,
            Box::new(SystemClock),
            env,
        )?;
        session.start_operation_trace(trace);
        Ok((session, diagnostics))
    }

    /// Like [`App::load`], with an explicit backend registry and
    /// the command-line overrides.
    ///
    /// Startup and reload read the file through the same resolver,
    /// `ConfigStore::load`, so both see the same file. The overrides stay
    /// out of the file view: `save` writes what the file holds, and
    /// `reload_config` applies them again.
    fn load_with_overrides(
        config_path: PathBuf,
        locale: &str,
        overrides: &ConfigOverrides,
        registry: &BackendRegistry,
        env: StartupEnv,
    ) -> Result<(Self, Vec<ConfigDiagnostic>), AppError> {
        Self::load_with_overrides_and_clock(
            StartupConfigSource::Path {
                path: config_path,
                overrides,
            },
            locale,
            registry,
            Box::new(SystemClock),
            env,
        )
    }

    fn load_with_overrides_and_clock(
        source: StartupConfigSource<'_>,
        locale: &str,
        registry: &BackendRegistry,
        clock: Box<dyn Clock>,
        env: StartupEnv,
    ) -> Result<(Self, Vec<ConfigDiagnostic>), AppError> {
        let (store, mut diagnostics) = match source {
            StartupConfigSource::Preloaded(startup) => startup.into_parts(),
            StartupConfigSource::Path { path, overrides } => ConfigStore::load(path, overrides)?,
        };
        // A provider may open below the tiling minimum: selection
        // then degrades to diagnostic mode instead of failing, and tiling stays
        // off. The operations it lacks are reported by the Debug tab.
        let backend = Self::select_backend(registry, &Localizer::with_locale(locale))?;
        if backend.support_tier().is_experimental() {
            tracing::info!(
                "{}",
                Localizer::with_locale(locale).text(LOG_BACKEND_EXPERIMENTAL)
            );
        }

        let mut session = Self {
            updates: super::new_version::Check::new(env.platform, env.releases, env.update_state),
            localizer: Localizer::with_locale(locale),
            live_settings: super::live_settings::LiveSettings::of(&store.config),
            store,
            attempted_effects: std::cell::Cell::new(0),
            state: Session::default(),
            effects: Vec::new(),
            feedback: Vec::new(),
            problems: super::problem_notices::ProblemNotices::load(env.told_settings),
            clock,
            frames: FrameConciliation::default(),
            recovery: recovery::Recovery::load(env.first_frames),
            monitors: monitor_return::MonitorReturn::load(env.monitor_arrangements),
            backend_reopened: false,
            overflow: OverflowDrain::default(),
            diagnostics: Diagnostics::default(),
            observed_once: false,
            workspace_layouts_unseeded: false,
            output_layouts_unseeded: false,
            space_change_announcement_owed: false,
            translator: observe::ObservationTranslator::default(),
            preferences_changes: SessionChanges::default(),
            preferences_seen: None,
            window_manager: Self::window_manager_name(&backend),
            backend,
            backends: registry.clone(),
            layouts: env.extensions.custom_layouts(),
            discovered_layouts: Vec::new(),
            failed_layouts: BTreeMap::new(),
            script_readmissions: BTreeMap::new(),
            script_exchange: None,
            swap_search: None,
            swap_search_generation: 0,
            swap_search_outcome: None,
            swap_acceptance: None,
            swap_confirmation: None,
            swap_undo: None,
            pending_overflow_moves: Default::default(),
            process_requests: BTreeSet::new(),
            first_question: env.first_question,
            welcome_login: true,
            welcome_failures: Vec::new(),
            login_pending: false,
            welcome_requested: false,
            revisiting: false,
            welcome_visible: false,
            host: {
                let state = env.autostart;
                if let AutostartState::Unavailable { reason } = &state {
                    let text = Localizer::with_locale(locale)
                        .text(crate::message_ids::AUTOSTART_STATE_UNREADABLE);
                    tracing::warn!(error = %reason, "{text}");
                }
                Host {
                    autostart: state,
                    services: env.host,
                }
            },
            tray_availability: Default::default(),
            pending_workspace_return: None,
            pick: PickState::Idle,
            decorations: Default::default(),
            ui: env.ui,
            platform: env.platform,
            mcp: Default::default(),
            access: env.extensions.license().access(env.platform)?,
            extensions: env.extensions,
            shortcuts: ShortcutState::default(),
            drop_hold: Default::default(),
            drag_origin: None,
            resize_notice: None,
            resize_loss: None,
            topology_profiles: Default::default(),
            current_topology_key: None,
            sync: Default::default(),
            layout_suggestions: Default::default(),
            profiles: Box::new(crate::NoContextProfiles),
            window_sessions: super::window_sessions::WindowSessions::new(
                env.sessions_dir,
                env.launcher,
            ),
        };
        session.load_initial_values();
        session.project_custom_layout_access();
        session.open_sync(env.sync_state);
        session.extensions.license().plan();
        diagnostics.extend(session.warn_unsupported_selectors());

        session.project(ProjectionCause::Start)?;
        session.compare_preferences_values();
        Ok((session, diagnostics))
    }

    /// Reports each configured rule selector the active backend never fills,
    /// once: such a rule loads fine but can never match.
    fn warn_unsupported_selectors(&mut self) -> Vec<ConfigDiagnostic> {
        let entries = self.store.config.window_rule_groups();
        self.diagnostics.warn_unsupported_selectors(
            &entries,
            self.backend.id(),
            self.backend.primary_identity_field(),
        )
    }
}

impl App {
    /// [`App::load_with_registry`] with an explicit clock and startup
    /// environment, so a test chooses the autostart state the session starts with.
    pub fn load_with_registry_and_env(
        config_path: PathBuf,
        locale: &str,
        registry: &BackendRegistry,
        clock: Box<dyn Clock>,
        env: StartupEnv,
    ) -> Result<(Self, Vec<ConfigDiagnostic>), AppError> {
        Self::load_with_overrides_and_clock(
            StartupConfigSource::Path {
                path: config_path,
                overrides: &ConfigOverrides::default(),
            },
            locale,
            registry,
            clock,
            env,
        )
    }

    /// Like [`App::load`], with an explicit backend registry.
    ///
    /// The composition root passes the compiled-in registry; headless tests pass
    /// a registry holding a recording fake so every command path is exercised
    /// without an X server.
    pub fn load_with_registry(
        config_path: PathBuf,
        locale: &str,
        registry: &BackendRegistry,
    ) -> Result<(Self, Vec<ConfigDiagnostic>), AppError> {
        Self::load_with_registry_and_env(
            config_path,
            locale,
            registry,
            Box::new(SystemClock),
            StartupEnv::hermetic(),
        )
    }
}

mod accessors;
mod commands;
mod project;
mod reload;

fn workspace_ratios(
    raw: Option<&tessera_config::RawValue>,
    active: Option<u32>,
) -> std::collections::BTreeMap<tessera_core::WorkspaceId, f64> {
    use tessera_config::RawValue;
    let Some(RawValue::Mapping(entries)) = raw else {
        return Default::default();
    };
    entries
        .iter()
        .filter_map(|(key, value)| {
            let number = key.parse::<u32>().ok()?;
            if key.starts_with('+') || Some(number) == active {
                return None;
            }
            let ratio = match value {
                RawValue::Float(r) if r.is_finite() => *r,
                // Integer sizes lie on or outside the ends of the unit interval.
                RawValue::Integer(n) if *n <= 0 => 0.0,
                RawValue::Integer(_) | RawValue::Unsigned(_) => 1.0,
                _ => return None,
            };
            Some((
                tessera_core::WorkspaceId::new(number),
                tessera_core::commands::clamp_main_ratio(ratio),
            ))
        })
        .collect()
}

fn load_topology_profiles(
    config: &tessera_config::AppConfig,
) -> tessera_core::model::TopologyProfileStore {
    let mut store = tessera_core::model::TopologyProfileStore::default();
    let Some(tessera_config::RawValue::Mapping(map)) =
        config.extra.get(tessera_config::TOPOLOGY_PROFILES_KEY)
    else {
        return store;
    };
    for (storage_id, raw_profile) in map {
        let tessera_config::RawValue::Mapping(fields) = raw_profile else {
            continue;
        };
        let keys: Vec<_> = storage_id
            .split('+')
            .filter(|s| !s.is_empty())
            .map(tessera_core::OutputKey::new)
            .collect();
        if keys.is_empty() {
            continue;
        }
        let layout_memory = match fields.get("layout-memory") {
            Some(tessera_config::RawValue::String(s)) if s == "global" => {
                tessera_core::LayoutMemory::Global
            }
            _ => tessera_core::LayoutMemory::PerWorkspace,
        };
        let workspace = match fields.get("workspace") {
            Some(tessera_config::RawValue::Unsigned(n)) => u32::try_from(*n).ok(),
            Some(tessera_config::RawValue::Integer(n)) => u32::try_from(*n).ok(),
            _ => None,
        };
        let main_pane_ratio = match fields.get("main-pane-ratio") {
            Some(tessera_config::RawValue::Float(r)) => Some(*r),
            _ => None,
        };
        let gap = match fields.get("gap") {
            Some(tessera_config::RawValue::Unsigned(g)) => u32::try_from(*g).unwrap_or(0),
            Some(tessera_config::RawValue::Integer(g)) => u32::try_from(*g).unwrap_or(0),
            _ => config.window_margin_size,
        };
        let scoped_output = match (fields.get("scope"), fields.get("scope-output")) {
            (
                Some(tessera_config::RawValue::String(scope)),
                Some(tessera_config::RawValue::String(output)),
            ) if scope == "output" && !output.is_empty() => {
                Some(tessera_core::OutputKey::new(output.clone()))
            }
            _ => None,
        };
        store.save(
            tessera_core::model::TopologyKey::from_outputs(keys),
            tessera_core::model::TopologyProfile {
                layout_memory,
                workspace: workspace.map(tessera_core::WorkspaceId::new),
                workspace_ratios: workspace_ratios(fields.get("workspace-ratios"), workspace),
                main_pane_ratio,
                gap,
                scoped_output,
            },
        );
    }
    store
}

mod backend;
#[cfg(test)]
mod tests;

impl App {
    fn load_initial_values(&mut self) {
        self.topology_profiles = load_topology_profiles(&self.store.config);
        self.layout_suggestions = super::layout_suggestions::LayoutSuggestions::with_dismissed(
            super::layout_suggestions::stored_dismissals(&self.store.config),
        );
        self.current_topology_key = None;
        self.workspace_layouts_unseeded = false;
        self.state.forget_layouts();
        // The next inventory counts as the first one: it numbers the desktops as the file does.
        self.observed_once = false;
        self.translator.workspace_keys.clear();
    }
}
