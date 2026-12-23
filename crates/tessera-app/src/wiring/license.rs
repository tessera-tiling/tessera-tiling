// SPDX-License-Identifier: GPL-3.0-or-later
//! The Pro access of the session: the licence port of the build resolves it,
//! and this module puts it in force.

use std::rc::Rc;

use crate::extensions::FeatureGate;
use tessera_i18n::ids;
use tessera_ui::preferences::SessionChange;

use super::App;
use crate::error::AppError;
use crate::extensions::{Feature, LicenseChange, LicenseHost, LicensePort, LicenseState};
use crate::runtime::hud_controller::report;
use crate::wiring::frame_conciliation::trace::RelayoutCause;

impl LicenseHost for App {
    fn access(&self) -> &LicenseState {
        &self.access
    }

    fn reload_license(&mut self) {
        App::reload_license(self);
    }

    fn report(&self, error: &AppError) {
        report(&self.localizer, error);
    }

    fn text(&self, error: &AppError) -> String {
        error.render(&self.localizer)
    }
}

impl App {
    /// The access the licence port resolved; only that port reads it.
    pub fn license_access(&self) -> &LicenseState {
        &self.access
    }

    /// Whether the session may use `feature`, as the licence decides.
    pub fn feature_gate(&self, feature: Feature) -> FeatureGate {
        self.extensions.license.gate(&self.access, feature)
    }

    /// The licence port of this build.
    fn license(&self) -> Rc<dyn LicensePort> {
        Rc::clone(&self.extensions.license)
    }

    /// What the licence reports about the session's access; `None` without a licence.
    pub fn license_report(&self) -> Option<serde_json::Value> {
        self.extensions.license.report(&self.access)
    }

    /// Replaces the resolved access, for fixtures that need Pro without a key.
    pub fn with_feature_access(&mut self, access: LicenseState) {
        self.apply_feature_access(access);
    }

    /// Verifies `text` and starts its activation; the access tells how it ends.
    pub fn activate_license(&mut self, text: &str) -> Result<(), AppError> {
        self.change_license(LicenseChange::Activate(text))
    }

    /// Starts the release of this installation's seat; the access tells how it ends.
    pub fn deactivate_seat(&mut self) -> Result<(), AppError> {
        self.change_license(LicenseChange::Deactivate)
    }

    /// Deletes a licence that verifies and resolves the access again.
    pub fn remove_license(&mut self) -> Result<(), AppError> {
        self.change_license(LicenseChange::Remove)
    }

    fn change_license(&mut self, change: LicenseChange<'_>) -> Result<(), AppError> {
        let changed = self.license().change(self.platform, change);
        if !matches!(change, LicenseChange::Remove) || changed.is_ok() {
            self.reload_license();
        }
        changed
    }

    /// Reads the licence again and applies the access it gives.
    pub fn reload_license(&mut self) {
        let license = self.license();
        match license.access(self.platform) {
            Ok(access) => {
                self.apply_feature_access(access);
                license.plan();
            }
            Err(error) => LicenseHost::report(self, &error),
        }
    }

    /// One poll of the licence; the input loop calls it.
    pub(super) fn follow_seat(&mut self) {
        let license = self.license();
        let now = self.clock.now();
        license.follow(now, self);
    }

    /// When the licence next needs a poll.
    pub(super) fn seat_deadline(&self) -> Option<std::time::Instant> {
        self.extensions
            .license
            .deadline(self.clock.now(), &self.access)
    }

    /// Refuses `feature` unless the session may use it, as the licence decides.
    pub(crate) fn require(&self, feature: Feature) -> Result<(), AppError> {
        self.extensions.license.require(&self.access, feature)
    }

    /// Tells the core whether a custom layout arranges the outputs that name one.
    pub(super) fn project_custom_layout_access(&mut self) {
        let allowed = self.require(Feature::CUSTOM_LAYOUTS).is_ok();
        self.state
            .update_policy(|policy| policy.custom_layouts = allowed);
    }

    /// Puts `access` in force. Losing custom layouts suspends a custom choice:
    /// the slot keeps it, the windows go back to the native layout and nothing
    /// is evaluated. Regaining them resumes it, or clears it with a notice when
    /// its script is gone. A change of context-profile access follows the profiles again:
    /// losing it leaves the active profile, regaining it resumes the selection.
    fn apply_feature_access(&mut self, access: LicenseState) {
        let before = self.license().granted(&self.access);
        let after = self.license().granted(&access);
        // A lease can already refuse a layout while the last snapshot still grants it.
        let ran = before.shows(Some(Feature::CUSTOM_LAYOUTS))
            && self.require(Feature::CUSTOM_LAYOUTS).is_ok();
        if self.access != access {
            self.record_preferences_change(SessionChange::Values);
        }
        self.access = access;
        self.project_custom_layout_access();
        if before != Default::default() && after == Default::default() {
            self.push_feedback(self.localizer.text(ids::UI_PRO_ENDED));
            self.window_sessions.card = false;
        }
        if before.shows(Some(Feature::WINDOW_SESSIONS))
            != self.require(Feature::WINDOW_SESSIONS).is_ok()
            && self.shortcuts.registration.is_some()
        {
            if let Err(error) = self.register_shortcuts() {
                report(&self.localizer, &error);
            }
        }
        type Transition = fn(&mut App, bool, bool);
        const TRANSITIONS: &[(Feature, Transition)] = &[
            (Feature::WINDOW_SESSIONS, |app, had, _| {
                if had {
                    app.cancel_restore();
                }
            }),
            (Feature::CONTEXT_PROFILES, |app, _, _| {
                if let Err(error) = app.follow_profiles() {
                    report(&app.localizer, &error);
                }
            }),
            (Feature::CUSTOM_LAYOUTS, App::update_layout_access),
        ];
        for &(feature, apply) in TRANSITIONS {
            let had = before.shows(Some(feature));
            let has = after.shows(Some(feature));
            if had != has || (feature == Feature::CUSTOM_LAYOUTS && ran != has) {
                apply(self, had, ran);
            }
        }
    }

    fn update_layout_access(&mut self, had_custom_layouts: bool, ran_custom_layouts: bool) {
        let has_custom_layouts = self.require(Feature::CUSTOM_LAYOUTS).is_ok();
        if has_custom_layouts != had_custom_layouts || has_custom_layouts != ran_custom_layouts {
            self.check_custom_layouts();
            self.record_preferences_change(tessera_ui::preferences::SessionChange::Values);
        }
        if self.state.custom_layout_keys().is_empty() {
            if had_custom_layouts && !has_custom_layouts {
                self.layouts.clear_pending();
            }
            return;
        }
        let retiled = match (had_custom_layouts, has_custom_layouts) {
            (true, false) => {
                // An evaluation already sent must not land custom geometry after the lock.
                self.layouts.clear_pending();
                self.retile_all(RelayoutCause::CustomLayout)
            }
            (_, true) if !ran_custom_layouts => {
                self.resume_custom_layouts();
                self.retile_all(RelayoutCause::CustomLayout)
            }
            _ => Ok(()),
        };
        if let Err(error) = retiled {
            report(&self.localizer, &error);
        }
    }
}

#[cfg(test)]
mod tests {
    use tessera_ui::preferences::SessionChange;

    use crate::extensions::uniform_state;
    use crate::wiring::session_helpers::session_with_config;

    /// The answer of a licence server arrives with the access, long after the change that
    /// asked: an open preferences window reads the session again.
    #[test]
    fn a_new_access_tells_an_open_preferences_window_and_the_same_one_does_not() {
        let (_dir, mut session) = session_with_config("");
        session.take_preferences_changes();
        let access = uniform_state(crate::extensions::FeatureGate::Available);
        for told in [true, false] {
            session.with_feature_access(access.clone());
            assert_eq!(
                session
                    .take_preferences_changes()
                    .contains(SessionChange::Values),
                told
            );
        }
    }
}
