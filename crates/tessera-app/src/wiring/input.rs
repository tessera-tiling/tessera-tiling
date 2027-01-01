// SPDX-License-Identifier: GPL-3.0-or-later
//! The session's single entry point.
//!
//! Every input from outside the session (the poll, the startup, a GAction,
//! the preferences window, the tray, an operating-system signal, a language
//! switch) is an [`Input`], and [`App::handle`] is the only way in. The
//! production callers use nothing else to change the session; they read it
//! through its accessors. What each input does is decided in [`App::handle`];
//! the steps it composes are private to the session, so a test reaches them
//! through `handle` too.

use super::session_component::{SessionComponent, SessionContext, shut_down_reversed};
use super::*;
use crate::runtime::hud_controller::report;
use tessera_ui::hud::HudNotice;

/// One step of [`TICK`].
type TickStep = fn(&mut App) -> Result<(), AppError>;

/// The tick's steps in order. Every step runs even when an earlier one
/// failed; the tick returns the first failure.
const TICK: [TickStep; 8] = [
    App::reconcile_backend_events,
    |app| {
        app.diagnostics.expire_geometry_pending();
        Ok(())
    },
    |app| {
        app.flush_scheduled_save(false);
        Ok(())
    },
    App::follow_sync,
    |app| {
        app.check_versions(false);
        Ok(())
    },
    App::follow_profiles,
    |app| {
        app.advance_restore();
        Ok(())
    },
    |app| {
        app.follow_seat();
        Ok(())
    },
];
use crate::wiring::frame_conciliation::trace::RelayoutCause;

use tessera_backend::BindingCollision;
use tessera_ui::debug_summary;
use tessera_ui::preferences::navigation::SectionId;

/// One input from outside the session.
///
/// The request is a value, so a test can
/// record a sequence and replay it. Keyboard shortcuts and custom-layout
/// answers are not variants of their own: they come in through the backend
/// and the layout worker, and [`Input::Tick`] drains both.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// One poll of the backend: drains its events (shortcuts included),
    /// collects the custom-layout answers, reconciles the geometry, writes a
    /// scheduled save whose time came, and re-reads the built-in display.
    Tick,
    /// The controller starts: the global shortcuts are registered, the
    /// built-in display is identified and the first layout pass tiles every
    /// output.
    Start,
    /// A command action id (`toggle-tiling`, `select-custom-<key>`, ...) from
    /// a GAction.
    Action(String),
    /// A core command a caller already holds as a value, such as one an
    /// action id alone cannot name (`SelectLayout` with an explicit layout).
    Command(Command),
    /// A change made in the preferences window.
    Preferences(PreferencesChange),
    /// A tray menu activation.
    Tray(TrayAction),
    /// The controller stops, on a termination signal or the tray's Quit: a
    /// scheduled save is written, the shortcuts are released, the decorations
    /// Tessera hid come back and the windows go back to their first frames.
    Shutdown,
    /// The operating system asked for the configuration to be read again.
    Reload,
    /// The language switched to this tag.
    Language(String),
    /// A rule editor asked to pick a window by clicking it.
    BeginPick,
    /// A rule editor checks whether the pick by click ended; an ended pick is
    /// handed out once.
    TakePick,
    /// The editor that started a pick by click left the screen (the
    /// Preferences window closed, another section is shown): the running pick
    /// is cancelled through the picker facet. Nothing happens when no pick
    /// runs.
    CancelPick,
}

/// What an applied [`Input`] leaves for its caller to do.
///
/// Pattern: none; a closed answer the caller matches.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// Applied; nothing is left for the caller.
    Applied,
    /// The controller started and the first layout pass tiled every output.
    /// The shortcut registration does not stop the start, so its outcome is
    /// here for the caller to report: the collisions with other clients, or
    /// the failure.
    Started {
        shortcuts: Result<Vec<BindingCollision>, AppError>,
    },
    /// A tick ran. A tick whose inventory read failed still applied its
    /// events, but observed nothing: the failure is here for the caller's
    /// failure streak.
    Ticked { inventory_failure: Option<AppError> },
    /// The configuration was read again, with these diagnostics.
    Reloaded(Vec<ConfigDiagnostic>),
    /// Announce the change in the heads-up display.
    Announce(Announcement),
    /// Present the preferences window on this page; a window already open
    /// comes forward on it.
    OpenPage(SectionId),
    /// Ask for consent to install the missing integration.
    AskIntegrationInstall,
    /// Open Permissions without requesting access from the system.
    OpenPermissions,
    /// Ask before restoring the layouts: present the "Restore layouts?" prompt
    /// (the tray's "Restore layouts…"). Nothing was restored.
    ConfirmResetLayouts,
    /// Put this report on the clipboard (the tray's "Copy report").
    CopyReport(String),
    /// End the controller: the caller stops it with [`Input::Shutdown`], as
    /// it does on a termination signal.
    Quit,
    /// The pick by click still runs; ask again later.
    PickRunning,
    /// The pick by click ended with this outcome for the rule editors. When
    /// no pick runs and none ended, the outcome is a cancellation, so no
    /// editor keeps waiting.
    PickEnded(tessera_ui::preferences::ClickPickOutcome),
}

/// The answer of [`App::handle`].
///
/// Pattern: none; plain data. The feedback is separate from the result
/// because a refused input may still have produced some.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Handled {
    /// The input applied, or the error that refused it. Nothing is dropped
    /// silently.
    pub result: Result<Reply, AppError>,
    /// The localized feedback the input produced, for the HUD.
    pub feedback: Vec<HudNotice>,
}

/// What [`App::shut_down_for_exit`] leaves for its caller to report.
#[derive(Debug)]
pub struct ShutdownOutcome {
    /// The shutdown applied, or the last failure it hit; earlier failures
    /// were already reported.
    pub result: Result<Reply, AppError>,
    /// The save the shutdown wrote without its directory flush: the one
    /// warning nothing else reports.
    pub unsynced: Option<AppError>,
}

impl App {
    /// Applies one input and returns its answer with the feedback it produced.
    ///
    /// The single entry point of the session: what
    /// each input does is decided here. The steps it composes (the backend
    /// drain, the layout pass, the reducer, the persistence) are private to
    /// the session, so nothing reaches them but through this method.
    pub fn handle(&mut self, input: Input) -> Handled {
        self.handle_input(input, false)
    }

    pub(super) fn handle_window_change(&mut self, change: PreferencesChange) -> Handled {
        self.handle_input(Input::Preferences(change), true)
    }

    fn handle_input(&mut self, input: Input, in_window: bool) -> Handled {
        // The preferences window says a permission refusal in its own footer.
        let tells_permission =
            matches!(input, Input::Action(_) | Input::Tray(_) | Input::BeginPick);
        let before = if matches!(
            &input,
            Input::Action(_)
                | Input::Command(_)
                | Input::Preferences(_)
                | Input::Tray(_)
                | Input::Reload
        ) {
            self.end_monitor_wait()
        } else {
            Ok(())
        };
        let result = before.and_then(|()| match input {
            Input::Tick => self.tick(),
            Input::Start => self
                .start()
                .inspect_err(|error| self.record_first_failure(error)),
            Input::Action(id) => self.action(&id),
            Input::Command(command) => self.execute(command).map(|()| Reply::Applied),
            Input::Preferences(change) => self.preferences(change),
            Input::Tray(action) => self.tray(action),
            Input::Shutdown => self.shut_down(),
            Input::Reload => self.reload_config().map(Reply::Reloaded),
            Input::Language(tag) => {
                self.set_locale(&tag);
                Ok(Reply::Applied)
            }
            Input::BeginPick => self.begin_pick().map(|()| Reply::Applied),
            Input::TakePick => Ok(self.take_pick()),
            Input::CancelPick => self.cancel_pick().map(|()| Reply::Applied),
        });
        // The window shows this reason itself. Other inputs use the notifier.
        if !in_window && let Err(error) = &result {
            self.notify_room_error(error);
        }
        if tells_permission
            && let Err(error) = &result
            && matches!(
                error.message_id().as_str(),
                "error-config-paused" | "error-window-stopped"
            )
        {
            self.push_feedback(error.notice(&self.localizer));
        }
        if tells_permission
            && let Err(error) = &result
            && let Some(notice) = error.permission_notice(&self.localizer)
        {
            self.push_feedback(HudNotice::permission_missing(notice));
        }
        if !self.state.policy.return_windows_with_monitor {
            self.monitors.disable();
        }
        if let Some(warning) = self.store.take_unsynced() {
            self.push_feedback(
                warning
                    .notice(&self.localizer)
                    .with_level(tessera_ui::toolkit::component::Level::Warning),
            );
        }
        self.tell_problems();
        Handled {
            result,
            feedback: self.drain_feedback(),
        }
    }

    /// One poll: runs [`TICK`], then re-reads the built-in display.
    fn tick(&mut self) -> Result<Reply, AppError> {
        if self.stopped() {
            return Ok(Reply::Applied);
        }
        if self.state.policy.focus_follows_mouse {
            self.observe_pointer_output();
        }
        let mut result = Ok(());
        self.monitors.tick = Some(self.clock.now());
        for step in TICK {
            result = result.and(step(self));
        }
        self.monitors.tick = None;
        let inventory_failure = self.inventory_failure();
        if result.is_ok()
            && inventory_failure.is_none()
            && let Some(notice) = self.first_arrangement()
        {
            self.push_feedback(notice);
        }
        result.map(|()| Reply::Ticked { inventory_failure })
    }

    /// The session's components in tick order, and the context they run against.
    pub(super) fn components<'a>(
        &'a mut self,
        commands: &'a mut Vec<Command>,
    ) -> (SessionContext<'a>, [&'a mut dyn SessionComponent; 2]) {
        (
            SessionContext {
                clock: &*self.clock,
                store: &mut self.store,
                commands,
            },
            [&mut self.layout_suggestions, &mut self.sync],
        )
    }

    /// The controller start: the global shortcuts are registered, then the first
    /// layout pass tiles every output. A failed pass is the answer; a
    /// registration failure that comes with it is reported here, so it is not lost.
    fn start(&mut self) -> Result<Reply, AppError> {
        self.problems.start(self.clock.now());
        self.shortcuts.wanted = true;
        let shortcuts = self.register_shortcuts();
        match self.backend.snapshot() {
            Ok(snapshot) => self.observe_backend_snapshot(snapshot)?,
            Err(tessera_backend::BackendError::NoInventory) => {}
            Err(error) => return Err(AppError::backend_operation(error)),
        }
        match self.retile_all(RelayoutCause::Start) {
            Ok(()) => Ok(Reply::Started { shortcuts }),
            Err(error) => {
                if let Err(registration) = &shortcuts {
                    report(&self.localizer, registration);
                }
                Err(error)
            }
        }
    }

    /// A command action id, from a GAction or the tray.
    fn action(&mut self, id: &str) -> Result<Reply, AppError> {
        if let Some(token) = id.strip_prefix("swap-offer-dismiss:") {
            self.dismiss_swap_offer(token);
            return Ok(Reply::Applied);
        }
        if let Some(token) = id.strip_prefix("swap-offer-accept:") {
            self.accept_swap_offer(token)?;
            return Ok(Reply::Applied);
        }
        if let Some(token) = id.strip_prefix("swap-offer-undo:") {
            self.undo_swap_offer(token)?;
            return Ok(Reply::Applied);
        }
        self.execute_action(id).map(|()| Reply::Applied)
    }

    /// A preferences change, from the preferences window or the tray.
    fn preferences(&mut self, change: PreferencesChange) -> Result<Reply, AppError> {
        if change.writes_preference() || matches!(change, PreferencesChange::ResetLayouts) {
            self.store.refuse_while_broken()?;
        }
        apply_change(self, change)
            .map(|announcement| announcement.map_or(Reply::Applied, Reply::Announce))
    }

    /// A tray menu activation. An entry the preferences window or a GAction
    /// also offers takes their path, so the tray never behaves on its own.
    pub(super) fn tray(&mut self, action: TrayAction) -> Result<Reply, AppError> {
        // Structured fields only: a tray click is distinguishable in the log
        // from the same action reaching the core by shortcut or MCP.
        tracing::debug!(source = "tray", action = ?action);
        match action {
            TrayAction::ToggleTiling => self.action(tessera_core::actions::ids::TOGGLE_TILING),
            TrayAction::SelectLayout(layout) => {
                self.preferences(PreferencesChange::SelectLayout(layout))
            }
            TrayAction::SelectCustomLayout(key) => {
                self.select_custom_layout(&key).map(|()| Reply::Applied)
            }
            // "Preferences…" opens on the page the model names, resolved here, when the
            // item is used, not when the menu was built.
            TrayAction::OpenConfigFile => self.preferences(PreferencesChange::OpenConfigFile),
            TrayAction::OpenPreferences => Ok(Reply::OpenPage(preferences_model(self).active_tab)),
            TrayAction::OpenPage(section) => Ok(Reply::OpenPage(section)),
            TrayAction::AskIntegrationInstall => Ok(Reply::AskIntegrationInstall),
            TrayAction::OpenPermissions => Ok(Reply::OpenPermissions),
            TrayAction::RestoreWindowPositions => {
                self.action(tessera_core::actions::ids::RESTORE_WINDOW_POSITIONS)
            }
            TrayAction::ArrangeAgain => self.action(tessera_core::actions::ids::ENABLE_TILING),
            TrayAction::NewVersionNotes(version) => {
                super::new_version::open_notes(&version, crate::platform::opener().as_ref())?;
                Ok(Reply::Applied)
            }
            TrayAction::Reevaluate => self.action(tessera_core::actions::ids::REEVALUATE_WINDOWS),
            TrayAction::CopyReport => Ok(Reply::CopyReport(self.report_text())),
            // The tray asks first, as the About page does: the prompt's yes sends
            // `PreferencesChange::ResetLayouts` back through the preferences path.
            TrayAction::ResetLayouts => Ok(Reply::ConfirmResetLayouts),
            // `Effect::Relaunch` raises the flag the poll loop honours.
            TrayAction::UseProfile(name) => self
                .choose_profile(name.as_deref())
                .map(|()| Reply::Applied),
            TrayAction::AnswerSwap { id, answer } => {
                self.preferences(PreferencesChange::AnswerSwap { id, answer })
            }
            TrayAction::SessionCard(event) => {
                self.card_input(event);
                Ok(Reply::Applied)
            }
            TrayAction::RestoreSession(name) => {
                self.restore_session_named(&name).map(|()| Reply::Applied)
            }
            TrayAction::ShowShortcuts => self.action(tessera_core::actions::ids::SHOW_SHORTCUTS),
            TrayAction::Relaunch => self.action(tessera_core::actions::ids::RELAUNCH_CONTROLLER),
            TrayAction::OpenWelcome => {
                self.store.refuse_while_broken()?;
                if !self.first_question && !self.state.policy.tiling_enabled {
                    self.revisiting = true;
                    self.welcome_login = self.autostart_enabled();
                }
                self.welcome_requested = self.welcome().is_some();
                Ok(Reply::Applied)
            }
            TrayAction::Quit => Ok(Reply::Quit),
        }
    }

    /// The diagnostic report the Debug page copies, for the tray's
    /// "Copy report". The facts only a toolkit knows (its version) are left
    /// out; the session's own are read here.
    fn report_text(&self) -> String {
        let model = preferences_model(self);
        let facts = crate::platform::host_facts()
            .iter()
            .filter(|fact| fact.paste_safe)
            .fold(model.debug.runtime.clone(), |facts, fact| {
                facts.with_host_fact(fact.key, &fact.value)
            })
            .with_ui_choice(model.debug.ui_provider.as_ref());
        debug_summary(&model, &self.localizer, &facts)
    }

    /// Releases the shortcuts, gives back the decorations Tessera hid, puts
    /// the windows back at their first frames, then shuts the components down
    /// in the reverse of tick order. Every step runs even when an earlier one
    /// failed; when several fail, the earlier failures are reported here and
    /// the last one returned.
    ///
    /// The decorations go before the frames: a window goes back with the
    /// extents it had when it was first seen.
    fn shut_down(&mut self) -> Result<Reply, AppError> {
        self.flush_scheduled_save(true);
        if self.stopped() {
            return Ok(Reply::Applied);
        }
        self.shortcuts.wanted = false;
        let released = self.unregister_shortcuts();
        self.monitors.cancel_wait();
        let restored = if self.store.fault.is_none() {
            let restored = self.restore_initial_geometry(true).map(drop);
            self.monitors.finish(
                self.backend.snapshot().ok().as_ref(),
                &self.recovery.watches,
            );
            restored
        } else {
            Ok(())
        };
        let mut commands = Vec::new();
        let (mut ctx, mut components) = self.components(&mut commands);
        let stopped = shut_down_reversed(&mut components, &mut ctx);
        let mut failures: Vec<AppError> = [released, restored]
            .into_iter()
            .filter_map(Result::err)
            .chain(stopped)
            .collect();
        let Some(last) = failures.pop() else {
            return Ok(Reply::Applied);
        };
        for earlier in &failures {
            report(&self.localizer, earlier);
        }
        Err(last)
    }

    /// Shuts the session down for the controller's exit. Only the unsynced
    /// save is handed back: the window refusals were reported when they
    /// happened, and the last failure is returned, so the feedback is dropped
    /// rather than logged a second time.
    pub fn shut_down_for_exit(&mut self) -> ShutdownOutcome {
        let result = self.shut_down();
        let unsynced = self.store.take_unsynced();
        drop(self.drain_feedback());
        ShutdownOutcome { result, unsynced }
    }

    /// Whether `Effect::Relaunch` ran. The controller quits and re-executes
    /// itself when it sees it, so reading it does not reset it.
    pub fn relaunch_requested(&self) -> bool {
        self.process_requests.contains(&ProcessRequest::Relaunch)
    }

    /// Whether the agents page asked to undo the last agent action; reading it resets it.
    pub fn take_undo_agent_request(&mut self) -> bool {
        self.process_requests
            .remove(&ProcessRequest::UndoAgentAction)
    }

    /// Whether the configuration was reloaded since the last call; reading it resets it.
    pub(crate) fn take_language_request(&mut self) -> bool {
        self.process_requests
            .remove(&ProcessRequest::FollowLanguage)
    }

    /// Whether the MCP switch was turned on after a start that failed; reading it resets it.
    pub fn take_mcp_retry_request(&mut self) -> bool {
        self.process_requests.remove(&ProcessRequest::RetryMcp)
    }

    /// Whether the About page asked to quit. The controller stops when it sees
    /// it, so reading it does not reset it.
    pub fn quit_requested(&self) -> bool {
        self.process_requests.contains(&ProcessRequest::Quit)
    }
}

#[cfg(test)]
mod problem_tests {
    use super::*;
    use crate::wiring::session_helpers::session_with_config;

    #[test]
    fn problem_notice_waits_for_start_and_keeps_file() {
        let (_home, mut app) = session_with_config("not-a-setting: 1\n");
        let before = std::fs::read(app.store.path()).unwrap();
        assert!(app.handle(Input::Language("en".into())).feedback.is_empty());
        let now = app.clock.now();
        let answer = app.handle(Input::Start);
        assert!(answer.feedback.is_empty());
        assert!(app.next_deadline().is_some_and(|due| due >= now));
        assert_eq!(before, std::fs::read(app.store.path()).unwrap());
    }
}
