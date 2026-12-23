// SPDX-License-Identifier: GPL-3.0-or-later
//! Controller startup: GApplication claim, session load, and the poll loop.

use super::language::install_language_listener;
use super::tray::{start_tray_loop, tray_mirror, tray_visibility};
use super::*;
use crate::runtime::hud_controller::{announce, report, report_language_override, show_feedback};
use tessera_ui::{HudNotificationStrategy, UiChoice, UiFallback, UiProviderId};

const RELAUNCH_CURRENT_EXE: tessera_i18n::Message =
    tessera_i18n::ids::ERROR_APP_RELAUNCH_CURRENT_EXE;
const LOG_STARTUP_FIRST_LAYOUT_PASS_FAILED: &str = "log-warning-startup-first-layout-pass-failed";

/// Application action a remote autostart activates on the live controller so
/// it re-runs backend selection (a session that started degraded may now
/// serve tiling) instead of the duplicate exiting without tiling.
pub const REOPEN_BACKEND_ACTION: &str = "reopen-backend";

fn recovery_feedback(
    session: &App,
    open_preferences: bool,
    restarted: bool,
) -> Vec<tessera_ui::hud::HudNotice> {
    let mut startup_feedback = Vec::new();
    let localizer = session.localizer();
    if restarted {
        startup_feedback.push(
            localizer
                .text(if session.state().policy.tiling_enabled {
                    "ui-config-resumed"
                } else {
                    "ui-config-restarted"
                })
                .into(),
        );
    }
    if !open_preferences && let Some(fault) = &session.store.fault {
        startup_feedback.push(fault.notice(localizer));
    }
    startup_feedback
}

pub(crate) fn terminal_backend_result(error: Option<AppError>) -> Result<(), AppError> {
    error.map_or(Ok(()), Err)
}

/// Starts the controller: one selected UI application and one backend session.
///
/// `tessera` (menu launch) and `tessera --autostart` take the same path: the
/// session is opened, the stable `GApplication` id is registered, and that
/// registration arbitrates the instance. The first process becomes the
/// controller; any later one only forwards its activation to it and exits, so
/// two controllers never tile the same session.
///
/// It takes an already-parsed [`crate::StartupMode`], its command-line
/// configuration overrides, and the UI provider `main` selected
/// ([`crate::platform::select_ui`]); `main` parses the full command line
/// first so headless subcommands never reach a toolkit.
///
/// The selection is logged in the user's language: the provider in use, and
/// the reasons when it is not the first choice. The application name is
/// claimed afterwards, on the selected provider only.
pub fn run_mode(
    mode: crate::StartupMode,
    overrides: &ConfigOverrides,
    selection: UiSelection,
) -> Result<(), AppError> {
    let startup = StartupConfig::load(crate::platform::dirs()?.config_file()?, overrides)?;
    run_mode_with_config(mode, selection, startup, crate::Extensions::none())
}

pub(crate) fn run_mode_with_config(
    mode: crate::StartupMode,
    selection: UiSelection,
    startup: StartupConfig,
    extensions: crate::Extensions,
) -> Result<(), AppError> {
    let localizer = crate::resolve_locale_from_env().localizer();
    let (in_use, fallback) =
        ui_provider_messages(&localizer, selection.id, selection.fallback.as_ref());
    match fallback {
        Some(fallback) => tracing::warn!(
            code = %message_ids::UI_PROVIDER_FALLBACK,
            provider = %selection.id,
            "{fallback}"
        ),
        None => tracing::info!(code = %message_ids::UI_PROVIDER, "{in_use}"),
    }
    let choice = UiChoice {
        id: selection.id,
        fallback: selection.fallback,
    };
    run_mode_with_ui_config(mode, choice, selection.application, startup, extensions)
}

/// Runs the controller on an already opened UI application.
///
/// Tiling and the session do not depend on the toolkit: [`run_mode`] passes
/// the application of the selected provider, and a test may pass a fake.
pub fn run_mode_with_ui(
    mode: crate::StartupMode,
    overrides: &ConfigOverrides,
    ui: UiChoice,
    application: ApplicationHandle,
) -> Result<(), AppError> {
    let startup = StartupConfig::load(crate::platform::dirs()?.config_file()?, overrides)?;
    run_mode_with_ui_config(mode, ui, application, startup, crate::Extensions::none())
}

fn wait_without_window(mode: crate::StartupMode, wait: impl FnOnce()) {
    if !mode.presents_preferences_on_start() {
        wait();
    }
}

pub(crate) fn run_mode_with_ui_config(
    mode: crate::StartupMode,
    ui: UiChoice,
    application: ApplicationHandle,
    startup_config: StartupConfig,
    extensions: crate::Extensions,
) -> Result<(), AppError> {
    let choice = crate::resolve_locale_from_env();
    let localizer = choice.localizer();
    report_language_override(&localizer, &choice);

    let open_preferences = mode.presents_preferences_on_start();
    if let crate::StartupMode::PreferencesWindow(page) = mode {
        // The preferences-only process is a client of the running controller: it takes no
        // claim (so no second launch redirects it) and opens no backend session of its own.
        let runtime_dir = crate::platform::dirs()?
            .runtime_dir()
            .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
        return preferences_window::run(&application, runtime_dir, &extensions, page);
    }
    if !crate::platform::claim_single_instance(open_preferences)? {
        // The running instance was told; a duplicate that opens nothing exits quietly.
        if open_preferences {
            println!("{}", localizer.text(message_ids::REOPEN_FORWARDED));
        }
        return Ok(());
    }
    if claim_application(&application, mode)? {
        return Ok(());
    }
    // Serves native integration endpoints (e.g. KWin script D-Bus) before the backend
    // is selected, so the script can say Hello and the probe sees the session. The language
    // handle follows the switches from here on, so a refusal after the configuration is
    // applied speaks the configured language.
    let language = crate::ProcessLanguage::default();
    language.follow_switches();
    crate::platform::serve_integrations(&language)?;
    // Open before the start waits for the window manager, so a command is answered meanwhile. After
    // the endpoints: a second Tessera that is refused there must not take the port of the first.
    let channel = crate::platform::wake_channel();
    let control = crate::platform::ControlPort::start(match &channel {
        Ok((waker, _)) => Ok(waker.clone()),
        Err(error) => Err(error.clone()),
    });
    if let Some(chord) = App::harmless_shortcut(startup_config.config()) {
        crate::platform::wake_integrations(chord);
    }
    wait_without_window(mode, crate::platform::wait_for_integrations);

    // Capture the launch path while this executable still exists. After a
    // package update or rebuild, /proc/self/exe may name a deleted inode. A relaunch
    // starts the executable `relaunch_target` names (on Windows the GUI one).
    let executable = std::env::current_exe()
        .map(crate::platform::relaunch_target)
        // io::Error has no Tessera variant to map; its text is the technical detail.
        .map_err(|error| AppError::with_detail(RELAUNCH_CURRENT_EXE, error.to_string()))?;

    let loaded = load_session(&choice, &localizer, mode, ui, startup_config, extensions)?;
    let localizer = loaded.localizer;
    let locale = localizer.locale();
    let mut startup_feedback = loaded.startup_feedback;
    let mut session = loaded.session;
    if !open_preferences {
        session.wait_for_welcome_at_login();
    }
    startup_feedback.extend(recovery_feedback(
        &session,
        open_preferences,
        crate::platform::restarted_after_loss(),
    ));
    let initial_style = session
        .config()
        .preferences()
        .map_or(NotificationStyle::System, |p| p.notification_style);
    let session = Rc::new(RefCell::new(session));

    // The language in force, shared by every closure that renders text. Starts
    // as the startup choice; `app.set-language` replaces it at runtime.
    let active_locale = Rc::new(std::cell::Cell::new(locale));
    let hud: Rc<RefCell<Option<Hud>>> = Rc::new(RefCell::new(None));
    // The tray the root alone can reach is offered before the provider creates its own.
    if let Some(backend) = crate::platform::tray_backend() {
        application.tray().set_tray_backend(backend);
    }

    // Tray menu activations and daemon signals arrive on their own threads,
    // so they are queued and executed on the GTK thread by the poll loop
    // below; queuing one wakes the loop. Without a wake channel they wait for
    // the loop's next scheduled tick.
    let tray_loop = start_tray_loop(&application, &session, locale, channel);

    let app_notifier = Rc::new(RefCell::new(Notifier::with_strategies(
        initial_style,
        system_notifier(&application, session.borrow().drawn(), &tray_loop),
        Rc::new(
            HudNotificationStrategy::new(Rc::clone(&hud), App::hud_area_source(&session))
                .with_callback(tray_loop.on_tray_action.clone())
                .with_placer({
                    let session = Rc::clone(&session);
                    // A HUD shown while the session is borrowed stays where the toolkit put it.
                    move |window| {
                        if let Ok(session) = session.try_borrow() {
                            session.place_hud(window);
                        }
                    }
                })
                .with_unplaced({
                    let active_locale = Rc::clone(&active_locale);
                    let warned = std::cell::Cell::new(false);
                    // Once per process: the answer does not change while the session runs.
                    move || {
                        if !warned.replace(true) {
                            let text = Localizer::with_locale(active_locale.get())
                                .text("log-warning-hud-placement-unsupported");
                            tracing::warn!("{text}");
                        }
                    }
                }),
        ),
    )));
    let on_change = preferences_on_change(
        Rc::clone(&session),
        Rc::clone(&hud),
        Rc::clone(&app_notifier),
        Rc::clone(&active_locale),
        crate::platform::locale_env(),
    );

    configure_preferences(
        &application,
        &session,
        &app_notifier,
        &active_locale,
        on_change,
    );

    *hud.borrow_mut() = Some(Hud::for_application(
        &application,
        super::language::configured_hud_timeout(&session),
        std::sync::Arc::new(tessera_i18n::Localizer::with_locale(
            session.borrow().localizer().locale(),
        )),
        session.borrow().drawn(),
    ));

    install_language_listener(&session, &hud, &active_locale, &application, &app_notifier);

    // Keeps the controller alive without a window; released before any relaunch.
    let hold = application.lifecycle().hold();

    // The MCP listener needs the wake channel; its absence is fixed for the
    // session, so it is decided once here and reported when `mcp-enabled`
    // asks for the listener (the backend registry already served the session,
    // or `App::load` would have aborted startup).
    let mcp_waker = tray_loop.waker.clone().ok_or_else(|| {
        tray_loop
            .wake_error
            .clone()
            .unwrap_or(crate::runtime::wakeup::WakeUnavailable::Missing)
    });
    let signals = match tray_loop.waker {
        Some(waker) => SignalSource::install_waking(move || waker.wake())?,
        None => SignalSource::install()?,
    };
    let relaunch_flag = Rc::new(std::cell::Cell::new(false));
    let terminal_backend_error = Rc::new(RefCell::new(None));
    let notifier = DaemonNotifier::default();
    // The gate owns the readiness declaration: it is emitted once, and only
    // after a layout pass succeeded.
    let readiness = Rc::new(poller::ReadinessGate::new());

    first_pass(&session, &localizer, &mut startup_feedback);

    // Backend events, daemon signals, tray requests, and quit/relaunch are
    // handled by the periodic poll on the GTK main context (see `poller`).
    let mirror_tray = tray_mirror(&tray_loop.handle, &active_locale, &session);
    let reconcile_tray = tray_visibility(
        &application,
        &session,
        &tray_loop.handle,
        &active_locale,
        tray_loop.on_tray_action.clone(),
    );
    poller::install(poller::PollContext {
        session: Rc::clone(&session),
        app_notifier: Rc::clone(&app_notifier),
        hud: Rc::clone(&hud),
        application: application.clone(),
        relaunch_flag: Rc::clone(&relaunch_flag),
        terminal_backend_error: Rc::clone(&terminal_backend_error),
        active_locale: Rc::clone(&active_locale),
        signals,
        notifier,
        readiness: Rc::clone(&readiness),
        tray_requests: tray_loop.requests,
        mcp_waker,
        control,
        wakes: tray_loop.wakes,
        mirror_tray: Box::new(mirror_tray),
        reconcile_tray: Box::new(reconcile_tray),
        startup_feedback,
        supervised: crate::platform::supervised(),
    });

    // The app-specific `--preferences` and `--autostart` arguments were already
    // parsed above; do not pass them through to GApplication's option parser.
    let extensions = session.borrow().extensions().clone();
    let exit_code = extensions.serve(|| application.lifecycle().run(&["tessera"]))?;

    // Withdraw the tray icon before exit or relaunch so the panel never keeps
    // a stale item; this covers shutdown signals, tray Quit, and relaunch.
    if let Some(handle) = tray_loop.handle.borrow_mut().take()
        && let Err(error) = handle.shutdown()
    {
        super::tray::report_tray_failure(&error, &Localizer::with_locale(active_locale.get()));
    }

    // Before a relaunch too: the replaced process answers no call.
    crate::platform::leave_integrations();

    if exit_code != 0 {
        return Err(AppError::with_detail(
            message_ids::GTK,
            exit_code.to_string(),
        ));
    }

    terminal_backend_result(terminal_backend_error.borrow_mut().take())?;

    if relaunch_flag.get() {
        // exec() skips destructors, so the hold, application and tray are released explicitly.
        drop(hold);
        drop(application);
        return crate::platform::relaunch_marked(&executable, session.borrow().stopped());
    }

    Ok(())
}

struct LoadedSession {
    session: App,
    localizer: Localizer,
    startup_feedback: Vec<HudNotice>,
}

pub(super) mod first_start;
mod preferences_window;
mod ui_bridge;
use ui_bridge::ui_provider_messages;
pub use ui_bridge::{preferences_on_change, reload_configuration};
mod steps;
#[cfg(test)]
mod tests;
pub use steps::{claim_application, configure_preferences, install_reopen_action};
use steps::{first_pass, load_session};

fn system_notifier(
    application: &ApplicationHandle,
    drawn: tessera_ui::toolkit::drawn::DrawnValues,
    tray: &super::tray::TrayLoop,
) -> Rc<dyn tessera_ui::NotificationStrategy> {
    application
        .tray()
        .create_notifier(drawn, tray.on_tray_action.clone())
}
