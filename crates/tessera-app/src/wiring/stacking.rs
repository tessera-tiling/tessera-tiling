// SPDX-License-Identifier: GPL-3.0-or-later
//! Keeps the HUD above the windows of other applications on a toolkit that cannot do it with a
//! window flag (GTK 4).
//!
//! `tessera-ui` declares the stacking of each surface; the provider names its window and calls
//! [`WindowStacking`]. `Above` goes through the session's backend and only the state the
//! backend reads back counts as applied; `Normal` never reaches the backend. The X11 detail
//! stays in the backend crate. A session whose backend lacks the operation, or a surface the
//! backend cannot name (a Wayland window), is reported once in the log and leaves the window
//! stacking like any other.

use super::*;
use std::cell::Cell;
use tessera_backend::OperationResult;
use tessera_ui::stacking::{BackgroundOutcome, StackingOutcome, WindowBackground, WindowStacking};

impl App {
    /// Whether the backend has the operation that keeps a window above the others.
    pub fn supports_window_above(&self) -> bool {
        self.backend.window_above().is_ok()
    }

    /// Asks the backend to keep `window` above the others and reports what it read back.
    pub fn keep_window_above(&self, window: WindowId) -> StackingOutcome {
        match self
            .backend
            .window_above()
            .and_then(|facet| facet.keep_window_above(window))
        {
            Ok(OperationResult::Applied { .. }) => StackingOutcome::Applied,
            Ok(OperationResult::Unsupported { .. })
            | Err(BackendError::UnsupportedOperation { .. }) => StackingOutcome::Unsupported,
            Ok(_) | Err(_) => StackingOutcome::Unconfirmed,
        }
    }
}

/// The [`WindowStacking`] the composition root hands the provider: the session's backend.
pub struct SessionStacking {
    session: Rc<RefCell<App>>,
    active_locale: Rc<Cell<&'static str>>,
    warned: Cell<bool>,
}

impl SessionStacking {
    pub fn new(session: Rc<RefCell<App>>, active_locale: Rc<Cell<&'static str>>) -> Self {
        Self {
            session,
            active_locale,
            warned: Cell::new(false),
        }
    }
}

impl WindowStacking for SessionStacking {
    fn supports_above(&self) -> bool {
        // A session held by a caller cannot be asked now; the request itself answers `Unconfirmed`.
        self.session
            .try_borrow()
            .map_or(true, |session| session.supports_window_above())
    }

    fn prepare_no_focus(&self, window: WindowId) {
        // Best effort while the session is available. The post-map request
        // refreshes the hints in case the toolkit rewrote them during the map.
        if let Ok(session) = self.session.try_borrow()
            && let Ok(facet) = session.backend.window_above()
            && let Err(error) = facet.prepare_no_focus(window)
        {
            tracing::debug!(?error, "could not prepare HUD focus hints");
        }
    }

    fn keep_above(&self, window: Option<WindowId>) -> StackingOutcome {
        let outcome = match window {
            None => StackingOutcome::Unsupported,
            // The window is shown from a callback that may hold the session: it stays where
            // the manager put it, and the next map asks again.
            Some(id) => self
                .session
                .try_borrow()
                .map_or(StackingOutcome::Unconfirmed, |session| {
                    session.keep_window_above(id)
                }),
        };
        // Once per process: the answer does not change while the session runs.
        if outcome == StackingOutcome::Unsupported && !self.warned.replace(true) {
            let text = Localizer::with_locale(self.active_locale.get())
                .text("log-warning-hud-above-unsupported");
            tracing::warn!("{text}");
        }
        outcome
    }
}

impl App {
    /// Asks the backend to fill `window` with `rgb` before its first paint. The backend answers
    /// `Applied` only when it can read the colour back; X11 cannot, and answers `Partial`.
    pub fn set_opaque_background(&self, window: WindowId, rgb: [u8; 3]) -> BackgroundOutcome {
        match self
            .backend
            .window_background()
            .and_then(|facet| facet.set_opaque_background(window, rgb))
        {
            Ok(OperationResult::Applied { .. }) => BackgroundOutcome::Applied,
            Ok(OperationResult::Partial {
                detail: tessera_backend::DiagnosticCode::IncompleteObservation,
                ..
            }) => BackgroundOutcome::Unobserved,
            Ok(OperationResult::Unsupported { .. })
            | Err(BackendError::UnsupportedOperation { .. }) => BackgroundOutcome::Unsupported,
            Ok(_) | Err(_) => BackgroundOutcome::Failed,
        }
    }
}

impl WindowBackground for SessionStacking {
    fn set_background_image(
        &self,
        window: WindowId,
        width: u16,
        height: u16,
        pixels: &[u8],
    ) -> BackgroundOutcome {
        let Ok(session) = self.session.try_borrow() else {
            return BackgroundOutcome::Failed;
        };
        match session
            .backend
            .window_background()
            .and_then(|facet| facet.set_background_image(window, width, height, pixels))
        {
            Ok(OperationResult::Applied { .. }) => BackgroundOutcome::Applied,
            Ok(OperationResult::Partial {
                detail: tessera_backend::DiagnosticCode::IncompleteObservation,
                ..
            }) => BackgroundOutcome::Unobserved,
            Ok(OperationResult::Unsupported { .. })
            | Err(BackendError::UnsupportedOperation { .. }) => BackgroundOutcome::Unsupported,
            Ok(_) | Err(_) => BackgroundOutcome::Failed,
        }
    }

    fn set_opaque_background(&self, window: Option<WindowId>, rgb: [u8; 3]) -> BackgroundOutcome {
        match window {
            None => BackgroundOutcome::Unsupported,
            // As for the stacking request: a HUD shown while the session is borrowed keeps the
            // toolkit's own first frame.
            Some(id) => self
                .session
                .try_borrow()
                .map_or(BackgroundOutcome::Failed, |session| {
                    session.set_opaque_background(id, rgb)
                }),
        }
    }
}
