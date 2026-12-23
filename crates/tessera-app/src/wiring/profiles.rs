// SPDX-License-Identifier: GPL-3.0-or-later
//! Following the context profiles: the facts the session sees, the access that
//! allows them, and the one path that applies a switch. The follower that
//! answers which profile is in force is the build's [`ContextProfilePort`].

use crate::extensions::Feature;
use crate::extensions::FeatureGate;
use tessera_core::profiles::{ConnectedOutput, InvalidProfileName, ProfileName, ProfileRule};
use tessera_ui::hud::HudMessage;

use super::*;
use crate::extensions::{ContextProfilePort, ObservedContext};
use crate::runtime::hud_controller::report;

/// Why an explicit profile choice is refused.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ProfileChoiceError {
    #[error("error-profile-invalid: {0}")]
    InvalidName(#[from] InvalidProfileName),
    #[error("error-profile-not-found: {0}")]
    Unknown(String),
    #[error(transparent)]
    Apply(#[from] AppError),
}

impl ProfileChoiceError {
    /// The exit status an extension gave the refusal, if one did.
    pub(crate) fn exit_status(&self) -> Option<u8> {
        match self {
            Self::Apply(error) => error.exit_status(),
            Self::InvalidName(_) | Self::Unknown(_) => None,
        }
    }

    /// The catalog id of the refusal.
    pub(crate) fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::InvalidName(_) => crate::message_ids::PROFILE_INVALID,
            Self::Unknown(_) => crate::message_ids::PROFILE_NOT_FOUND,
            Self::Apply(error) => error.message_id(),
        }
    }
}

impl App {
    /// Replaces the context-profile follower; the next tick follows with it.
    pub fn install_context_profiles(&mut self, profiles: Box<dyn ContextProfilePort>) {
        self.profiles = profiles;
    }

    /// The active profile, `None` for the base configuration.
    pub fn active_profile(&self) -> Option<&ProfileName> {
        self.store.profile()
    }

    /// What the session observes for the conditions.
    fn observed_context(&self) -> ObservedContext {
        let connectors = self.translator.output_connectors();
        let outputs = self
            .translator
            .output_keys()
            .iter()
            .map(|(output, storage)| ConnectedOutput {
                names: storage
                    .names
                    .iter()
                    .chain(connectors.get(output))
                    .cloned()
                    .collect(),
                connector: connectors.get(output).cloned(),
            })
            .collect();
        let focused_app = self
            .state
            .active_window()
            .and_then(|window| self.state.window(window))
            .map(Window::application_identity)
            .filter(external_application);
        ObservedContext {
            outputs,
            focused_app,
        }
    }

    /// Asks the follower which profile is in force and applies its answer when
    /// the active profile changes. Without access to context profiles nothing
    /// is selected and the base configuration is in effect.
    pub(in crate::wiring) fn follow_profiles(&mut self) -> Result<(), AppError> {
        let now = self.monitor_now();
        let apply = self.monitors.applying || !self.monitors.held();
        if self.feature_gate(Feature::CONTEXT_PROFILES) != FeatureGate::Available {
            self.profiles.forget();
            if self.store.profile().is_some() {
                self.project_profile(None)?;
            }
            return Ok(());
        }
        let (profiles, _) = self.store.config.profiles();
        let rules: Vec<ProfileRule<'_>> = profiles
            .iter()
            .map(|profile| ProfileRule {
                name: &profile.name,
                priority: profile.priority,
                when: &profile.when,
            })
            .collect();
        let observed = self.observed_context();
        let active = self.profiles.follow(&rules, observed, now);
        if apply && active.as_ref() != self.store.profile() {
            self.apply_profile_change(active)?;
        }
        Ok(())
    }

    /// The valid profiles, the active one, the user's choice and why, as the
    /// control port reports them.
    pub(crate) fn profiles_report(&self) -> serde_json::Value {
        let (profiles, _) = self.store.config.profiles();
        let facts = self.profiles.facts(self.observed_context());
        let rules: Vec<_> = profiles
            .iter()
            .map(|p| ProfileRule {
                name: &p.name,
                priority: p.priority,
                when: &p.when,
            })
            .collect();
        let states = tessera_core::profiles::verdicts(&rules, &facts, self.active_profile());
        let profiles: Vec<_> = profiles
            .iter()
            .zip(states).map(|(profile,verdict)| {
                serde_json::json!({ "name": profile.name.as_str(), "priority": profile.priority,"verdict":verdict })
            })
            .collect();
        let explanation = self.profiles.explanation();
        let unknown: Vec<_> = explanation
            .into_iter()
            .flat_map(|explanation| &explanation.unknown)
            .map(|(fact, reason)| {
                serde_json::json!({ "fact": format!("{fact:?}"), "reason": format!("{reason:?}") })
            })
            .collect();
        serde_json::json!({
            "profiles": profiles, "facts": {"outputs":facts.outputs.is_known(),"focused-app":facts.focused_app.is_known(),"time":facts.local_time.is_known(),"network":facts.network.is_known()},
            "active": self.active_profile().map(ProfileName::as_str),
            "manual": self.profiles.manual().map(ProfileName::as_str),
            "reason": explanation.map(|explanation| format!("{:?}", explanation.reason)),
            "unknown": unknown,
            "access": match self.feature_gate(Feature::CONTEXT_PROFILES) {
                FeatureGate::Available => "available",
                FeatureGate::Locked => "locked",
                FeatureGate::Unsupported => "unsupported",
            },
        })
    }

    /// Sets the user's explicit choice, or clears it with `None`, and follows
    /// it at once. The choice wins until it is cleared. Refused without
    /// access to context profiles, and while the file that names them is broken.
    pub(crate) fn use_profile(&mut self, name: Option<&str>) -> Result<(), ProfileChoiceError> {
        self.store.refuse_while_broken()?;
        self.require(Feature::CONTEXT_PROFILES)?;
        let manual = name.map(ProfileName::parse).transpose()?;
        if let Some(name) = &manual {
            let (profiles, _) = self.store.config.profiles();
            if !profiles.iter().any(|profile| &profile.name == name) {
                return Err(ProfileChoiceError::Unknown(name.as_str().to_owned()));
            }
        }
        self.profiles.choose(manual);
        Ok(self.follow_profiles()?)
    }

    /// [`Self::use_profile`] for the windows: a refusal becomes the error they show.
    pub(crate) fn choose_profile(&mut self, name: Option<&str>) -> Result<(), AppError> {
        self.use_profile(name).map_err(|error| match error {
            ProfileChoiceError::Apply(error) => error,
            refused => AppError::with_detail(refused.message_id(), refused.to_string()),
        })
    }

    /// The profile the reader chose by hand, if any.
    pub(crate) fn manual_profile(&self) -> Option<&ProfileName> {
        self.profiles.manual()
    }

    /// Why the profile in force is in force, once the follower has decided.
    pub(crate) fn profile_explanation(&self) -> Option<&tessera_core::profiles::Explanation> {
        self.profiles.explanation()
    }

    /// Makes `profile` the active one: the configuration in effect is the
    /// file's with the profile and the overrides on top, projected once,
    /// tiled once and announced once.
    pub(in crate::wiring) fn apply_profile_change(
        &mut self,
        profile: Option<ProfileName>,
    ) -> Result<(), AppError> {
        self.project_profile(profile)?;
        let name = self.store.profile().map(|name| name.as_str().to_owned());
        self.push_feedback(HudNotice::new(
            HudMessage::ProfileSwitched(name.as_deref()),
            &self.localizer,
        ));
        Ok(())
    }
    fn project_profile(&mut self, profile: Option<ProfileName>) -> Result<(), AppError> {
        // Rebuilding from the file drops unsaved changes, so they are written first.
        self.flush_scheduled_save(true);
        self.store.set_profile(profile);
        // What the user chose over the profile before counts only until this switch.
        self.monitors.profile_choices.clear();
        self.state.end_profile_layouts();
        self.project(ProjectionCause::ProfileSwitch)?;
        Ok(())
    }
}

fn profile_focus(
    applications: impl IntoIterator<Item = tessera_core::ApplicationIdentity>,
) -> Option<tessera_core::ApplicationIdentity> {
    applications.into_iter().find(external_application)
}

fn external_application(app: &tessera_core::ApplicationIdentity) -> bool {
    !app.is_empty()
        && !tessera_core::IdentityField::ALL
            .iter()
            .filter_map(|f| app.get_field(*f))
            .any(|s| {
                matches!(
                    s.to_ascii_lowercase().as_str(),
                    "tessera"
                        | "tessera.exe"
                        | "tessera-gui"
                        | "tessera-gui.exe"
                        | "app.tesseratiling.tessera"
                        | "app.tesseratiling.smoke"
                )
            })
}

impl App {
    pub(super) fn editor_facts(&self) -> crate::ProfileFacts {
        let base = self.store.profile_base();
        let mut observed = self.observed_context();
        observed.focused_app = profile_focus(
            observed.focused_app.into_iter().chain(
                self.state
                    .mru()
                    .iter()
                    .filter_map(|id| self.state.window(*id))
                    .map(Window::application_identity),
            ),
        );
        let mut applications = Vec::new();
        for app in observed
            .focused_app
            .iter()
            .cloned()
            .chain(
                self.state
                    .windows
                    .values()
                    .map(Window::application_identity),
            )
            .filter(external_application)
        {
            if !applications.contains(&app) {
                applications.push(app);
            }
        }
        let base_outputs = base.output_layouts();
        let layouts = self
            .translator
            .output_keys()
            .iter()
            .map(|(id, key)| {
                let current = self.state.effective(Some(*id)).layout().key().to_owned();
                let layout = if self.store.profile().is_some() {
                    base_outputs
                        .get(&key.key)
                        .copied()
                        .or_else(|| base.active_layout())
                        .or_else(|| base.layouts.first().copied())
                        .map_or(current, |l| l.key().to_owned())
                } else {
                    current
                };
                (key.key.clone(), layout)
            })
            .collect();
        crate::ProfileFacts {
            context: self.profiles.facts(observed),
            applications,
            layouts,
            gap: base.window_margin_size,
            padding: base.screen_padding_top,
            revision: self.store.profile_revision(),
        }
    }

    pub(super) fn edit_profiles(
        &mut self,
        revision: &str,
        edit: &tessera_config::ProfileEdit,
    ) -> Result<(), AppError> {
        use tessera_config::ProfileEdit;
        self.require(Feature::CONTEXT_PROFILES)?;
        if self.store.profile_revision() != revision {
            return Err(AppError::config_save(
                &tessera_config::ConfigError::ChangedDuringSave {
                    path: self.store.path().into(),
                },
            ));
        }
        let previous = self.store.config.clone();
        let old = match edit {
            ProfileEdit::Save { index: Some(i), .. } | ProfileEdit::Delete { index: i }
                if previous.profile_order().contains(i) =>
            {
                previous.profile_entries()[*i]["name"]
                    .as_str()
                    .and_then(|s| ProfileName::parse(s).ok())
            }
            _ => None,
        };
        let saved = self.store.config.set_profiles(edit).map_err(|e| {
            AppError::with_detail(crate::message_ids::PROFILE_INVALID, e.to_string())
        })?;
        self.store.save_or_restore(previous)?;
        let mut active = self.store.profile().cloned();
        if let Some(old) = old {
            let new = saved.and_then(|i| {
                self.store.config.profile_entries()[i]["name"]
                    .as_str()
                    .and_then(|s| ProfileName::parse(s).ok())
            });
            if new.as_ref() != Some(&old) {
                self.profiles.replace_name(&old, new.as_ref());
                if active.as_ref() == Some(&old) {
                    active = new;
                }
            }
        }
        if self.store.profile() != active.as_ref() {
            self.monitors.profile_choices.clear();
            self.state.end_profile_layouts();
        }
        self.store.set_profile(active);
        // The file holds the edit: a failure to arrange the windows now is no failure to save.
        if let Err(error) = self
            .project(ProjectionCause::ProfileSwitch)
            .and_then(|_| self.follow_profiles())
        {
            report(&self.localizer, &error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod profile_editor_tests {
    use super::*;
    use tessera_core::ApplicationIdentity;

    #[test]
    fn profiles_focus_skips_preferences_and_uses_the_most_recent_external_app() {
        let own = ApplicationIdentity::new().with_bundle_id("app.tesseratiling.Tessera");
        let browser = ApplicationIdentity::new().with_app_id("browser");
        let terminal = ApplicationIdentity::new().with_app_id("terminal");
        assert_eq!(
            profile_focus([own.clone(), browser.clone(), terminal]),
            Some(browser)
        );
        assert!(profile_focus([own]).is_none());
    }
}
