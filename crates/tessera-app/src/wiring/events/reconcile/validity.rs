// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether the session may still act on its last snapshot, read from the event stream.

use super::super::*;

impl App {
    /// Settles the session's validity from the events of one drain.
    ///
    /// `SessionInvalidated` puts the session in `ResyncRequired`: the previous
    /// snapshot stops being current state, so nothing is dispatched from it.
    /// `SnapshotReady` releases the session again, and only after a complete,
    /// validated snapshot of the current epoch.
    pub(super) fn apply_session_validity(&mut self, events: &[BackendEvent]) {
        for event in events {
            match event {
                BackendEvent::SessionInvalidated { reason, .. } => {
                    let change = self
                        .translator
                        .translate_invalidation(&format!("{reason:?}"));
                    self.state.observe(change);
                    tracing::warn!("{}", self.localizer.text(LOG_EVENTS_SESSION_INVALIDATED));
                    match reason {
                        SessionInvalidation::PermissionRevoked => {
                            tracing::warn!(
                                "{}",
                                self.localizer.text(LOG_EVENTS_PERMISSION_REVOKED)
                            );
                            // One notice per transition: the user sees tiling stop.
                            self.feedback.push(HudNotice::new(
                                HudMessage::PermissionRevoked,
                                &self.localizer,
                            ));
                            self.reopen_backend();
                        }
                        SessionInvalidation::PermissionGranted => {
                            tracing::info!(
                                "{}",
                                self.localizer.text(LOG_EVENTS_PERMISSION_GRANTED)
                            );
                            if !self.first_question {
                                self.feedback.push(HudNotice::new(
                                    HudMessage::PermissionGranted,
                                    &self.localizer,
                                ));
                            }
                            self.reopen_backend();
                        }
                        // The integration's grabs went with its session.
                        SessionInvalidation::SessionRestarted
                        | SessionInvalidation::IntegrationLost => {
                            self.shortcuts.pending = false;
                            self.shortcuts.registration = None;
                            self.shortcuts.release_due = false;
                            self.shortcuts.disconnected = true;
                        }
                        SessionInvalidation::EventLoss => {}
                    }
                }
                BackendEvent::SnapshotReady { .. } => {
                    self.state.validity.validate();
                    // A configuration projected while the integration was gone left tiling off.
                    self.tile_as_the_backend_allows();
                    if std::mem::take(&mut self.shortcuts.disconnected) && self.shortcuts.wanted {
                        match self.register_shortcuts() {
                            Ok(collisions) => {
                                crate::runtime::hud_controller::report_shortcut_collisions(
                                    &self.localizer,
                                    &collisions,
                                )
                            }
                            Err(error) => {
                                crate::runtime::hud_controller::report(&self.localizer, &error);
                            }
                        }
                    }
                }
                BackendEvent::WindowAppeared(_)
                | BackendEvent::WindowDisappeared(_)
                | BackendEvent::WindowFrameChanged { .. }
                | BackendEvent::WindowStateChanged { .. }
                | BackendEvent::WindowMetadataChanged(_)
                | BackendEvent::PointerEntered(_)
                | BackendEvent::WindowDragged { .. }
                | BackendEvent::WindowDropped { .. }
                | BackendEvent::WindowResizedByMouse { .. }
                | BackendEvent::GeometryReconciled(_)
                | BackendEvent::WindowClicked(_)
                | BackendEvent::ActiveWindowChanged(_)
                | BackendEvent::WorkspaceChanged(_)
                | BackendEvent::OutputsChanged
                | BackendEvent::KeyboardLayoutChanged
                | BackendEvent::ShortcutTriggered(_)
                | BackendEvent::WindowPicked { .. }
                | BackendEvent::PickCancelled
                | BackendEvent::CapabilitiesChanged => {}
            }
        }
    }
}
