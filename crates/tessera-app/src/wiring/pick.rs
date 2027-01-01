// SPDX-License-Identifier: GPL-3.0-or-later
//! The pick by click of the rule editors: the session starts
//! it through the backend's picker facet and follows it through the events
//! the backend reports.

use super::*;
use crate::runtime::hud_controller::show_feedback;
use tessera_backend::{BackendOperation, UnsupportedReason};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_core::ops::PICK_POLL_INTERVAL;
use tessera_ui::preferences::{ClickPickOutcome, OpenWindowRow, PickStartError, WindowPicker};
const LOG_PICK_CANCEL_FAILED: &str = "log-warning-pick-cancel-failed";

/// Where a pick by click stands.
///
/// `Idle → Picking` when the facet accepts an [`Input::BeginPick`];
/// `Picking → Picked(window) | Cancelled` on the backend's `WindowPicked` or
/// `PickCancelled`; a finished state goes back to `Idle` once
/// [`Input::TakePick`] hands it out. An event that arrives while
/// no pick runs changes nothing.
///
/// State is represented as an enum; the transitions are the
/// `match`es below, with no trait objects.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PickState {
    #[default]
    Idle,
    Picking,
    Picked(WindowId),
    Cancelled,
}

impl PickState {
    /// The state after the backend reported `event`.
    fn after(self, event: &BackendEvent) -> Self {
        match (self, event) {
            (Self::Picking, BackendEvent::WindowPicked { window }) => Self::Picked(*window),
            (Self::Picking, BackendEvent::PickCancelled) => Self::Cancelled,
            (state, _) => state,
        }
    }

    fn is_finished(self) -> bool {
        matches!(self, Self::Picked(_) | Self::Cancelled)
    }
}

impl App {
    /// Starts a pick by click.
    ///
    /// The facet is reached through the session's protection Proxy, so a
    /// backend without it refuses with an unsupported error and the state
    /// stays as it was. A start while a pick runs changes nothing.
    pub(super) fn begin_pick(&mut self) -> Result<(), AppError> {
        if self.pick == PickState::Picking {
            return Ok(());
        }
        self.backend
            .picker()
            .map_err(|error| Self::picker_error(&error, &self.backend, &self.localizer))?
            .begin_pick()
            .map_err(|error| {
                AppError::backend_operation_with_detail(
                    &error,
                    super::placement::open_windows::backend_error_text(&error, &self.localizer),
                )
            })?;
        self.pick = PickState::Picking;
        Ok(())
    }

    /// Asks the backend to end the running pick. The state moves when the
    /// backend reports the cancellation, as it does for Escape.
    pub(super) fn cancel_pick(&mut self) -> Result<(), AppError> {
        if self.pick != PickState::Picking {
            return Ok(());
        }
        self.backend
            .picker()
            .map_err(|error| Self::picker_error(&error, &self.backend, &self.localizer))?
            .cancel_pick()
            .map_err(|error| {
                AppError::backend_operation_with_detail(
                    &error,
                    super::placement::open_windows::backend_error_text(&error, &self.localizer),
                )
            })
    }

    /// Keeps missing-facet refusals distinct from runtime failures.
    ///
    /// The session's proxy words an absent facet as `NotImplemented`; the
    /// probe's reason for the pick says when a permission is what is missing.
    fn picker_error(
        error: &BackendError,
        backend: &BackendSession,
        localizer: &Localizer,
    ) -> AppError {
        let permission_gated = backend
            .capabilities()
            .unavailable_reason(BackendOperation::WindowPick)
            == Some(&UnsupportedReason::PermissionRequired);
        match error {
            BackendError::UnsupportedOperation { reason, .. }
                if *reason == UnsupportedReason::PermissionRequired || permission_gated =>
            {
                let error = BackendError::PermissionRequired {
                    operation: BackendOperation::WindowPick,
                };
                AppError::backend_operation_with_detail(
                    &error,
                    super::placement::open_windows::backend_error_text(&error, localizer),
                )
            }
            BackendError::UnsupportedOperation { .. } => AppError::with_detail(
                AppError::operation_diagnostic_message_id(error.code()),
                localizer.text(message_ids::BACKEND_UNSUPPORTED_PICKER),
            ),
            other => AppError::backend_operation_with_detail(
                other,
                super::placement::open_windows::backend_error_text(other, localizer),
            ),
        }
    }

    /// Where the pick by click stands.
    pub fn pick_state(&self) -> PickState {
        self.pick
    }

    /// Hands out a finished pick once and goes back to [`PickState::Idle`];
    /// `None` while no pick finished.
    fn take_finished_pick(&mut self) -> Option<PickState> {
        if !self.pick.is_finished() {
            return None;
        }
        Some(std::mem::take(&mut self.pick))
    }

    /// Where the pick stands for the rule editors: still running, or ended
    /// with the outcome they receive, which is handed out once. The outcome
    /// speaks the session's language.
    pub(super) fn take_pick(&mut self) -> Reply {
        match self.take_finished_pick() {
            Some(finished) => Reply::PickEnded(self.click_pick_outcome(finished, &self.localizer)),
            None if self.pick == PickState::Picking => Reply::PickRunning,
            // Nothing runs and nothing ended: no editor keeps waiting.
            None => Reply::PickEnded(ClickPickOutcome::Cancelled),
        }
    }

    /// Follows the pick through the events of one drain.
    pub(super) fn track_pick(&mut self, events: &[BackendEvent]) {
        for event in events {
            self.pick = self.pick.after(event);
        }
    }
}

/// What a pick by click waits with in the rule editors.
type PickDone = Box<dyn FnOnce(ClickPickOutcome)>;

/// The rule editors' pick by click over the session.
///
/// Every editor that starts a pick while one runs waits for the same one, so
/// no button is left waiting for a result another editor took. The session is
/// reached only through [`App::handle`] ([`Input::BeginPick`],
/// [`Input::TakePick`], [`Input::CancelPick`]), and the feedback each input
/// leaves goes to the HUD.
///
/// The session's [`PickState`] seen through
/// tessera-ui's [`WindowPicker`].
struct SessionPicker {
    session: Rc<RefCell<App>>,
    application: ApplicationHandle,
    active_locale: Rc<std::cell::Cell<&'static str>>,
    notifier: Rc<RefCell<Notifier>>,
    waiting: Rc<RefCell<Vec<PickDone>>>,
}

impl WindowPicker for SessionPicker {
    /// Sends [`Input::CancelPick`]; the waiting editors then receive the
    /// cancellation through the running check, once the backend reports it.
    /// The poll loop may hold the session, so a busy session is asked again
    /// on the next check.
    fn cancel(&self) {
        let session = Rc::clone(&self.session);
        let notifier = Rc::clone(&self.notifier);
        let active_locale = Rc::clone(&self.active_locale);
        let send = move || {
            let Ok(mut session) = session.try_borrow_mut() else {
                return true;
            };
            let Handled { result, feedback } = session.handle(Input::CancelPick);
            let localizer = Localizer::with_locale(active_locale.get());
            drop(session);
            show_feedback(&notifier.borrow(), &localizer, feedback);
            if let Err(error) = result {
                let text = localizer.text(LOG_PICK_CANCEL_FAILED);
                tracing::warn!(%error, "{text}");
            }
            false
        };
        if send() {
            self.application
                .timers()
                .every(PICK_POLL_INTERVAL, Box::new(send));
        }
    }

    fn begin(&self, done: PickDone) -> Result<(), PickStartError> {
        let localizer = Localizer::with_locale(self.active_locale.get());
        let Handled { result, feedback } = self.session.borrow_mut().handle(Input::BeginPick);
        show_feedback(&self.notifier.borrow(), &localizer, feedback);
        // A refusal that waits on the Accessibility permission says so, as the
        // other permission-gated refusals do.
        result.map_err(|error| match error.permission_notice(&localizer) {
            Some(message) => PickStartError::NeedsPermission(message),
            None => PickStartError::Failed(error.render(&localizer)),
        })?;
        let first = self.waiting.borrow().is_empty();
        self.waiting.borrow_mut().push(done);
        if !first {
            return Ok(());
        }

        let session = Rc::clone(&self.session);
        let notifier = Rc::clone(&self.notifier);
        let waiting = Rc::clone(&self.waiting);
        let active_locale = Rc::clone(&self.active_locale);
        self.application.timers().every(
            PICK_POLL_INTERVAL,
            Box::new(move || {
                // The poll loop may hold the session; the next check comes soon.
                let Ok(mut session) = session.try_borrow_mut() else {
                    return true;
                };
                let Handled { result, feedback } = session.handle(Input::TakePick);
                drop(session);
                show_feedback(
                    &notifier.borrow(),
                    &Localizer::with_locale(active_locale.get()),
                    feedback,
                );
                let outcome = match result {
                    Ok(Reply::PickRunning) => return true,
                    Ok(Reply::PickEnded(outcome)) => outcome,
                    // `TakePick` answers only the two above; every other reply, and
                    // an error, ends the wait instead of leaving the editors
                    // waiting. Listed so a new reply must be placed here.
                    Ok(
                        Reply::Applied
                        | Reply::Started { .. }
                        | Reply::Ticked { .. }
                        | Reply::Reloaded(_)
                        | Reply::Announce(_)
                        | Reply::OpenPage(_)
                        | Reply::AskIntegrationInstall
                        | Reply::OpenPermissions
                        | Reply::ConfirmResetLayouts
                        | Reply::CopyReport(_)
                        | Reply::Quit,
                    )
                    | Err(_) => ClickPickOutcome::Cancelled,
                };
                for done in waiting.take() {
                    done(outcome.clone());
                }
                false
            }),
        );
        Ok(())
    }
}

impl App {
    /// What the rule editors receive for a finished pick.
    ///
    /// The application id is the `WM_CLASS` class, or the instance when the
    /// client publishes no class, as in the open-window list.
    pub fn click_pick_outcome(
        &self,
        finished: PickState,
        localizer: &Localizer,
    ) -> ClickPickOutcome {
        let PickState::Picked(window) = finished else {
            return ClickPickOutcome::Cancelled;
        };
        // A click on Tessera's own window (the Preferences the pick started
        // from) names no rule target, like a click on the desktop.
        if self.is_tessera_window(window) {
            return ClickPickOutcome::Cancelled;
        }
        match self.backend.window_metadata(window) {
            Ok(metadata) => {
                let metadata = metadata.unwrap_or_default();
                let known = self.state.window(window);
                // What the session observed names the window best; a window it
                // has not yet read a class for takes the backend's metadata.
                let observed = known
                    .map(|known| known.observed.identity.application_identity())
                    .filter(|identity| *identity != tessera_core::ApplicationIdentity::default());
                let identity = observed.unwrap_or_else(|| {
                    super::placement::open_windows::metadata_identity(&metadata, &self.backend)
                });
                let app = if metadata.class.is_empty() {
                    metadata.instance.clone()
                } else {
                    metadata.class
                };
                if app.is_empty() {
                    return ClickPickOutcome::Failed(localizer.text("ui-click-pick-unnamed"));
                }
                ClickPickOutcome::Picked(Box::new(OpenWindowRow {
                    // What the session observed of the picked window: its
                    // identity, size, names and title.
                    identity,
                    app_name: known.and_then(|known| {
                        known
                            .observed
                            .identity
                            .app_names
                            .first()
                            .map(|name| name.to_string())
                    }),
                    size: known.map(Window::client_size),
                    app,
                    instance: metadata.instance,
                    title: (!metadata.title.is_empty()).then_some(metadata.title),
                    placement: None,
                    workspace: None,
                }))
            }
            Err(error) => ClickPickOutcome::Failed(
                super::placement::open_windows::backend_error_text(&error, localizer),
            ),
        }
    }
}

impl App {
    /// Whether the picked `window` is one of Tessera's own
    /// ([`super::placement::open_windows::is_tessera_window`]), read through the
    /// inspection facet, the source of its pid. Without that facet, or when
    /// the read fails, the window is taken for another application's.
    fn is_tessera_window(&self, window: WindowId) -> bool {
        let Ok(inspection) = self.backend.inspection() else {
            return false;
        };
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Redacted,
                },
                &self.store.config.rule_set(),
            )
            .unwrap_or_default()
            .iter()
            .any(|info| {
                info.id == window.raw() && super::placement::open_windows::is_tessera_window(info)
            })
    }
}

/// The pick by click the preferences window offers, or `None` when the
/// backend has no picker facet and the editors do not offer it.
pub fn click_picker(
    session: &Rc<RefCell<App>>,
    application: &ApplicationHandle,
    active_locale: &Rc<std::cell::Cell<&'static str>>,
    notifier: &Rc<RefCell<Notifier>>,
) -> Option<Rc<dyn WindowPicker>> {
    // A backend that gates the pick on a permission is offered too: the facet
    // is asked at each `begin`, so a grant given while running is seen.
    let offered = {
        let session = session.borrow();
        session.backend.picker().is_ok()
            || matches!(
                session
                    .backend
                    .capabilities()
                    .unavailable_reason(BackendOperation::WindowPick),
                Some(UnsupportedReason::PermissionRequired)
            )
    };
    if !offered {
        return None;
    }
    Some(Rc::new(SessionPicker {
        session: Rc::clone(session),
        application: application.clone(),
        active_locale: Rc::clone(active_locale),
        notifier: Rc::clone(notifier),
        waiting: Rc::new(RefCell::new(Vec::new())),
    }))
}
