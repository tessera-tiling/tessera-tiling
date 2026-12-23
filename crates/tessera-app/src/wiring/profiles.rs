// SPDX-License-Identifier: GPL-3.0-or-later
//! Following the context profiles: the facts the session sees, the access that
//! allows them, and the one path that applies a switch. The follower that
//! answers which profile is in force is the build's [`ContextProfilePort`].

use crate::extensions::Feature;
use tessera_core::profiles::{ConnectedOutput, InvalidProfileName, ProfileName, ProfileRule};
use tessera_ui::extension::FeatureGate;
use tessera_ui::hud::HudMessage;

use super::*;
use crate::extensions::{ContextProfilePort, ObservedContext};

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
            })
            .collect();
        let focused_app = self
            .state
            .active_window()
            .and_then(|window| self.state.window(window))
            .map(Window::application_identity);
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
                self.apply_profile_change(None)?;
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
        let profiles: Vec<_> = profiles
            .iter()
            .map(|profile| {
                serde_json::json!({ "name": profile.name.as_str(), "priority": profile.priority })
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
            "profiles": profiles,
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
        // Rebuilding from the file drops unsaved changes, so they are written first.
        self.flush_scheduled_save(true);
        self.store.set_profile(profile);
        self.project(ProjectionCause::ProfileSwitch)?;
        let name = self.store.profile().map(|name| name.as_str().to_owned());
        self.push_feedback(HudNotice::new(
            HudMessage::ProfileSwitched(name.as_deref()),
            &self.localizer,
        ));
        Ok(())
    }
}
