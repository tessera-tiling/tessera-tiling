// SPDX-License-Identifier: GPL-3.0-or-later
//! Restoring a saved window session: windows already open are claimed, missing
//! applications are launched, each window is moved one step at a time and counts
//! as placed only once the observed state needs no further step.

use std::path::Path;

use crate::extensions::Feature;
use tessera_backend::{
    BackendError, BackendOperation, InspectionRequest, InspectionScope, TitleVisibility,
};
use tessera_config::{self as session_files, SessionFileError};
use tessera_core::observed::WindowTitle;
use tessera_core::rules::WindowRuleSet;
use tessera_core::saved_session::{
    LaunchError, Launcher, OpenWindow, PlacementStep, Resolution, RestoreOutcome, RestoreReport,
    RestoreRun, SavedSession, SessionName, capturable, plan_entry,
};

use super::*;
use crate::error::ErrorArg;

/// Where sessions are saved, what launches missing applications, the restore in
/// progress, if any, and the report of the last one that ended.
pub(super) struct WindowSessions {
    dir: Option<PathBuf>,
    launcher: Rc<dyn Launcher>,
    active: Option<ActiveRestore>,
    last: Option<LastRestore>,
}

/// The last restore that ended: its session, the application of each entry and its report.
struct LastRestore {
    name: SessionName,
    apps: Vec<String>,
    report: RestoreReport,
}

impl WindowSessions {
    pub(super) fn new(dir: Option<PathBuf>, launcher: Rc<dyn Launcher>) -> Self {
        Self {
            dir,
            launcher,
            active: None,
            last: None,
        }
    }
}

struct ActiveRestore {
    name: SessionName,
    started: Instant,
    run: RestoreRun,
    /// Per entry being placed: the outcome its first plan promised, and the step
    /// last sent for it, which is not sent again while the observation catches up.
    placing: BTreeMap<usize, (RestoreOutcome, Option<PlacementStep>)>,
}

impl App {
    /// Refuses while no output is known: the desktop was not read yet, so a window that is
    /// missing from the state may still be open.
    fn require_inventory(&self) -> Result<(), AppError> {
        if self.state.outputs.is_empty() {
            return Err(AppError::backend_operation_with_detail(
                &BackendError::NoInventory,
                self.localizer
                    .text(tessera_i18n::ids::UI_WELCOME_CONNECTING),
            ));
        }
        Ok(())
    }

    /// Saves the current session as `name` in `dir`; an existing session is replaced
    /// only with `replace`.
    pub fn save_window_session(
        &self,
        dir: &Path,
        name: SessionName,
        replace: bool,
        saved_at_unix: u64,
    ) -> Result<(), AppError> {
        self.require(Feature::WINDOW_SESSIONS)?;
        self.require_inventory()?;
        // Without the grant macOS lists the monitors and no window.
        if self.accessibility_withheld() {
            return Err(AppError::backend_operation(
                BackendError::PermissionRequired {
                    operation: BackendOperation::WindowEnumerate,
                },
            ));
        }
        if !replace && session_files::session_path(dir, &name).exists() {
            return Err(session_error(SessionFileError::Exists(dir.into()), &name));
        }
        let saved = SavedSession::capture(&self.state, name, saved_at_unix, self.workspace_moves());
        session_files::write_session(dir, &saved).map_err(|error| session_error(error, &saved.name))
    }

    /// Reads the session `name` from `dir` and starts restoring it. Missing applications are
    /// started when the saved setting says so, and never without `launch`.
    pub fn restore_window_session(
        &mut self,
        dir: &Path,
        name: &SessionName,
        launcher: &dyn Launcher,
        launch: bool,
    ) -> Result<(), AppError> {
        self.require(Feature::WINDOW_SESSIONS)?;
        let saved =
            session_files::read_session(dir, name).map_err(|error| session_error(error, name))?;
        let setting = self
            .store
            .config
            .preferences()
            .map_or(true, |preferences| preferences.window_sessions_launch);
        self.start_restore(saved, launcher, launch && setting)
    }

    pub fn rename_window_session(
        &self,
        dir: &Path,
        from: &SessionName,
        to: &SessionName,
    ) -> Result<(), AppError> {
        self.require(Feature::WINDOW_SESSIONS)?;
        session_files::rename_session(dir, from, to).map_err(|error| match error {
            SessionFileError::Exists(_) => session_error(error, to),
            error => session_error(error, from),
        })?;
        self.record_removed_files();
        Ok(())
    }

    /// Deletes the session `name`; free, so a user without Pro can clean up.
    pub fn delete_window_session(
        &self,
        dir: &Path,
        name: &SessionName,
        force: bool,
    ) -> Result<(), AppError> {
        session_files::delete_session(dir, name, force)
            .map_err(|error| session_error(error, name))?;
        self.record_removed_files();
        Ok(())
    }

    /// Starts restoring `saved`. Windows already open are placed; with `launch`, the
    /// applications of the other entries are launched through `launcher` and their
    /// windows placed once they appear. Only one restore runs at a time.
    pub fn start_restore(
        &mut self,
        saved: SavedSession,
        launcher: &dyn Launcher,
        launch: bool,
    ) -> Result<(), AppError> {
        self.require_inventory()?;
        if self.window_sessions.active.is_some() {
            return Err(AppError::new(tessera_i18n::ids::ERROR_SESSION_BUSY));
        }
        let mut restore = ActiveRestore {
            name: saved.name.clone(),
            started: self.clock.now(),
            run: RestoreRun::new(saved.entries.clone()),
            placing: BTreeMap::new(),
        };
        let windows = self.open_windows(&restore.run);
        restore.run.claim(&windows);
        let missing = restore.run.unmatched_apps();
        let unmanaged = if missing.is_empty() {
            Ok(HashSet::new())
        } else {
            self.unmanaged_apps()
        };
        for app in missing {
            let has_window = windows
                .iter()
                .any(|window| window.identity.get_field(app.field) == Some(app.value.as_str()));
            let launched = if !has_window
                && unmanaged
                    .as_ref()
                    .is_ok_and(|apps| apps.contains(&app.value))
            {
                Err(RestoreOutcome::Unmanaged)
            } else if !launch || saved.may_be_desktop_part(&app) {
                Err(RestoreOutcome::NotRunning)
            } else if let Err(error) = &unmanaged {
                // It may be a part of the desktop that already runs: never start it unseen.
                Err(RestoreOutcome::Failed {
                    error: error.message_id().as_str().to_owned(),
                })
            } else if let Resolution::Launchable(handle) = launcher.resolve(&app) {
                launcher.launch(&handle).map_err(|error| match error {
                    LaunchError::NotFound | LaunchError::Unsupported => {
                        RestoreOutcome::NotLaunchable
                    }
                    LaunchError::Failed(_) => RestoreOutcome::Failed {
                        error: error.to_string(),
                    },
                })
            } else {
                Err(RestoreOutcome::NotLaunchable)
            };
            match launched {
                Ok(()) => restore.run.launched(&app, Duration::ZERO),
                Err(outcome) => restore.run.launch_failed(&app, outcome),
            }
        }
        self.window_sessions.active = Some(restore);
        self.advance_restore();
        Ok(())
    }

    /// Ends the restore in progress: what is still pending fails with `error-pro-required`,
    /// windows already placed stay where they are.
    pub(super) fn cancel_restore(&mut self) {
        let Some(restore) = self.window_sessions.active.as_mut() else {
            return;
        };
        restore.run.cancel(RestoreOutcome::Failed {
            error: tessera_i18n::ids::ERROR_PRO_REQUIRED.as_str().to_owned(),
        });
        self.advance_restore();
    }

    /// The sessions folder this session started with.
    pub fn sessions_dir(&self) -> Result<&Path, AppError> {
        self.window_sessions
            .dir
            .as_deref()
            .ok_or_else(|| AppError::new(tessera_i18n::ids::ERROR_APP_PLATFORM_UNSUPPORTED))
    }

    /// The launcher this session started with.
    pub fn session_launcher(&self) -> Rc<dyn Launcher> {
        Rc::clone(&self.window_sessions.launcher)
    }

    /// The saved sessions, each with its time and entry count or the error that kept it
    /// unread, and whether a restore runs.
    pub(crate) fn window_sessions_report(&self) -> Result<serde_json::Value, AppError> {
        let dir = self.sessions_dir()?;
        // Only the folder itself can fail here: it is unreadable and left as it is.
        let listed = session_files::list_sessions(dir).map_err(|_| {
            AppError::with_args(
                tessera_i18n::ids::ERROR_SESSION_CORRUPT,
                vec![("path", ErrorArg::Text(dir.display().to_string()))],
            )
        })?;
        let sessions: Vec<_> = listed
            .into_iter()
            .map(|(name, read)| match read {
                Ok(saved) => serde_json::json!({
                    "name": name.as_str(),
                    "saved_at_unix": saved.saved_at_unix,
                    "entries": saved.entries.len(),
                    "apps": saved.entries.iter().map(|entry| entry.app.value.as_str()).collect::<Vec<_>>(),
                }),
                Err(error) => {
                    let error = session_error(error, &name);
                    serde_json::json!({
                        "name": name.as_str(),
                        "error": error.to_string(),
                        "error_id": error.message_id().as_str(),
                    })
                }
            })
            .collect();
        Ok(serde_json::json!({
            "sessions": sessions,
            "restoring": self.restore_in_progress(),
            "report": self.window_sessions.last.as_ref().map(|last| serde_json::json!({
                "name": last.name.as_str(),
                "complete": last.report.is_complete(),
                "entries": last.apps.iter().zip(&last.report.outcomes).map(|(app, outcome)| {
                    let mut entry = serde_json::json!(outcome);
                    entry["app"] = serde_json::json!(app);
                    entry
                }).collect::<Vec<_>>(),
            })),
        }))
    }

    /// The sessions that read, whether a restore runs and the last one that ended; `None`
    /// where sessions have no folder.
    pub(crate) fn window_session_facts(&self) -> Option<crate::extensions::WindowSessionFacts> {
        let dir = self.sessions_dir().ok()?;
        Some(crate::extensions::WindowSessionFacts {
            saved: session_files::list_sessions(dir)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|(_, read)| read.ok())
                .collect(),
            misnamed_files: session_files::misnamed_session_files(dir),
            restoring: self.restore_in_progress(),
            last_restore: self.window_sessions.last.as_ref().map(|last| {
                (
                    last.name.as_str().to_owned(),
                    last.apps
                        .iter()
                        .cloned()
                        .zip(last.report.outcomes.iter().cloned())
                        .collect(),
                )
            }),
        })
    }

    pub fn restore_in_progress(&self) -> bool {
        self.window_sessions.active.is_some()
    }

    /// The report of the last restore that ended.
    pub fn last_restore_report(&self) -> Option<&RestoreReport> {
        self.window_sessions.last.as_ref().map(|last| &last.report)
    }

    /// When the restore in progress gives up on what it still waits for.
    pub(super) fn restore_deadline(&self) -> Option<Instant> {
        let restore = self.window_sessions.active.as_ref()?;
        Some(restore.started + restore.run.next_deadline()?)
    }

    /// Claims the windows that appeared, sends each window being placed its next
    /// step, confirms the ones in place, and ends the restore once every entry has
    /// its outcome.
    pub(super) fn advance_restore(&mut self) {
        if self.monitors.held() {
            return;
        }
        let Some(mut restore) = self.window_sessions.active.take() else {
            return;
        };
        let windows = self.open_windows(&restore.run);
        restore.run.claim(&windows);
        let workspace_moves = self.workspace_moves();
        for (index, window) in restore.run.placing() {
            // Only place a window whose application is still observable and eligible.
            let entry = &restore.run.entries()[index];
            if !windows.iter().any(|current| {
                current.id == window
                    && current.identity.get_field(entry.app.field) == Some(entry.app.value.as_str())
            }) {
                continue;
            }
            let Some(observed) = self.state.windows.get(&window) else {
                continue;
            };
            let mut entry = restore.run.entries()[index].clone();
            if let Some(key) = self.monitor_key(entry.output.as_str()) {
                entry.output = tessera_core::OutputKey::new(key);
            }
            let plan = plan_entry(&entry, observed, &self.state, workspace_moves);
            let next = plan
                .steps
                .into_iter()
                .find(|step| !matches!(step, PlacementStep::SlotOrder(order) if self.slot_holder(window, *order).is_none()));
            let (promised, sent) = restore.placing.entry(index).or_insert((plan.outcome, None));
            match next {
                None => restore.run.confirm(index, promised.clone()),
                Some(step) if sent.as_ref() == Some(&step) => {}
                Some(step) => {
                    if let Err(error) = self.place(window, &step) {
                        restore.run.confirm(index, RestoreOutcome::Failed { error });
                    }
                    *sent = Some(step);
                }
            }
        }
        restore
            .run
            .expire(self.clock.now().saturating_duration_since(restore.started));
        let Some(report) = restore.run.report() else {
            self.window_sessions.active = Some(restore);
            return;
        };
        self.window_sessions.last = Some(LastRestore {
            name: restore.name.clone(),
            apps: restore
                .run
                .entries()
                .iter()
                .map(|entry| entry.app.value.clone())
                .collect(),
            report,
        });
        let text = self.localizer.text_with_pairs(
            tessera_i18n::ids::UI_WINDOW_SESSIONS_RESTORED,
            &[("name", restore.name.as_str().to_owned())],
        );
        self.push_feedback(text);
    }

    /// The applications with an open window that Tessera does not manage, as a panel, a dock or
    /// the desktop. A backend that cannot inspect names none.
    fn unmanaged_apps(&self) -> Result<HashSet<String>, AppError> {
        let Ok(inspection) = self.backend.inspection() else {
            return Ok(HashSet::new());
        };
        let request = InspectionRequest {
            scope: InspectionScope::All,
            titles: TitleVisibility::Redacted,
        };
        let windows = inspection
            .windows(request, &WindowRuleSet::default())
            .map_err(AppError::backend_operation)?;
        Ok(windows
            .into_iter()
            .filter(|window| !window.is_managed)
            .map(|window| window.app_name)
            .collect())
    }

    /// The windows a restore may claim, with the titles only when an entry asks for one.
    fn open_windows(&self, run: &RestoreRun) -> Vec<OpenWindow> {
        let titles = run
            .entries()
            .iter()
            .any(|entry| entry.title_pattern.is_some());
        self.state
            .windows
            .values()
            .filter(|window| capturable(window))
            .map(|window| OpenWindow {
                id: window.id(),
                // The session keeps no stacking order: ties go to the lowest window id.
                stacking: 0,
                identity: window.application_identity(),
                title: titles
                    .then(|| self.backend.window_metadata(window.id()).ok().flatten())
                    .flatten()
                    .map(|metadata| WindowTitle::new(metadata.title)),
            })
            .collect()
    }

    fn workspace_moves(&self) -> bool {
        let capabilities = self.backend.capabilities();
        capabilities.is_available(BackendOperation::WorkspaceEnumerate)
            && capabilities.is_available(BackendOperation::WindowWorkspaceMove)
    }

    /// The tiled window `window` swaps with to take position `order` of its area, the
    /// last one when the area has fewer; `None` when `window` already holds it.
    fn slot_holder(&self, window: WindowId, order: u16) -> Option<WindowId> {
        let observed = self.state.windows.get(&window)?;
        let workspace = observed
            .observed
            .membership
            .workspace_or(self.state.workspace);
        let tiled: Vec<WindowId> =
            self.state
                .area_members(workspace, observed.output())
                .into_iter()
                .filter(|id| {
                    self.state.windows.get(id).is_some_and(|window| {
                        !window.is_floating() && window.placement().is_tiled()
                    })
                })
                .collect();
        let holder = *tiled.get(usize::from(order)).or(tiled.last())?;
        (holder != window).then_some(holder)
    }

    /// Sends one placement step; the error is the message id of the reason it failed.
    fn place(&mut self, window: WindowId, step: &PlacementStep) -> Result<(), String> {
        self.monitors.exclude(window);
        let unsupported = || {
            tessera_i18n::ids::ERROR_APP_COMMAND_UNSUPPORTED
                .as_str()
                .to_owned()
        };
        let command = match *step {
            PlacementStep::MoveToOutput(output) => Command::MoveWindowToOutput { window, output },
            PlacementStep::MoveToWorkspace(workspace) => {
                Command::MoveWindowToWorkspace { window, workspace }
            }
            PlacementStep::SetFloating(floating) => Command::SetWindowFloating { window, floating },
            PlacementStep::SlotOrder(order) => match self.slot_holder(window, order) {
                Some(right) => Command::SwapWindows {
                    left: window,
                    right,
                },
                None => return Ok(()),
            },
            PlacementStep::SetState(wanted) => {
                let observed = self.state.windows.get(&window).ok_or_else(unsupported)?;
                // No command maximizes or fullscreens a window.
                if wanted.platform_state_differs(observed) {
                    return Err(unsupported());
                }
                Command::SetWindowSticky {
                    window,
                    sticky: wanted.sticky,
                }
            }
            PlacementStep::Frame(target) => {
                self.record_move(window);
                let sent = match self
                    .backend
                    .geometry_submit()
                    .and_then(|facet| facet.submit(window, target))
                {
                    Ok(()) => true,
                    Err(BackendError::UnsupportedOperation { .. }) => self
                        .backend
                        .geometry_request()
                        .and_then(|facet| facet.request(window, target))
                        .is_ok(),
                    Err(_) => false,
                };
                return if sent { Ok(()) } else { Err(unsupported()) };
            }
        };
        self.execute(command)
            .map_err(|error| error.message_id().as_str().to_owned())
    }
}

/// The catalog error of a session file failure; `name` names the session it concerns.
fn session_error(error: SessionFileError, name: &SessionName) -> AppError {
    use tessera_i18n::ids;
    let named =
        |id| AppError::with_args(id, vec![("name", ErrorArg::Text(name.as_str().to_owned()))]);
    let at = |id, path: PathBuf| {
        AppError::with_args(
            id,
            vec![("path", ErrorArg::Text(path.display().to_string()))],
        )
    };
    match error {
        SessionFileError::NotFound(_) => named(ids::ERROR_SESSION_NOT_FOUND),
        SessionFileError::Exists(_) => named(ids::ERROR_SESSION_EXISTS),
        SessionFileError::Corrupt(path) => at(ids::ERROR_SESSION_CORRUPT, path),
        SessionFileError::Version { path, .. } => at(ids::ERROR_SESSION_VERSION, path),
        SessionFileError::TooLarge(path) => at(ids::ERROR_SESSION_TOO_LARGE, path),
        SessionFileError::Io { path, .. } => at(ids::ERROR_SESSION_WRITE, path),
    }
}

#[cfg(test)]
mod first_frame_tests {
    use super::*;
    #[test]
    fn put_windows_back_remembers_a_saved_session_move() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("tessera.yml");
        std::fs::write(&config, "tiling-enabled: false\n").unwrap();
        let factory = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
            Default::default(),
        )));
        let mut app = crate::wiring::session_helpers::scripted_session(config, factory);
        let id = WindowId::new(1);
        let first = app.state.window(id).unwrap().observed.frame;
        assert!(app.state.window(id).unwrap().model.initial.is_none());
        app.place(
            id,
            &PlacementStep::Frame(tessera_app_test_support::harness::OFF_PLAN_FRAME),
        )
        .unwrap();
        assert_eq!(
            app.state.window(id).unwrap().model.initial.map(|v| v.frame),
            first
        );
    }
}
