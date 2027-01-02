// SPDX-License-Identifier: Elastic-2.0
//! The state of the Profiles page: the context profiles the configuration declares and which
//! one the session uses, with the reason it gives; built from what the session lends, and the
//! change the page sends back.

use crate::i18n::ids as pro_ids;
use tessera_app::{AppError, PageHost, ProfileFacts};
use tessera_core::layout::LayoutId;
use tessera_core::profiles::{Fact, Finding, Reason, Trigger, findings};
use tessera_i18n::{Localizer, Message, ids};
use tessera_settings::ProfileOverlay;
use tessera_ui::preferences::layout_label;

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
    /// The settings the profile changes, in the words of the session.
    pub changes: Vec<String>,
    /// Why the profile is not valid, in the words of the session; a profile with one is never
    /// used.
    pub error: Option<String>,
}

/// What the Profiles page shows.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProfilesPaneModel {
    pub rows: Vec<ProfileRow>,
    pub facts: Option<ProfileFacts>,
    pub entries: Vec<serde_json::Value>,
    pub indices: Vec<usize>,
    pub verdicts: Vec<tessera_core::profiles::Verdict>,
    /// What the session finds for the conditions of each valid profile.
    pub findings: Vec<Vec<Finding>>,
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

/// The Profiles page as the session in `host` shows it: each valid profile with what it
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
    let findings = profiles.iter().map(|p| findings(&p.when, &facts.context));
    let findings = findings.collect();
    let mut rows: Vec<ProfileRow> = profiles
        .iter()
        .map(|profile| ProfileRow {
            name: profile.name.as_str().to_owned(),
            priority: profile.priority,
            changes: overlay_words(&profile.set, &facts, host.localizer()),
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
        findings,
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

/// What `overlay` sets, each setting with its value in the words of `words`.
fn overlay_words(overlay: &ProfileOverlay, facts: &ProfileFacts, words: &Localizer) -> Vec<String> {
    let label = |id: Message| words.text(id.as_str());
    let set = |name: String, value: String| {
        words.text_with_pairs(
            pro_ids::UI_PROFILES_SET.as_str(),
            &[("name", name), ("value", value)],
        )
    };
    let switch = |on: bool| {
        label(if on {
            ids::UI_SETTING_ON
        } else {
            ids::UI_SETTING_OFF
        })
    };
    let layout = |key: &String| {
        LayoutId::from_key(key).map_or_else(|| key.clone(), |id| layout_label(id, words))
    };
    let monitor = |key: &String| {
        let connected = match &facts.context.outputs {
            Fact::Known(outputs) => outputs.iter().find(|output| output.names.contains(key)),
            Fact::Unknown(_) => None,
        };
        connected
            .and_then(|output| output.connector.clone())
            .unwrap_or_else(|| key.clone())
    };

    let mut lines: Vec<String> = (overlay.output_layouts.iter())
        .map(|(output, key)| set(monitor(output), layout(key)))
        .collect();
    lines.extend(overlay.layouts.iter().map(|cycle| {
        let names: Vec<_> = cycle.iter().map(layout).collect();
        set(label(ids::UI_SETTING_CYCLE), names.join(", "))
    }));
    for (id, on) in [
        (ids::UI_LABEL_WINDOW_MARGINS, overlay.window_margins),
        (
            ids::UI_LABEL_SMART_WINDOW_MARGINS,
            overlay.smart_window_margins,
        ),
    ] {
        lines.extend(on.map(|on| set(label(id), switch(on))));
    }
    lines.extend(
        (overlay.window_margin_size).map(|px| set(label(pro_ids::UI_PE_GAP), px.to_string())),
    );
    let sides = [
        (ids::UI_LABEL_PADDING_TOP, overlay.screen_padding_top),
        (ids::UI_LABEL_PADDING_RIGHT, overlay.screen_padding_right),
        (ids::UI_LABEL_PADDING_BOTTOM, overlay.screen_padding_bottom),
        (ids::UI_LABEL_PADDING_LEFT, overlay.screen_padding_left),
    ];
    let padding = match sides[0].1 {
        Some(px) if sides.iter().all(|(_, side)| *side == Some(px)) => px.to_string(),
        _ => sides
            .iter()
            .filter_map(|(id, px)| Some(format!("{} {}", label(*id), (*px)?)))
            .collect::<Vec<_>>()
            .join(", "),
    };
    if !padding.is_empty() {
        lines.push(set(label(pro_ids::UI_PE_PAD), padding));
    }
    lines.extend(
        (overlay.window_max_count)
            .map(|count| set(label(ids::UI_LABEL_WINDOW_MAX_COUNT), count.to_string())),
    );
    for (rules, on) in [
        (&overlay.rules_enabled, true),
        (&overlay.rules_disabled, false),
    ] {
        lines.extend(rules.iter().map(|rule| set(rule.clone(), switch(on))));
    }
    lines
}

/// Network conditions the local system can supply without a permission prompt.
pub fn network_offer(
    platform: tessera_ui::Platform,
    network: &Fact<tessera_core::profiles::NetworkFacts>,
) -> Option<(&'static str, &str)> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_core::profiles::{ConnectedOutput, ContextFacts, UnknownReason};

    fn facts(outputs: Fact<Vec<ConnectedOutput>>) -> ProfileFacts {
        ProfileFacts {
            revision: String::new(),
            context: ContextFacts {
                outputs,
                local_time: Fact::Unknown(UnknownReason::NotYetObserved),
                focused_app: Fact::Known(None),
                network: Fact::Unknown(UnknownReason::NotYetObserved),
            },
            applications: Vec::new(),
            layouts: std::collections::BTreeMap::new(),
            gap: 0,
            padding: 0,
        }
    }

    fn desk() -> Fact<Vec<ConnectedOutput>> {
        Fact::Known(vec![ConnectedOutput {
            names: ["del-a0b1", "DP-1"].map(str::to_owned).into(),
            connector: Some("DP-1".into()),
        }])
    }

    fn words(overlay: &ProfileOverlay, outputs: Fact<Vec<ConnectedOutput>>) -> Vec<String> {
        crate::i18n::register();
        overlay_words(overlay, &facts(outputs), &Localizer::with_locale("en"))
    }

    #[test]
    fn every_setting_of_a_profile_is_named_with_its_value() {
        let overlay = ProfileOverlay {
            layouts: Some(vec!["tall".into(), "my-script".into()]),
            output_layouts: [("del-a0b1", "tall"), ("gone", "preset:work")]
                .map(|(output, layout)| (output.to_owned(), layout.to_owned()))
                .into(),
            window_margins: Some(true),
            smart_window_margins: Some(false),
            window_margin_size: Some(12),
            screen_padding_top: Some(4),
            screen_padding_right: Some(4),
            screen_padding_bottom: Some(4),
            screen_padding_left: Some(4),
            window_max_count: Some(3),
            rules_enabled: vec!["float-chat".into()],
            rules_disabled: vec!["mail".into()],
        };
        assert_eq!(
            words(&overlay, desk()),
            [
                "DP-1: Main on left",
                "gone: preset:work",
                "Your cycle: Main on left, my-script",
                "Use gaps between windows: on",
                "Remove margins with a single window: off",
                "Gap between windows (px): 12",
                "Screen margin (px): 4",
                "Maximum windows: 3",
                "float-chat: on",
                "mail: off",
            ]
        );
    }

    #[test]
    fn a_monitor_keeps_its_key_while_the_outputs_are_not_known() {
        let overlay = ProfileOverlay {
            output_layouts: [("del-a0b1".to_owned(), "my-script".to_owned())].into(),
            ..ProfileOverlay::default()
        };
        let unknown = Fact::Unknown(UnknownReason::NotYetObserved);
        assert_eq!(words(&overlay, unknown), ["del-a0b1: my-script"]);
    }

    #[test]
    fn margins_that_differ_are_named_by_their_side() {
        let sides = |top, left| ProfileOverlay {
            screen_padding_top: top,
            screen_padding_left: left,
            ..ProfileOverlay::default()
        };
        assert_eq!(
            words(&sides(Some(4), Some(9)), desk()),
            ["Screen margin (px): Top 4, Left 9"]
        );
        assert_eq!(
            words(&sides(None, Some(9)), desk()),
            ["Screen margin (px): Left 9"]
        );
        assert!(words(&sides(None, None), desk()).is_empty());
    }
}
