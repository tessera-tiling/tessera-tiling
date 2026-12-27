// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening the backend: choosing it at load, and reopening it after it failed.

use crate::runtime::hud_controller::{report, report_shortcut_collisions};
use crate::wiring::frame_conciliation::trace::RelayoutCause;

use super::super::*;
use super::LOG_BACKEND_REOPEN_FAILED;

impl App {
    /// Selects the backend session, degrading to diagnostic mode when the
    /// selected provider opens below the tiling minimum.
    pub(super) fn select_backend(
        registry: &BackendRegistry,
        localizer: &Localizer,
    ) -> Result<BackendSession, AppError> {
        match registry.select(None) {
            Ok(backend) => Ok(backend),
            Err(error) => registry
                .select_diagnostic()
                .or_else(|diagnostic| {
                    registry
                        .select_unreachable()
                        .inspect(|_| {
                            let text = AppError::backend_start_error(&error).render(localizer);
                            tracing::warn!("{text}");
                        })
                        .map_err(|_| diagnostic)
                })
                .map_err(|_| AppError::backend_start_error(&error)),
        }
    }

    /// The window manager `backend` observes, or the backend's own id when it cannot say.
    pub(super) fn window_manager_name(backend: &BackendSession) -> String {
        backend
            .inspection()
            .ok()
            .and_then(|inspection| inspection.environment().ok())
            .and_then(|observed| observed.window_manager)
            .unwrap_or_else(|| backend.id().as_str().to_owned())
    }

    /// Re-opens the backend after its permission changed (`PermissionRevoked`,
    /// `PermissionGranted`), so the capability report and the observation
    /// producers match the grant in force.
    ///
    /// The old session is dropped with its snapshot: a revoked session holds no
    /// stale state and a granted one starts from a fresh observation on the
    /// next tick. Tiling follows what the new session can do: off while an
    /// operation tiling needs is missing, back to the configured value once it
    /// is not. The new session holds no grab: a started controller registers
    /// its shortcuts on it again and reports the collisions, as at start. A
    /// session that cannot be re-opened keeps the old one, still invalidated,
    /// and reports it.
    pub(in crate::wiring) fn reopen_backend(&mut self) {
        if self.stopped() {
            return;
        }
        let selection = if self.backend.capabilities().operations().is_empty() {
            // Retain the observer and its retry interval while the peer is still refused.
            let Ok(backend) = self
                .backends
                .select(None)
                .or_else(|_| self.backends.select_diagnostic())
            else {
                return;
            };
            Ok(backend)
        } else {
            Self::select_backend(&self.backends, &self.localizer)
        };
        match selection {
            Ok(backend) => {
                self.frames.conciliator.reset_sent();
                self.frames.conciliator.renew_frames();
                self.window_manager = Self::window_manager_name(&backend);
                self.backend = backend;
                self.restore_workspace_numbers();
                self.state.validity.validate();
                self.backend_reopened = true;
                self.shortcuts.release_due = false;
                self.shortcuts.registration = None;
                // A new session never announces the snapshot that ends a disconnection, so its
                // hotkey facet answers instead.
                self.shortcuts.disconnected &= self.backend.hotkey_register().is_err();
                self.tile_as_the_backend_allows();
                self.frames.owe(RelayoutCause::BackendReopened);
                if self.shortcuts.wanted {
                    match self.register_shortcuts() {
                        Ok(collisions) => report_shortcut_collisions(&self.localizer, &collisions),
                        Err(error) => report(&self.localizer, &error),
                    }
                }
            }
            Err(error) => {
                tracing::warn!(%error, "{}", self.localizer.text(LOG_BACKEND_REOPEN_FAILED));
            }
        }
    }

    pub(in crate::wiring) fn may_tile(&self) -> bool {
        self.store.allow_arrangement().is_ok()
            && !self.first_question
            && self.missing_tiling_operations().is_empty()
    }

    /// Tiling follows the configured value where the backend can place windows, and is off
    /// where it cannot. The configured value holds the user's last choice: every switch of
    /// tiling writes it.
    pub(in crate::wiring) fn tile_as_the_backend_allows(&mut self) {
        let tiling_enabled = self.store.config.tiling_enabled && self.may_tile();
        self.state
            .update_policy(|policy| policy.tiling_enabled = tiling_enabled);
    }

    /// Re-runs backend selection for a remote autostart, only when the live
    /// session is degraded (an operation tiling needs is missing). A healthy
    /// session keeps its backend, shortcut grabs and layout untouched.
    pub(in crate::wiring) fn reopen_backend_if_degraded(&mut self) {
        if !self.missing_tiling_operations().is_empty() {
            self.reopen_backend();
        }
    }
}
