// SPDX-License-Identifier: GPL-3.0-or-later
//! One poll tick: what the loop drains, applies and reports each time it wakes.

use std::cell::{Cell, RefCell};
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use tessera_core::backoff::{FailureStreak, RepeatedFailures};
use tessera_core::timing::AUTOSTART_RECHECK;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::remote::PreferencesService;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::tray::{TrayAction, TrayIcon, TrayMenuModel};
use tessera_ui::{ApplicationHandle, Notifier};

use crate::control::PendingOps;
use crate::extensions::McpListenerPort;
use crate::platform::SignalSource;
use crate::wiring::{
    App, Input, PREFERENCES_ACTION, Reply, apply_live_settings, follow_configured_language,
    tray_model, tray_tree,
};
use crate::{AppError, message_ids};

use super::super::daemon::ReadinessGate;
use super::super::daemon::{DaemonNotifier, SignalIntent};
use super::super::hud_controller::{announce, report, show_feedback};
use super::{
    apply_reload, confirm_reset_layouts, copy_report, follow_active_locale, follow_session_changes,
    poll_outcome, show_integration_install, show_page, stop_controller,
};

/// Everything one tick reads or carries to the next.
///
/// Pattern: none; it is the poll loop's state, split out so each step of the
/// tick is a method. [`TickState::tick`] runs the steps in a fixed order.
pub(super) struct TickState {
    /// The tray lost what it showed and draws it again, changed or not.
    pub(super) redraw_tray: bool,
    pub(super) working_set: super::WorkingSetSurface,
    pub(super) panel: tessera_ui::panel::Controller,
    pub(super) session: Rc<RefCell<App>>,
    pub(super) app_notifier: Rc<RefCell<Notifier>>,
    pub(super) application: ApplicationHandle,
    pub(super) relaunch_flag: Rc<Cell<bool>>,
    pub(super) terminal_backend_error: Rc<RefCell<Option<AppError>>>,
    pub(super) active_locale: Rc<Cell<&'static str>>,
    pub(super) locale_env: fn() -> tessera_i18n::LocaleEnv,
    pub(super) signals: SignalSource,
    pub(super) notifier: DaemonNotifier,
    pub(super) readiness: Rc<ReadinessGate>,
    pub(super) tray_requests: Receiver<TrayAction>,
    /// Local cross-platform IPC control port for `tessera do` and `tessera layout watch`.
    pub(super) control: crate::platform::ControlPort,
    /// What a preferences window in its own process reads and changes: the same model and
    /// change path an in-process window uses.
    pub(super) prefs_service: PreferencesService,
    /// The MCP listener the configuration asks for, and what it is observed to do.
    pub(super) mcp: Box<dyn McpListenerPort>,
    /// Mutations waiting for the observation that confirms them. Shared with
    /// the loop's deadline closure so a timeout wakes the loop.
    pub(super) pending_mcp: Rc<RefCell<PendingOps>>,
    pub(super) hud: Rc<RefCell<Option<tessera_ui::Hud>>>,
    pub(super) tray_mirror: Box<dyn FnMut(TrayIcon, Tree)>,
    pub(super) reconcile_tray: Box<dyn FnMut()>,
    /// Feedback the startup inputs produced, shown on the first tick.
    pub(super) startup_feedback: Vec<HudNotice>,
    pub(super) supervised: bool,
    pub(super) last_tray_model: TrayMenuModel,
    /// When the pending login-item approval was last re-read.
    pub(super) autostart_checked: Instant,
    pub(super) backend_failures: FailureStreak,
    pub(super) shell_failures: RepeatedFailures,
    pub(super) localizer_locale: &'static str,
    pub(super) localizer: Localizer,
}

/// What the tray activations of one tick asked for.
///
/// Pattern: none; a plain result record of [`TickState::run_tray_actions`].
struct TrayOutcome {
    /// An activation ran, so the tray needs a fresh snapshot.
    touched: bool,
    /// The tray's Quit ran.
    quit_requested: bool,
}

fn supervised_failure(supervised: bool, notifier: &Notifier, text: &str) -> Option<AppError> {
    if !supervised {
        return None;
    }
    let _ = notifier.notify_before_exit(text);
    Some(AppError::new(tessera_i18n::ids::ERROR_WINDOW_STOPPED))
}

impl TickState {
    /// One tick, in this order (a contract): 1. pending daemon signals,
    /// 2. the backend reconciliation, with the window count and the failure
    /// streak, 2b. the MCP mutations that reconciliation confirmed, 3. queued
    /// tray actions, 3b. queued MCP jobs, 4. the language of a reload, the settings the HUD,
    /// the notifier and the look follow, then the feedback of every input,
    /// 5. the tray mirror and an open preferences window, 6. quit, progress and relaunch. `Break` leaves the
    /// loop.
    pub(super) fn tick(&mut self) -> ControlFlow<()> {
        follow_active_locale(
            &self.active_locale,
            &mut self.localizer_locale,
            &mut self.localizer,
        );
        // The feedback of every input of this tick, shown together below.
        let mut feedback = std::mem::take(&mut self.startup_feedback);
        self.working_set.dispatch(&mut self.session.borrow_mut());
        self.drain_signals(&mut feedback)?;
        if self.session.borrow_mut().correction_due() {
            feedback.extend(apply_reload(
                &self.session,
                Some(&self.application),
                &self.notifier,
                &self.readiness,
                &self.localizer,
                &(self.locale_env)(),
            ));
        }
        self.reconcile(&mut feedback)?;
        let welcome = self.session.borrow_mut().take_welcome_action();
        if let Some(action) = welcome {
            self.application.actions().activate_action(action);
        }
        // Right after the reconcile, so a snapshot that arrived this tick can
        // confirm a mutation submitted on an earlier one.
        self.pending_mcp
            .borrow_mut()
            .evaluate(&self.session.borrow(), Instant::now());
        // Shell failures no result could carry (Win32 windows that failed to
        // open) reach the user through the same notification path.
        for failure in self.application.lifecycle().take_failures() {
            let text = failure.text(&self.localizer);
            tracing::warn!("{text}");
            if self.shell_failures.is_news(&text, Instant::now()) {
                feedback.push(HudNotice::runtime_failed(&failure, &self.localizer));
            }
        }
        let tray = self.run_tray_actions(&mut feedback);
        self.mcp.follow(
            &self.session,
            &self.pending_mcp,
            &self.localizer,
            &mut feedback,
        );
        self.run_mcp_jobs();
        self.mcp.notify_changes(&self.session);
        let relaunch = self.session.borrow().relaunch_requested();
        let quit = tray.quit_requested || self.session.borrow().quit_requested();
        if self.session.borrow_mut().take_language_request() {
            let links = (self.locale_env)();
            feedback.extend(follow_configured_language(&self.session, &links));
            // The rest of the tick speaks the new language.
            follow_active_locale(
                &self.active_locale,
                &mut self.localizer_locale,
                &mut self.localizer,
            );
        }
        apply_live_settings(&self.session, &self.hud, &self.app_notifier);
        show_feedback(&self.app_notifier.borrow(), &self.localizer, feedback);
        self.working_set
            .follow(&self.application, &self.session.borrow(), quit || relaunch);
        let requested = !quit && !relaunch && self.session.borrow().panel_requested();
        if let Some(event) = self.panel.update(
            requested,
            || {
                let mut panel = self.application.hud().create_panel()?;
                if let Some(area) = self.session.borrow().hud_area() {
                    panel.place_within(area);
                }
                Some(panel)
            },
            || self.session.borrow().panel_model(),
            |window| {
                let session = Rc::clone(&self.session);
                let area = session.borrow().hud_area();
                Box::new(move || {
                    if let (Some(area), Ok(session)) = (area, session.try_borrow()) {
                        session.place_panel(window, area);
                    }
                })
            },
        ) {
            self.session.borrow_mut().close_panel();
            if matches!(event, tessera_ui::panel::PanelEvent::Change) {
                show_page(
                    &self.control,
                    &self.application,
                    Some(tessera_ui::SectionId::Shortcuts),
                );
            }
        }
        let redraw = std::mem::take(&mut self.redraw_tray);
        self.mirror_tray(tray.touched || redraw);
        // After every input of the tick, so an open preferences window follows a shortcut, the
        // tray and an agent at once. A monitor plugged in or out rebuilds the window; any other
        // change only makes it read the session.
        if follow_session_changes(&self.session, &self.application) {
            self.control.publish_preferences(&self.prefs_service);
        }
        self.finish_tick(quit, relaunch)
    }

    /// Runs the queued MCP jobs on the session, on this thread; see
    /// [`McpListenerPort::run_jobs`].
    fn run_mcp_jobs(&mut self) {
        let undo = self.session.borrow_mut().take_undo_agent_request();
        if undo {
            self.pending_mcp
                .borrow_mut()
                .undo_last_arrangement(&mut self.session.borrow_mut());
        }
        self.control.run_jobs(&self.session, &self.pending_mcp);
        self.control.run_preferences(&self.prefs_service);
        if self.control.take_open_preferences() {
            show_page(&self.control, &self.application, None);
        }
        self.mcp.run_jobs(&self.session, &self.pending_mcp);
    }

    /// Applies the pending daemon signals.
    fn drain_signals(&mut self, feedback: &mut Vec<HudNotice>) -> ControlFlow<()> {
        for intent in self.signals.pending() {
            match intent {
                SignalIntent::Reload => {
                    feedback.extend(apply_reload(
                        &self.session,
                        Some(&self.application),
                        &self.notifier,
                        &self.readiness,
                        &self.localizer,
                        &(self.locale_env)(),
                    ));
                    // A reload may switch the language: the rest of the tick
                    // speaks the new one.
                    follow_active_locale(
                        &self.active_locale,
                        &mut self.localizer_locale,
                        &mut self.localizer,
                    );
                }
                SignalIntent::Shutdown => {
                    stop_controller(
                        &mut self.session.borrow_mut(),
                        &self.notifier,
                        &self.localizer,
                    );
                    self.application.lifecycle().quit();
                    return ControlFlow::Break(());
                }
            }
        }
        ControlFlow::Continue(())
    }

    /// Reconciles the backend and counts the failure streak; a terminal streak stops the controller.
    fn reconcile(&mut self, feedback: &mut Vec<HudNotice>) -> ControlFlow<()> {
        if self.session.borrow().stopped() {
            // A connection that came back shows no menu until it is drawn again.
            self.redraw_tray |= self.session.borrow().deliver_surface_presses();
            return ControlFlow::Continue(());
        }
        let handled = self.session.borrow_mut().handle(Input::Tick);
        feedback.extend(handled.feedback);
        let result = handled.result.and_then(|reply| match reply {
            Reply::Ticked { inventory_failure } => poll_outcome(Ok(()), inventory_failure),
            Reply::Applied
            | Reply::Started { .. }
            | Reply::Reloaded(_)
            | Reply::Announce(_)
            | Reply::OpenPage(_)
            | Reply::AskIntegrationInstall
            | Reply::OpenPermissions
            | Reply::ConfirmResetLayouts
            | Reply::CopyReport(_)
            | Reply::Quit
            | Reply::PickRunning
            | Reply::PickEnded(_) => Ok(()),
        });
        match result {
            Ok(()) => {
                self.backend_failures.reset();

                // The reconciliation applied everything the session owed the
                // backend: the layout pass of this tick succeeded. The gate
                // closes the startup sequence the first time it happens, and
                // stays closed for every later tick.
                if let Err(error) = self.readiness.declare_ready(&self.notifier) {
                    report(&self.localizer, &error);
                }
            }
            Err(error) => {
                if self.backend_failures.record_failure() {
                    report(&self.localizer, &error);
                    let notice = self.session.borrow_mut().stop_arranging();
                    let Some(terminal) = supervised_failure(
                        self.supervised,
                        &self.app_notifier.borrow(),
                        &notice.text,
                    ) else {
                        feedback.push(notice);
                        return ControlFlow::Continue(());
                    };
                    *self.terminal_backend_error.borrow_mut() = Some(terminal);
                    self.application.lifecycle().quit();
                    return ControlFlow::Break(());
                }
                if self.backend_failures.count() == 1 {
                    report(&self.localizer, &error);
                }
                tracing::warn!(
                    consecutive_backend_failures = self.backend_failures.count(),
                    "{}",
                    self.localizer.text(message_ids::BACKEND_RETRY)
                );
            }
        }
        ControlFlow::Continue(())
    }

    /// Runs the tray activations on the session, on the GTK thread.
    fn run_tray_actions(&mut self, feedback: &mut Vec<HudNotice>) -> TrayOutcome {
        let mut outcome = TrayOutcome {
            touched: false,
            quit_requested: false,
        };
        for action in self.tray_requests.try_iter() {
            outcome.touched = true;
            let handled = self.session.borrow_mut().handle(Input::Tray(action));
            feedback.extend(handled.feedback);
            match handled.result {
                Ok(Reply::Announce(announcement)) => {
                    announce(
                        &self.app_notifier.borrow(),
                        &self.localizer,
                        &self.session.borrow(),
                        announcement,
                    );
                }
                Ok(Reply::OpenPage(section)) => {
                    show_page(&self.control, &self.application, section);
                }
                Ok(Reply::AskIntegrationInstall) => {
                    show_integration_install(&self.control, &self.application);
                }
                Ok(Reply::OpenPermissions) => {
                    // A provider without a Permissions page opens Preferences.
                    let action = if self
                        .application
                        .actions()
                        .has_action(tessera_ui::PERMISSIONS_ACTION)
                    {
                        tessera_ui::PERMISSIONS_ACTION
                    } else {
                        PREFERENCES_ACTION
                    };
                    self.application.actions().activate_action(action);
                }
                // A provider without the prompt action opens the About page, whose
                // button asks the same question: nothing is restored unasked.
                Ok(Reply::ConfirmResetLayouts) => confirm_reset_layouts(&self.application),
                Ok(Reply::CopyReport(report_text)) => copy_report(
                    &self.application,
                    &report_text,
                    self.localizer_locale,
                    &self.app_notifier,
                ),
                Ok(Reply::Quit) => outcome.quit_requested = true,
                Ok(
                    Reply::Applied
                    | Reply::Started { .. }
                    | Reply::Ticked { .. }
                    | Reply::Reloaded(_)
                    | Reply::PickRunning
                    | Reply::PickEnded(_),
                ) => {}
                Err(error) => report(&self.localizer, &error),
            }
        }
        outcome
    }

    /// Mirrors the session into the tray. The tray does not flip its
    /// own state, so any tray activation (`touched`) forces a fresh snapshot of
    /// the applied state, even when the model is unchanged.
    pub(super) fn mirror_tray(&mut self, touched: bool) {
        (self.reconcile_tray)();
        // The user approves the login item in System Settings, outside this app: while
        // the system waits for that, re-read the state so the tray follows without a restart.
        if self.autostart_checked.elapsed() >= AUTOSTART_RECHECK {
            self.autostart_checked = Instant::now();
            let mut session = self.session.borrow_mut();
            if let Ok(provider) = session.autostart_provider() {
                session.recheck_pending_autostart(provider.as_ref());
            }
        }
        let current = tray_model(&self.session.borrow());
        // The user changes the integration in the settings of the desktop too, and no event of
        // the backend tells an open page about it.
        if current.integration != self.last_tray_model.integration {
            self.session
                .borrow_mut()
                .record_preferences_change(tessera_ui::SessionChange::Values);
        }
        if touched || current != self.last_tray_model {
            let (icon, tree) = tray_tree(&current);
            (self.tray_mirror)(icon, tree);
            self.last_tray_model = current;
        }
    }

    /// Honours a quit, reports progress, then honours a relaunch.
    fn finish_tick(&mut self, quit_requested: bool, relaunch: bool) -> ControlFlow<()> {
        if quit_requested {
            stop_controller(
                &mut self.session.borrow_mut(),
                &self.notifier,
                &self.localizer,
            );
            self.application.lifecycle().quit();
            return ControlFlow::Break(());
        }

        // Progress only counts when the main context really ran.
        if let Err(error) = self.notifier.progress() {
            report(&self.localizer, &error);
        }

        if relaunch {
            // Leaves the loop; `run` re-executes the binary afterwards,
            // once the GApplication name has been released.
            self.relaunch_flag.set(true);
            self.application.lifecycle().quit();
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}

#[test]
fn supervised_loss_delivers_one_system_notice_even_with_hud() {
    use tessera_ui::{NotificationError, NotificationStrategy};
    struct Channel(Cell<usize>);
    impl NotificationStrategy for Channel {
        fn try_deliver(&self, _: &str, notice: &HudNotice) -> Result<(), NotificationError> {
            assert!(notice.actions.is_none());
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }
    let system = Rc::new(Channel(Cell::new(0)));
    let hud = Rc::new(Channel(Cell::new(0)));
    let notifier = Notifier::with_strategies(
        tessera_settings::NotificationStyle::Hud,
        system.clone(),
        hud.clone(),
    );
    assert!(supervised_failure(false, &notifier, "lost").is_none());
    assert_eq!(system.0.get(), 0);
    let error = supervised_failure(true, &notifier, "lost").unwrap();
    assert_eq!(error.message_id(), tessera_i18n::ids::ERROR_WINDOW_STOPPED);
    assert_eq!((system.0.get(), hud.0.get()), (1, 0));
}
