// SPDX-License-Identifier: GPL-3.0-or-later
//! Controller ticks on the GTK main loop.
//!
//! Each tick, woken as [`crate::runtime::wakeup`] decides, in this order: applies
//! pending daemon signals, reconciles backend events (with the
//! consecutive-failure streak), runs queued tray actions, shows session
//! feedback, mirrors the tray model, and honours quit and relaunch requests.
//! [`crate::wiring`] builds the shared state and hands it over through
//! `PollContext`; this module owns the loop.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use tessera_core::backoff::{BACKEND_FAILURE_LIMIT, FailureStreak};
use tessera_i18n::Localizer;
use tessera_ui::hud::HudNotice;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::tray::{TrayAction, TrayIcon};
use tessera_ui::{ApplicationHandle, Notifier};

use super::daemon::DaemonNotifier;
pub use super::daemon::ReadinessGate;
use super::hud_controller::{report, report_diagnostic, show_feedback};
use crate::AppError;
use crate::control::PendingOps;
use crate::platform::SignalSource;
use crate::wiring::{
    App, PREFERENCES_ACTION, Reply, preferences_model, preferences_on_change, reload_configuration,
    tray_model,
};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::preferences::remote::PreferencesService;
mod tick;
mod working_set;
use tick::TickState;
use working_set::WorkingSetSurface;
#[cfg(test)]
pub(crate) use working_set::assert_card_cancel;

/// The outcome of one poll, as the failure streak counts it.
///
/// A tick whose inventory read failed still applies its events and returns
/// `Ok`, but it observed nothing. Counted as a success it would reset the
/// streak every time, and a backend that never delivers an inventory would
/// never end the controller; so it counts as the failed poll it is. A
/// reconciliation that failed on its own keeps its own error.
fn poll_outcome<T>(
    result: Result<T, AppError>,
    inventory_failure: Option<AppError>,
) -> Result<T, AppError> {
    match (result, inventory_failure) {
        (Ok(_), Some(error)) => Err(error),
        (result, _) => result,
    }
}

/// Ends the controller after a terminal streak of backend failures.
///
/// The windows get their decorations and original frames back through the
/// same path as a termination signal ([`stop_controller`]), which also tells
/// the service manager; the error is returned so the run still fails.
pub fn stop_after_backend_failure(
    session: &mut App,
    notifier: &DaemonNotifier,
    localizer: &Localizer,
    error: AppError,
) -> AppError {
    stop_controller(session, notifier, localizer);
    error
}

/// Everything the poll loop reads or mutates, prepared by `wiring`.
pub(crate) struct PollContext {
    /// The controller session, shared with the GTK callbacks.
    pub(crate) session: Rc<RefCell<App>>,
    /// Desktop notifications for feedback and announcements.
    pub(crate) app_notifier: Rc<RefCell<Notifier>>,
    /// The live HUD, whose time on screen follows the running configuration.
    pub(crate) hud: Rc<RefCell<Option<tessera_ui::Hud>>>,
    /// The GApplication that quits, or activates preferences.
    pub(crate) application: ApplicationHandle,
    /// Set when the loop must re-execute the binary after quitting.
    pub(crate) relaunch_flag: Rc<Cell<bool>>,
    /// The backend error that ended the loop, reported after `run` returns.
    pub(crate) terminal_backend_error: Rc<RefCell<Option<AppError>>>,
    /// The language in force for rendered messages.
    pub(crate) active_locale: Rc<Cell<&'static str>>,
    /// Read the current environment whenever the loop resolves a language.
    pub(crate) locale_env: fn() -> tessera_i18n::LocaleEnv,
    /// Daemon signals, already installed by the caller.
    pub(crate) signals: SignalSource,
    /// Systemd-style lifecycle notifications.
    pub(crate) notifier: DaemonNotifier,
    /// The gate that lets the service declare readiness exactly once.
    pub(crate) readiness: Rc<ReadinessGate>,
    /// Tray activations queued from the ksni service thread.
    pub(crate) tray_requests: Receiver<TrayAction>,
    /// The wake-up handle the MCP listener needs; without one the listener
    /// cannot start and the wake channel's error is what gets reported.
    pub(crate) mcp_waker: Result<crate::platform::LoopWaker, super::wakeup::WakeUnavailable>,
    /// The control port, open since the controller claimed its name.
    pub(crate) control: crate::platform::ControlPort,
    /// Woken by the tray and signal threads after they queued an input.
    pub(crate) wakes: Option<crate::platform::WakeReceiver>,
    /// Pushes a fresh tray menu to the running tray item, when one exists.
    pub(crate) mirror_tray: Box<dyn FnMut(TrayIcon, Tree)>,
    /// Shows or hides the tray item when the hide-menu-bar-icon preference changed.
    pub(crate) reconcile_tray: Box<dyn FnMut()>,
    /// Feedback the startup inputs produced, shown on the first tick.
    pub(crate) startup_feedback: Vec<HudNotice>,
    /// Whether a service manager starts the controller again when it fails.
    pub(crate) supervised: bool,
}

/// Applies a reload request to the running session.
///
/// A reload replaces the configuration of a controller that keeps running. The
/// service manager gets `RELOADING=1` first and `READY=1` again once the
/// reload ended, applied or refused: sd_notify(3) requires a service that sent
/// `RELOADING=1` to send `READY=1` when it completed, and until then the unit
/// stays in the reloading state. A service that never declared readiness
/// (`readiness`) is still starting and has none to give back; the first
/// `READY=1` stays the startup's.
///
/// A configuration file that cannot be read leaves the running configuration
/// in place. A changed language is put in force ([`reload_configuration`];
/// `env` reads one variable of the language chain), and the diagnostics of the
/// new file speak it. An applied reload also runs
/// [`tessera_ui::PREFERENCES_RELOADED_ACTION`] on `application` when the provider
/// registered it, so an open preferences window shows the new configuration. Returns
/// the feedback the reload produced.
pub fn apply_reload(
    session: &Rc<RefCell<App>>,
    application: Option<&ApplicationHandle>,
    notifier: &DaemonNotifier,
    readiness: &ReadinessGate,
    localizer: &Localizer,
    links: &tessera_i18n::LocaleEnv,
) -> Vec<HudNotice> {
    if let Err(error) = notifier.reloading() {
        report(localizer, &error);
    }
    let handled = reload_configuration(session, links);
    if readiness.is_declared()
        && let Err(error) = notifier.ready()
    {
        report(localizer, &error);
    }
    match handled.result {
        Ok(Reply::Reloaded(diagnostics)) => {
            let localizer = Localizer::with_locale(session.borrow().localizer().locale());
            for diagnostic in &diagnostics {
                report_diagnostic(&localizer, diagnostic);
            }
            // An open preferences window shows the configuration it was built from.
            if let Some(application) = application {
                rebuild_open_preferences(application);
            }
        }
        Ok(
            Reply::Applied
            | Reply::Started { .. }
            | Reply::Ticked { .. }
            | Reply::Announce(_)
            | Reply::OpenPage(_)
            | Reply::AskIntegrationInstall
            | Reply::OpenPermissions
            | Reply::ConfirmResetLayouts
            | Reply::CopyReport(_)
            | Reply::Quit
            | Reply::PickRunning
            | Reply::PickEnded(_),
        ) => {}
        // A bad file keeps the running configuration.
        Err(error) => report(localizer, &error),
    }
    handled.feedback
}

/// Runs [`tessera_ui::PREFERENCES_RELOADED_ACTION`] when the provider registered it: an
/// open preferences window is rebuilt from a fresh snapshot, on its page.
fn rebuild_open_preferences(application: &ApplicationHandle) {
    if application
        .actions()
        .has_action(tessera_ui::PREFERENCES_RELOADED_ACTION)
    {
        application
            .actions()
            .activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
    }
}

/// Tells an open preferences window what the last tick changed under it, in the refresh
/// `tessera-ui` answers for the changes.
fn follow_session_changes(session: &RefCell<App>, application: &ApplicationHandle) -> bool {
    let changes = session.borrow_mut().take_preferences_changes();
    match tessera_ui::preferences_refresh(changes) {
        tessera_ui::PreferencesRefresh::None => false,
        tessera_ui::PreferencesRefresh::Reread => {
            notify_open_preferences_session_changed(application);
            true
        }
        tessera_ui::PreferencesRefresh::Rebuild => {
            rebuild_open_preferences(application);
            true
        }
    }
}

/// Runs [`tessera_ui::SESSION_CHANGED_ACTION`] when the provider registered it: an open
/// preferences window reads the session again, without a rebuild. A provider without it
/// reads the session again only through its reload, so it is reloaded instead.
fn notify_open_preferences_session_changed(application: &ApplicationHandle) {
    if application
        .actions()
        .has_action(tessera_ui::SESSION_CHANGED_ACTION)
    {
        application
            .actions()
            .activate_action(tessera_ui::SESSION_CHANGED_ACTION);
    } else {
        rebuild_open_preferences(application);
    }
}

/// Rebuilds the poll loop's `localizer` when the language in force is no
/// longer `locale`. The Localizer reads its catalogs from disk, so it is not
/// rebuilt otherwise.
fn follow_active_locale(
    active: &Cell<&'static str>,
    locale: &mut &'static str,
    localizer: &mut Localizer,
) {
    if active.get() != *locale {
        *locale = active.get();
        *localizer = Localizer::with_locale(locale);
    }
}

/// Stops the controller: the one way out, for a termination signal and for
/// the tray's Quit alike.
///
/// Windows go back to their decorations and their original frames before the
/// session, and with it the window manager connection, is released
/// ([`Input::Shutdown`]); the service manager is told afterwards. A failure
/// is reported and never stops the others, so the caller quits whatever
/// happened.
pub fn stop_controller(session: &mut App, notifier: &DaemonNotifier, localizer: &Localizer) {
    let shutdown = session.shut_down_for_exit();
    // The unsynced save is the one warning the shutdown reports nowhere else,
    // so it is reported here with its code.
    if let Some(warning) = &shutdown.unsynced {
        report(localizer, warning);
    }
    if let Err(error) = shutdown.result {
        report(localizer, &error);
    }
    if let Err(error) = notifier.stopping() {
        report(localizer, &error);
    }
}

/// Installs the controller ticks on the GTK main context.
///
/// The first tick runs after [`tessera_core::timing::POLL_INTERVAL`]; the tray model is snapshotted
/// here so the first comparison matches the state the tray was built from.
pub(crate) fn install(context: PollContext) {
    let PollContext {
        session,
        app_notifier,
        hud,
        application,
        relaunch_flag,
        terminal_backend_error,
        active_locale,
        locale_env,
        signals,
        notifier,
        readiness,
        tray_requests,
        mcp_waker,
        control,
        wakes,
        mirror_tray,
        reconcile_tray,
        startup_feedback,
        supervised,
    } = context;
    let last_tray_model = tray_model(&session.borrow());
    // Backend events and inventory reconciliation run on the UI main loop, before tray
    // actions. Backends must bound synchronous IPC and back off unresponsive peers;
    // a non-blocking event drain alone does not keep the main runloop responsive.
    // The Localizer reads its catalogs from disk, so it is built once and
    // rebuilt only when the active locale changes.
    let localizer_locale = active_locale.get();
    let localizer = Localizer::with_locale(localizer_locale);
    let timer_runtime = application.clone();
    // The loop sleeps on the backend's descriptor (a handle on Windows), a
    // duplicate the runtime owns, and wakes at the session's nearest
    // deadline. A copy that cannot be made keeps the fixed poll.
    // `wake_fd` exists wherever the backend contract has a descriptor: Unix
    // and Windows, the only targets the controller builds for.
    let wake_fd = super::wakeup::duplicate_wake_fd(&session.borrow(), &localizer);
    let follow_backend = super::wakeup::follow_backend(
        Rc::clone(&session),
        Localizer::with_locale(localizer_locale),
    );
    // A change of the facts the follower reads wakes the loop, whose tick follows again.
    let profiles = session
        .borrow()
        .extensions()
        .context_profiles(mcp_waker.clone());
    session.borrow_mut().install_context_profiles(profiles);
    let deadline_session = Rc::clone(&session);
    let pending_mcp = Rc::new(RefCell::new(PendingOps::default()));
    let deadline_pending = Rc::clone(&pending_mcp);
    let next_deadline = move || {
        [
            deadline_session.borrow().next_deadline(),
            deadline_pending.borrow().next_deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    };
    let prefs_service = PreferencesService::new(
        {
            let session = Rc::clone(&session);
            Rc::new(move || preferences_model(&session.borrow()))
        },
        Rc::new(preferences_on_change(
            Rc::clone(&session),
            Rc::clone(&hud),
            Rc::clone(&app_notifier),
            Rc::clone(&active_locale),
            locale_env(),
        )),
    );
    let mcp = session
        .borrow()
        .extensions()
        .mcp_listener(mcp_waker.clone());
    let mut state = TickState {
        redraw_tray: false,
        working_set: WorkingSetSurface::new(mcp_waker.clone().ok()),
        panel: Default::default(),
        session,
        app_notifier,
        application,
        relaunch_flag,
        terminal_backend_error,
        active_locale,
        locale_env,
        signals,
        notifier,
        readiness,
        tray_requests,
        control,
        prefs_service,
        mcp,
        pending_mcp,
        tray_mirror: mirror_tray,
        reconcile_tray,
        startup_feedback,
        supervised,
        last_tray_model,
        autostart_checked: Instant::now(),
        backend_failures: FailureStreak::new(BACKEND_FAILURE_LIMIT),
        shell_failures: Default::default(),
        hud,
        localizer_locale,
        localizer,
    };
    let tick = move || state.tick().is_continue();
    // `drive` only warns while it installs, before the tick owns the localizer.
    super::wakeup::drive(
        &timer_runtime,
        wake_fd,
        wakes,
        tick,
        next_deadline,
        follow_backend,
        &Localizer::with_locale(localizer_locale),
    );
}

/// Shows `section` in the preferences window that runs in its own process, or presents the window
/// when none is connected. Without a section an open window keeps its page.
fn show_page(
    control: &crate::platform::ControlPort,
    application: &ApplicationHandle,
    section: Option<SectionId>,
) {
    tracing::debug!(page = section.map(SectionId::id), "preferences requested");
    if !control.activate_preferences(section) {
        open_page(application, section);
    }
}

fn show_integration_install(
    control: &crate::platform::ControlPort,
    application: &ApplicationHandle,
) {
    let actions = application.actions();
    let local = actions.has_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION);
    if !control.activate_integration_install(!local) {
        if local {
            actions.activate_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION);
        } else {
            actions.activate_action(PREFERENCES_ACTION);
        }
    }
}

/// Presents the preferences window, on `section` when one is named. A provider without per-page
/// actions opens its window on the page its snapshot names.
fn open_page(application: &ApplicationHandle, section: Option<SectionId>) {
    let actions = application.actions();
    let page_action = section
        .map(preferences_page_action)
        .filter(|action| actions.has_action(action));
    actions.activate_action(page_action.as_deref().unwrap_or(PREFERENCES_ACTION));
}

/// Asks the user to confirm "Reset layouts". A provider without the prompt
/// action (GTK, Qt) opens the About page, whose button asks the same question.
fn confirm_reset_layouts(application: &ApplicationHandle) {
    if application
        .actions()
        .has_action(tessera_ui::RESET_LAYOUTS_ACTION)
    {
        application
            .actions()
            .activate_action(tessera_ui::RESET_LAYOUTS_ACTION);
    } else {
        open_page(application, Some(SectionId::About));
    }
}

/// Puts the tray's report on the clipboard and shows how the copy ended once
/// the provider knows: a clipboard that can lose the text later (Wayland)
/// confirms only after it saw the text survive.
fn copy_report(
    application: &ApplicationHandle,
    report: &str,
    locale: &'static str,
    notifier: &Rc<RefCell<Notifier>>,
) {
    let notifier = Rc::clone(notifier);
    application.copy_to_clipboard(report, move |result| {
        let localizer = Localizer::with_locale(locale);
        let feedback = copy_feedback(result, &localizer);
        show_feedback(&notifier.borrow(), &localizer, vec![feedback]);
    });
}

/// The line the user reads for the outcome of a tray copy.
fn copy_feedback(
    result: Result<(), tessera_ui::UiRuntimeFailure>,
    localizer: &Localizer,
) -> HudNotice {
    match result {
        Ok(()) => HudNotice::told(Level::Info, localizer.text("ui-debug-copy-confirmed")),
        Err(failure) => HudNotice::runtime_failed(&failure, localizer),
    }
}

#[cfg(test)]
mod backend_failure_tests {
    use super::*;
    use crate::wiring::terminal_backend_result;

    fn lost_inventory() -> AppError {
        AppError::backend_runtime("inventory lost")
    }

    #[test]
    fn ticks_without_an_inventory_reach_the_terminal_streak() {
        // The backend answers every tick but never delivers an inventory:
        // each tick succeeds on its own, yet none observes the session.
        let mut streak = FailureStreak::new(BACKEND_FAILURE_LIMIT);
        for _ in 1..BACKEND_FAILURE_LIMIT {
            let outcome = poll_outcome(Ok(true), Some(lost_inventory()));
            assert_eq!(outcome, Err(lost_inventory()));
            assert!(!streak.record_failure());
        }
        assert!(streak.record_failure());
    }

    #[test]
    fn a_failed_reconciliation_keeps_its_own_error() {
        let own = AppError::backend_runtime("connection lost");
        assert_eq!(
            poll_outcome::<bool>(Err(own.clone()), Some(lost_inventory())),
            Err(own)
        );
    }

    #[test]
    fn terminal_backend_error_produces_non_success_result() {
        let error = AppError::backend_runtime("connection lost");
        let result = terminal_backend_result(Some(error.clone()));
        assert_eq!(result.unwrap_err(), error);
    }
}

#[cfg(test)]
mod copy_report_tests {
    use super::*;
    use crate::wiring::session_helpers::RecordingAdapter;
    use tessera_settings::NotificationStyle;
    use tessera_ui::hud::HudNotice;
    use tessera_ui::{NotificationError, NotificationStrategy, UiRuntimeFailure};

    /// Records what the notifier shows.
    struct Shown(Rc<RefCell<Vec<String>>>);

    impl NotificationStrategy for Shown {
        fn try_deliver(&self, _: &str, content: &HudNotice) -> Result<(), NotificationError> {
            self.0.borrow_mut().push(content.text.clone());
            Ok(())
        }
    }

    /// What the user is shown after the tray's copy ended with `outcome`.
    fn shown_after(outcome: Result<(), UiRuntimeFailure>) -> Vec<String> {
        let shown = Rc::new(RefCell::new(Vec::new()));
        let notifier = Rc::new(RefCell::new(Notifier::with_strategies(
            NotificationStyle::System,
            Rc::new(Shown(Rc::clone(&shown))),
            Rc::new(Shown(Rc::clone(&shown))),
        )));
        let application = ApplicationHandle::from_runtime_with_clipboard(
            RecordingAdapter::with_clipboard(outcome),
        );
        copy_report(&application, "report", "en", &notifier);
        shown.take()
    }

    #[test]
    fn a_copy_the_provider_confirms_is_reported_as_copied() {
        assert_eq!(
            shown_after(Ok(())),
            [Localizer::with_locale("en").text("ui-debug-copy-confirmed")]
        );
    }

    #[test]
    fn a_copy_the_provider_could_not_keep_shows_the_failure_not_the_confirmation() {
        let failure = tessera_ui::ClipboardFailure::Refused
            .failure("the compositor did not keep the copied text");
        let localizer = Localizer::with_locale("en");
        let shown = shown_after(Err(failure.clone()));
        assert_eq!(shown, [failure.text(&localizer)]);
        assert_ne!(shown[0], localizer.text("ui-debug-copy-confirmed"));
        assert!(
            shown[0].contains("the compositor did not keep the copied text"),
            "{shown:?}"
        );
    }
}

#[cfg(test)]
mod tests;
