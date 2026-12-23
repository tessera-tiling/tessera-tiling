// SPDX-License-Identifier: GPL-3.0-or-later
//! The steps of a startup: the environment, the session, the application claim, the
//! preferences and the first pass.

use tessera_core::rules::application_id_matches;
use tessera_ui::UiChoice;

use crate::runtime::hud_controller::{report, report_diagnostic, report_shortcut_collisions};

use super::super::*;
use super::ui_bridge::expose_command_actions;
use super::{LOG_STARTUP_FIRST_LAYOUT_PASS_FAILED, LoadedSession, REOPEN_BACKEND_ACTION};

/// The host facts the session starts with: the platform's autostart state, the
/// operation trace the harness requested and the UI it runs on. The one place
/// that reads them.
fn startup_env(ui: UiChoice, extensions: crate::Extensions) -> Result<StartupEnv, AppError> {
    use tessera_ui::autostart::{AutostartError, AutostartState};
    // Read before the configuration: the environment is the only language source.
    let locale = crate::resolve_locale_from_env().locale;
    let autostart = match crate::platform::autostart_provider(locale) {
        Ok(provider) => super::first_run_autostart::with_first_run_default(
            provider.as_ref(),
            &crate::platform::dirs()?.config_file()?,
            locale,
        ),
        Err(error) => AutostartState::Unavailable {
            reason: AutostartError::IoFailure(error.to_string()),
        },
    };
    let operation_trace =
        crate::platform::operation_trace_request().map(|(dir, name)| OperationTraceSpec {
            dir,
            name: name.unwrap_or_else(|| "session".into()),
        });
    let environment = crate::platform::SessionEnvironment::from_process();
    // `select_ui` already refused an unknown OS; the design cannot be guessed past it.
    let platform = crate::platform::host_platform()
        .ok_or_else(|| AppError::ui(&tessera_ui::UiError::NoProviderCompiled))?;
    let design = tessera_ui::Design::of(
        platform,
        ui.id,
        environment
            .desktop
            .as_deref()
            .and_then(tessera_ui::Desktop::named_by),
    );
    Ok(StartupEnv {
        releases: (!crate::platform::in_flatpak_sandbox()).then(|| {
            std::sync::Arc::new(crate::platform::releases::read) as super::super::ReleaseReader
        }),
        update_state: crate::platform::dirs()?.update_state(),
        autostart,
        host: HostServices {
            autostart: crate::platform::autostart_provider,
            opener: crate::platform::opener(),
            open_notification_settings: crate::platform::open_notification_settings,
        },
        operation_trace,
        platform: Some(platform),
        ui: UiBinding {
            toolkit: crate::platform::ui_registry().toolkit(ui.id),
            design,
            choice: Some(ui),
            integration: crate::platform::integration_for(environment.backend_facts()),
            environment,
            native_session: crate::platform::native_session_kind(),
            permission_pane: crate::platform::permission_pane(),
        },
        sync_state: crate::platform::dirs()
            .ok()
            .and_then(|dirs| dirs.sync_state_dir().ok()),
        monitor_arrangements: crate::platform::dirs()?.monitor_arrangements(),
        first_frames: crate::platform::dirs()?.first_frames(),
        sessions_dir: crate::platform::dirs()?.sessions_dir().ok(),
        launcher: extensions.session_launcher(),
        extensions,
    })
}

/// Loads configuration before the UI and pins the session language for both.
pub(super) fn load_session(
    choice: &tessera_i18n::LocaleChoice,
    startup_localizer: &Localizer,
    mode: crate::StartupMode,
    ui: UiChoice,
    startup_config: StartupConfig,
    extensions: crate::Extensions,
) -> Result<LoadedSession, AppError> {
    // Only the window that was asked for may open without a reachable window manager (so
    // the reader can install the GNOME Shell extension); the controller still refuses.
    let env = startup_env(ui, extensions)?;
    let (mut session, diagnostics) = App::load_from_startup_config(
        startup_config,
        choice.locale,
        &crate::platform::backend_registry()?,
        mode.presents_preferences_on_start(),
        env,
    )?;
    let (localizer, Handled { result, feedback }) =
        apply_configured_language(&mut session, &crate::platform::locale_env());
    if let Err(error) = result {
        report(startup_localizer, &error);
    }
    for diagnostic in &diagnostics {
        report_diagnostic(&localizer, diagnostic);
    }
    Ok(LoadedSession {
        session,
        localizer,
        startup_feedback: feedback,
    })
}

/// Claims the single controller instance before opening its backend session.
/// Returns `true` when this process is remote and should exit after forwarding
/// its activation request.
pub fn claim_application(
    application: &ApplicationHandle,
    mode: crate::StartupMode,
) -> Result<bool, AppError> {
    if !application_id_matches(
        application.lifecycle().application_id().as_deref(),
        crate::APPLICATION_ID,
    ) {
        return Err(AppError::with_detail(
            message_ids::APPLICATION_ID,
            application
                .lifecycle()
                .application_id()
                .map_or_else(|| "none".to_owned(), |id| id.to_string()),
        ));
    }
    let suppress_next_activation = std::cell::Cell::new(!mode.presents_preferences_on_start());
    let activation_application = application.clone();
    application.lifecycle().connect_activate(Rc::new(move || {
        if !suppress_next_activation.replace(false) {
            activation_application
                .actions()
                .activate_action(PREFERENCES_ACTION);
        }
    }));
    if crate::platform::relaunched() {
        // Allow the broker time to complete releasing the previous process's bus name.
        std::thread::sleep(tessera_core::timing::RELAUNCH_SETTLE);
    }
    application
        .lifecycle()
        .register()
        .map_err(|error| AppError::ui_runtime(message_ids::GTK, &error))?;
    if application.lifecycle().is_remote() {
        if mode.presents_preferences_on_start() {
            application.lifecycle().activate();
        } else {
            // An autostart duplicate never tiles: the live instance may have
            // started on a degraded session, so it is asked to select its
            // backend again rather than the duplicate exiting silently.
            application.actions().activate_action(REOPEN_BACKEND_ACTION);
        }
    }
    Ok(application.lifecycle().is_remote())
}

/// Installs the preference model and command actions on the application.
pub fn configure_preferences(
    application: &ApplicationHandle,
    session: &Rc<RefCell<App>>,
    app_notifier: &Rc<RefCell<Notifier>>,
    active_locale: &Rc<std::cell::Cell<&'static str>>,
    on_change: impl Fn(tessera_ui::PreferencesChange) -> Result<(), ChangeFailure> + 'static,
) {
    let model = preferences_model(&session.borrow());
    let snapshot_session = Rc::clone(session);
    let windows_session = Rc::clone(session);
    let click_picker = super::pick::click_picker(session, application, active_locale, app_notifier);
    let stacking = Rc::new(super::SessionStacking::new(
        Rc::clone(session),
        Rc::clone(active_locale),
    ));
    let preferences = application.preferences();
    preferences.set_opener(crate::platform::opener());
    preferences.set_sections(session.borrow().extensions().section_pages().to_vec());
    application.hud().set_hud_background(stacking.clone());
    application.hud().set_window_stacking(stacking);
    application.configure_preferences(
        model,
        move || preferences_model(&snapshot_session.borrow()),
        // Read when a rule editor's picker opens. No preference asks for
        // redaction here: the list shows the user's own windows to the user,
        // and is not part of a pasted report.
        move || open_windows_model(&windows_session.borrow(), false),
        click_picker,
        on_change,
    );
    expose_command_actions(application, session, app_notifier, active_locale);
    install_reopen_action(application, session);
}

/// Registers the action a remote autostart activates: the live session
/// selects its backend again only when it is degraded.
pub fn install_reopen_action(application: &ApplicationHandle, session: &Rc<RefCell<App>>) {
    let session = Rc::clone(session);
    application.actions().add_action(
        REOPEN_BACKEND_ACTION,
        Rc::new(move || {
            session.borrow_mut().reopen_backend_if_degraded();
        }),
    );
}

/// The first layout pass.
///
/// It does not declare readiness: systemd reads `READY=1` as the end of the
/// startup sequence, and until the poll loop runs nothing drains the
/// backend's events, so a pointer drag made right after `READY=1` would be
/// read in one batch, after its button was released. The poll loop declares
/// readiness on its first successful reconciliation (`poller::TickState`). The
/// backend observed the outputs while the session was loaded, so the start
/// registers the shortcuts and identifies the built-in display first.
pub(super) fn first_pass(
    session: &Rc<RefCell<App>>,
    localizer: &Localizer,
    startup_feedback: &mut Vec<HudNotice>,
) {
    let start = session.borrow_mut().handle(Input::Start);
    startup_feedback.extend(start.feedback);
    match start.result {
        Ok(Reply::Started { shortcuts }) => match shortcuts {
            Ok(collisions) => report_shortcut_collisions(localizer, &collisions),
            Err(error) => report(localizer, &error),
        },
        Ok(_) => {}
        Err(error) => {
            report(localizer, &error);
            let text = localizer.text(LOG_STARTUP_FIRST_LAYOUT_PASS_FAILED);
            tracing::warn!(%error, "{text}");
        }
    }
}
