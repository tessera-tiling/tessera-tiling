// SPDX-License-Identifier: Elastic-2.0
//! The state of the Profiles page: the context profiles the configuration declares and which
//! one the session uses, with the reason it gives; built from what the session lends, and the
//! change the page sends back.

use tessera_app::{AppError, PageHost};
use tessera_core::profiles::{Reason, Trigger};
use tessera_settings::{OverlayKey, ProfileOverlay};

/// Why the session uses the profile it uses, or none.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProfileReason {
    /// The reader chose it.
    Manual,
    /// Its conditions hold.
    Matched,
    /// No profile has all its conditions met.
    #[default]
    NoMatch,
    /// Another profile applies once the conditions stay stable.
    Settling,
    /// Another profile waits for the focused application to settle.
    Held,
}

impl ProfileReason {
    /// The selector the catalog message `ui-profiles-reason` reads.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Matched => "matched",
            Self::NoMatch => "none",
            Self::Settling => "settling",
            Self::Held => "held",
        }
    }
}

/// One profile of the configuration, in its file order.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProfileRow {
    pub name: String,
    pub priority: u8,
    /// The settings the profile changes, by their configuration keys.
    pub changes: Vec<String>,
    /// Why the profile is not valid, in the words of the session; a profile with one is never
    /// used.
    pub error: Option<String>,
}

/// What the Profiles page shows.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProfilesPaneModel {
    pub rows: Vec<ProfileRow>,
    pub facts: Option<tessera_app::ProfileFacts>,
    pub entries: Vec<serde_json::Value>,
    pub indices: Vec<usize>,
    pub verdicts: Vec<tessera_core::profiles::Verdict>,
    /// The profile in force, `None` when the base configuration applies.
    pub active: Option<String>,
    /// The reader chose the profile; the conditions do not.
    pub manual: bool,
    pub reason: ProfileReason,
    /// The facts this session cannot read (`outputs`, `time`, `focused-app`, `network`).
    pub unknown: Vec<String>,
}

/// What the Profiles page asks of the session.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProfileChange {
    /// Uses the named profile until the reader chooses again; `None` is Automatic.
    Use(Option<String>),
    Edit {
        revision: String,
        edit: tessera_config::ProfileEdit,
    },
}

/// The Profiles page as the session in `host` shows it: each valid profile with the keys it
/// changes, each refused one with its localized reason, the active one and why.
#[must_use]
pub fn pane(host: &dyn PageHost) -> ProfilesPaneModel {
    let (profiles, diagnostics) = host.config().profiles();
    let facts = host.profile_facts();
    let entries = host.config().profile_entries();
    let mut indices = host.config().profile_order();
    let invalid: Vec<_> = (0..entries.len())
        .filter(|i| !indices.contains(i))
        .collect();
    indices.extend(invalid);
    let mut profiles = profiles;
    profiles.sort_by_key(|p| std::cmp::Reverse(p.priority));
    let rules: Vec<_> = profiles
        .iter()
        .map(|p| tessera_core::profiles::ProfileRule {
            name: &p.name,
            priority: p.priority,
            when: &p.when,
        })
        .collect();
    let verdicts = tessera_core::profiles::verdicts(&rules, &facts.context, host.active_profile());
    let mut rows: Vec<ProfileRow> = profiles
        .iter()
        .map(|profile| ProfileRow {
            name: profile.name.as_str().to_owned(),
            priority: profile.priority,
            changes: overlay_keys(&profile.set),
            error: None,
        })
        .collect();
    rows.extend(diagnostics.iter().map(|diagnostic| {
        ProfileRow {
            name: diagnostic
                .args
                .iter()
                .find(|(key, _)| *key == "name")
                .map(|(_, name)| name.clone())
                .unwrap_or_default(),
            priority: 0,
            changes: Vec::new(),
            error: Some(diagnostic.text(host.localizer())),
        }
    }));
    let explanation = host.profile_explanation();
    let mut unknown: Vec<String> = explanation
        .into_iter()
        .flat_map(|explanation| &explanation.unknown)
        .map(|(trigger, _)| {
            match trigger {
                Trigger::Outputs => "outputs",
                Trigger::Time => "time",
                Trigger::FocusedApp => "focused-app",
                Trigger::Network => "network",
            }
            .to_owned()
        })
        .collect();
    unknown.dedup();
    ProfilesPaneModel {
        rows,
        facts: Some(facts),
        entries,
        indices,
        verdicts,
        active: host.active_profile().map(|name| name.as_str().to_owned()),
        manual: host.manual_profile().is_some(),
        reason: match explanation.map(|explanation| explanation.reason) {
            Some(Reason::Manual) => ProfileReason::Manual,
            Some(Reason::Matched) => ProfileReason::Matched,
            Some(Reason::Settling) => ProfileReason::Settling,
            Some(Reason::Held) => ProfileReason::Held,
            Some(Reason::NoMatch) | None => ProfileReason::NoMatch,
        },
        unknown,
    }
}

/// Applies `change` to the session in `host`.
///
/// # Errors
///
/// The choice was refused, or switching to it failed.
pub fn apply(host: &mut dyn PageHost, change: ProfileChange) -> Result<(), AppError> {
    match change {
        ProfileChange::Edit { revision, edit } => host.save_profiles(&revision, &edit),
        ProfileChange::Use(name) => host.use_profile(name.as_deref()),
    }
}

/// The configuration keys `overlay` sets, in the order the overlay declares them.
fn overlay_keys(overlay: &ProfileOverlay) -> Vec<String> {
    let set = [
        (OverlayKey::Layouts, overlay.layouts.is_some()),
        (
            OverlayKey::OutputLayouts,
            !overlay.output_layouts.is_empty(),
        ),
        (OverlayKey::WindowMargins, overlay.window_margins.is_some()),
        (
            OverlayKey::SmartWindowMargins,
            overlay.smart_window_margins.is_some(),
        ),
        (
            OverlayKey::WindowMarginSize,
            overlay.window_margin_size.is_some(),
        ),
        (
            OverlayKey::ScreenPaddingTop,
            overlay.screen_padding_top.is_some(),
        ),
        (
            OverlayKey::ScreenPaddingRight,
            overlay.screen_padding_right.is_some(),
        ),
        (
            OverlayKey::ScreenPaddingBottom,
            overlay.screen_padding_bottom.is_some(),
        ),
        (
            OverlayKey::ScreenPaddingLeft,
            overlay.screen_padding_left.is_some(),
        ),
        (
            OverlayKey::WindowMaxCount,
            overlay.window_max_count.is_some(),
        ),
        (OverlayKey::RulesEnabled, !overlay.rules_enabled.is_empty()),
        (
            OverlayKey::RulesDisabled,
            !overlay.rules_disabled.is_empty(),
        ),
    ];
    set.into_iter()
        .filter(|(_, present)| *present)
        .map(|(key, _)| key.as_str().to_owned())
        .collect()
}

/// Network conditions the local system can supply without a permission prompt.
pub fn network_offer(
    platform: tessera_ui::Platform,
    network: &tessera_core::profiles::Fact<tessera_core::profiles::NetworkFacts>,
) -> Option<(&'static str, &str)> {
    use tessera_core::profiles::Fact;
    use tessera_ui::Platform;
    let Fact::Known(net) = network else {
        return None;
    };
    match platform {
        Platform::MacOs => Some(("interface", net.interface.as_deref()?)),
        Platform::Linux => match &net.ssid {
            Fact::Known(Some(s)) => Some(("ssid", s)),
            _ => None,
        },
        _ => None,
    }
}

impl ProfilesPaneModel {
    pub(super) fn config(&self) -> tessera_config::AppConfig {
        let mut config = tessera_config::AppConfig::default();
        if let Ok(raw) = serde_json::from_value(serde_json::Value::Array(self.entries.clone())) {
            config
                .extra
                .insert(tessera_config::PROFILES_KEY.into(), raw);
        }
        config
    }
    pub(super) fn revision(&self) -> String {
        self.facts
            .as_ref()
            .map(|f| f.revision.clone())
            .unwrap_or_default()
    }
}
