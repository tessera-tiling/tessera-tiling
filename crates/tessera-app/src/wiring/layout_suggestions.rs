// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout suggestions per output: when one is offered, what keeps it away,
//! and the dismissals kept in the configuration.
//!
//! A suggestion is only ever offered. Nothing here changes a layout by
//! itself: accepting goes through the same per-output pick Preferences makes.

use std::collections::{BTreeMap, BTreeSet};

use tessera_config::{LAYOUT_SUGGESTIONS_KEY, RawValue};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, OutputClass, OutputWidth, classify_output, suggest_layout};
use tessera_core::{ArrangementMode, OutputId, PhysicalSize};
use tessera_ui::HudMessage;
use tessera_ui::hud::HudNotice;

use super::session_component::{SessionComponent, SessionContext};
use super::{App, preferences};
use crate::AppError;

/// What the suggestion rules need to know about one connected output.
#[derive(Clone, Debug)]
pub struct OutputFacts {
    /// The output's storage key, as the configuration names it.
    pub key: String,
    pub frame: Rect,
    pub physical: PhysicalSize,
    /// The layout the output shows now.
    pub current: LayoutId,
    /// Whether the configuration remembers a layout for the output.
    pub remembered: bool,
}

/// A layout offered for an output of a given class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Suggestion {
    pub class: OutputClass,
    pub layout: LayoutId,
}

/// Why an output has no pending suggestion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoSuggestion {
    /// The `layout-suggestions` preference is off.
    Off,
    /// The configuration remembers a layout for the output.
    Remembered,
    /// The user chose the output's layout in this session, or a profile pins it.
    Chosen,
    /// The suggestion for the output's class was dismissed.
    Dismissed,
    /// The class needs no other layout, or the output already shows it.
    Fits,
    /// The output was already considered for its class; one is offered again
    /// only when it connects or its class changes.
    Seen,
}

/// The pending suggestion of each output and what blocks new ones.
#[derive(Debug, Default)]
pub struct LayoutSuggestions {
    classes: BTreeMap<String, OutputClass>,
    pending: BTreeMap<String, Suggestion>,
    explicit: BTreeSet<String>,
    dismissed: BTreeSet<(String, OutputClass)>,
    hinted: bool,
}

impl LayoutSuggestions {
    /// Rules that start with the dismissals read from the configuration.
    #[must_use]
    pub fn with_dismissed(dismissed: BTreeSet<(String, OutputClass)>) -> Self {
        Self {
            dismissed,
            ..Self::default()
        }
    }

    /// Adds the dismissals that the configuration has under the present keys.
    pub(in crate::wiring) fn learn_dismissed(&mut self, stored: BTreeSet<(String, OutputClass)>) {
        self.dismissed.extend(stored);
    }

    /// Keeps what the session knows about each output that has another key now, given as pairs of
    /// the earlier and the present key.
    pub(in crate::wiring) fn rename(&mut self, keys: &[(String, String)]) {
        let now = |key: String| match keys.iter().find(|(before, _)| *before == key) {
            Some((_, now)) => now.clone(),
            None => key,
        };
        let classes = std::mem::take(&mut self.classes).into_iter();
        self.classes = classes.map(|(key, class)| (now(key), class)).collect();
        let pending = std::mem::take(&mut self.pending).into_iter();
        self.pending = pending.map(|(key, it)| (now(key), it)).collect();
        let explicit = std::mem::take(&mut self.explicit).into_iter();
        self.explicit = explicit.map(now).collect();
    }

    /// Updates the suggestions from the connected outputs.
    ///
    /// A suggestion is considered when an output is seen for the first time
    /// or its class changes; it replaces the output's pending one. A pending
    /// suggestion leaves when its output disconnects or anything below would
    /// now block it.
    pub fn observe(&mut self, outputs: &[OutputFacts], enabled: bool) {
        self.pending
            .retain(|key, _| outputs.iter().any(|output| &output.key == key));
        for output in outputs {
            let class = classify_output(output.frame, output.physical);
            let changed = self.classes.insert(output.key.clone(), class) != Some(class);
            let offer = (enabled
                && !output.remembered
                && !self.explicit.contains(&output.key)
                && !profile_pins(&output.key)
                && !self.dismissed.contains(&(output.key.clone(), class)))
            .then(|| suggest_layout(output.frame, output.physical, output.current))
            .flatten()
            .map(|layout| Suggestion { class, layout });
            match offer {
                Some(suggestion) if changed => {
                    self.pending.insert(output.key.clone(), suggestion);
                }
                Some(_) => {}
                None => {
                    self.pending.remove(&output.key);
                }
            }
        }
    }

    #[must_use]
    pub fn pending(&self, key: &str) -> Option<Suggestion> {
        self.pending.get(key).copied()
    }

    /// The output's pending suggestion, or why it has none.
    pub fn explain(&self, output: &OutputFacts, enabled: bool) -> Result<Suggestion, NoSuggestion> {
        if let Some(suggestion) = self.pending(&output.key) {
            return Ok(suggestion);
        }
        let class = classify_output(output.frame, output.physical);
        Err(if !enabled {
            NoSuggestion::Off
        } else if output.remembered {
            NoSuggestion::Remembered
        } else if self.explicit.contains(&output.key) || profile_pins(&output.key) {
            NoSuggestion::Chosen
        } else if self.dismissed.contains(&(output.key.clone(), class)) {
            NoSuggestion::Dismissed
        } else if suggest_layout(output.frame, output.physical, output.current).is_none() {
            NoSuggestion::Fits
        } else {
            NoSuggestion::Seen
        })
    }

    #[cfg(test)]
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Records that the user chose the output's layout; no suggestion
    /// overrides that choice for the rest of the session.
    pub fn mark_explicit(&mut self, key: &str) {
        self.pending.remove(key);
        self.explicit.insert(key.to_owned());
    }

    /// Takes the output's pending suggestion for the caller to apply.
    pub fn accept(&mut self, key: &str) -> Option<Suggestion> {
        let suggestion = self.pending.get(key).copied()?;
        self.mark_explicit(key);
        Some(suggestion)
    }

    /// Dismisses the output's pending suggestion for its current class.
    /// Returns whether there was one.
    pub fn dismiss(&mut self, key: &str) -> bool {
        let Some(suggestion) = self.pending.remove(key) else {
            return false;
        };
        self.dismissed.insert((key.to_owned(), suggestion.class));
        true
    }

    /// The first pending suggestion, handed out once per session so the HUD
    /// points to Preferences a single time.
    pub fn take_hint(&mut self) -> Option<(String, Suggestion)> {
        if self.hinted {
            return None;
        }
        let (key, suggestion) = self.pending.first_key_value()?;
        self.hinted = true;
        Some((key.clone(), *suggestion))
    }

    #[cfg(test)]
    #[must_use]
    pub fn dismissed(&self) -> &BTreeSet<(String, OutputClass)> {
        &self.dismissed
    }

    /// [`Self::dismiss`], then stores the dismissal in the configuration.
    ///
    /// The stored entry is edited in place, so content this build does not
    /// understand stays in the file. A malformed entry is left alone and the
    /// dismissal lasts for the session only.
    pub(in crate::wiring) fn dismiss_stored(
        &mut self,
        key: &str,
        ctx: &mut SessionContext<'_>,
    ) -> Result<bool, AppError> {
        let Some(class) = self.pending(key).map(|s| s.class) else {
            return Ok(false);
        };
        self.dismiss(key);
        let outputs = ctx
            .store
            .config
            .extra
            .entry(LAYOUT_SUGGESTIONS_KEY.to_owned())
            .or_insert_with(|| RawValue::Mapping(BTreeMap::new()));
        let RawValue::Mapping(outputs) = outputs else {
            return Ok(true);
        };
        let classes = outputs
            .entry(key.to_owned())
            .or_insert_with(|| RawValue::Sequence(Vec::new()));
        let RawValue::Sequence(classes) = classes else {
            return Ok(true);
        };
        let name = RawValue::String(class_name(class).to_owned());
        if !classes.contains(&name) {
            classes.push(name);
        }
        let saved = ctx.store.save();
        if saved.is_err() {
            ctx.store.retry_save(ctx.clock.now());
        }
        saved.map(|()| true)
    }
}

/// Suggestions follow output observation, not the poll: the tick has nothing to do.
impl SessionComponent for LayoutSuggestions {
    fn tick(&mut self, _ctx: &mut SessionContext<'_>) -> Result<(), AppError> {
        Ok(())
    }
}

/// Whether a profile pins the output's layout. Profiles do not exist yet, so
/// no output is pinned.
const fn profile_pins(_key: &str) -> bool {
    false
}

/// The name an output class is stored and shown under.
pub(in crate::wiring) const fn class_name(class: OutputClass) -> &'static str {
    match class {
        OutputClass::Portrait => "portrait",
        OutputClass::Standard => "standard",
        OutputClass::Ultrawide => "ultrawide",
        OutputClass::SuperUltrawide => "super-ultrawide",
        OutputClass::Large => "large",
    }
}

const fn reason_name(reason: NoSuggestion) -> &'static str {
    match reason {
        NoSuggestion::Off => "off",
        NoSuggestion::Remembered => "remembered",
        NoSuggestion::Chosen => "chosen",
        NoSuggestion::Dismissed => "dismissed",
        NoSuggestion::Fits => "fits",
        NoSuggestion::Seen => "seen",
    }
}

const CLASSES: [OutputClass; 5] = [
    OutputClass::Portrait,
    OutputClass::Standard,
    OutputClass::Ultrawide,
    OutputClass::SuperUltrawide,
    OutputClass::Large,
];

/// The dismissals stored in the configuration. Entries this build does not
/// understand are skipped and stay in the file.
pub(in crate::wiring) fn stored_dismissals(
    config: &tessera_config::AppConfig,
) -> BTreeSet<(String, OutputClass)> {
    let Some(RawValue::Mapping(outputs)) = config.extra.get(LAYOUT_SUGGESTIONS_KEY) else {
        return BTreeSet::new();
    };
    outputs
        .iter()
        .filter_map(|(key, classes)| match classes {
            RawValue::Sequence(classes) => Some((key, classes)),
            _ => None,
        })
        .flat_map(|(key, classes)| {
            classes.iter().filter_map(move |name| {
                let RawValue::String(name) = name else {
                    return None;
                };
                let class = CLASSES.into_iter().find(|c| class_name(*c) == name)?;
                Some((key.clone(), class))
            })
        })
        .collect()
}

impl App {
    /// Re-reads the connected outputs into the suggestion rules.
    pub(super) fn refresh_layout_suggestions(&mut self) {
        let facts = self.output_facts();
        let enabled = self.suggestions_enabled();
        self.layout_suggestions.observe(&facts, enabled);
        if self.state.presentation_mode {
            return;
        }
        if let Some((output, suggestion)) = self.layout_suggestions.take_hint() {
            let notice = HudNotice::new(
                HudMessage::LayoutSuggestion {
                    output: &self.output_display_name(&output),
                    layout: suggestion.layout,
                },
                &self.localizer,
            );
            self.push_feedback(notice);
        }
    }

    fn suggestions_enabled(&self) -> bool {
        if self.store.fault.is_some() {
            return false;
        }
        self.store
            .config
            .preferences()
            .map_or(true, |preferences| preferences.layout_suggestions)
    }

    fn output_facts(&self) -> Vec<OutputFacts> {
        self.translator
            .output_keys()
            .iter()
            .filter_map(|(id, key)| {
                let output = self.state.output(*id)?;
                Some(OutputFacts {
                    key: key.key.clone(),
                    frame: output.frame?,
                    physical: output.physical_size,
                    current: self.state.effective(Some(*id)).layout(),
                    remembered: self.remembers_layout(key),
                })
            })
            .collect()
    }

    /// Per connected output: its key, class, what is known of its width, and
    /// the pending suggestion or why there is none.
    pub fn layout_suggestion_report(&self) -> serde_json::Value {
        let enabled = self.suggestions_enabled();
        self.output_facts()
            .iter()
            .map(|output| {
                let width = OutputWidth::from_physical(output.physical, output.frame.width());
                let explained = self.layout_suggestions.explain(output, enabled);
                serde_json::json!({
                    "output": output.key,
                    "class": class_name(classify_output(output.frame, output.physical)),
                    "measured": matches!(width, OutputWidth::Measured { .. }),
                    "width_mm": width.mm(),
                    "suggestion": explained.ok().map(|suggestion| suggestion.layout.key()),
                    "reason": explained.err().map(reason_name),
                })
            })
            .collect()
    }

    /// One Preferences row per connected output: its class, what is known
    /// of its width and the layout waiting for it, if any.
    pub(in crate::wiring) fn layout_suggestion_rows(
        &self,
    ) -> Vec<tessera_ui::preferences::LayoutSuggestionRow> {
        self.output_facts()
            .iter()
            .map(|output| {
                let width = OutputWidth::from_physical(output.physical, output.frame.width());
                tessera_ui::preferences::LayoutSuggestionRow {
                    output: output.key.clone(),
                    name: self.output_display_name(&output.key),
                    class: classify_output(output.frame, output.physical),
                    width_mm: width.mm(),
                    measured: matches!(width, OutputWidth::Measured { .. }),
                    layout: self
                        .layout_suggestions
                        .pending(&output.key)
                        .map(|suggestion| suggestion.layout),
                }
            })
            .collect()
    }

    /// The display name of the output stored under `key`, or `key` itself when the
    /// session knows no name for it.
    fn output_display_name(&self, key: &str) -> String {
        self.translator
            .output_keys()
            .iter()
            .find_map(|(id, stored)| (stored.key == key).then_some(id))
            .and_then(|id| self.translator.output_names().get(id).cloned())
            .unwrap_or_else(|| key.to_owned())
    }

    /// Whether the configuration remembers a layout for the output, alone or
    /// inside any workspace's entry.
    fn remembers_layout(&self, key: &tessera_backend::OutputStorageKey) -> bool {
        let config = &self.store.config;
        config.output_layouts().contains_key(&key.key)
            || config.workspace_layouts().keys().any(|workspace| {
                config
                    .workspace_output_layout_entries(*workspace)
                    .contains_key(&key.key)
            })
    }

    /// Marks the outputs a layout command or preset just chose for: every
    /// output in the shared arrangement, `output` or the focused one otherwise.
    pub(super) fn mark_layout_choice(&mut self, output: Option<OutputId>) {
        let keys = self.translator.output_keys();
        let chosen: Vec<String> =
            if self.state.policy.arrangement == ArrangementMode::IndependentPerOutput {
                output
                    .or_else(|| self.state.focused_output())
                    .and_then(|id| keys.get(&id))
                    .map(|key| key.key.clone())
                    .into_iter()
                    .collect()
            } else {
                keys.values().map(|key| key.key.clone()).collect()
            };
        for key in chosen {
            self.layout_suggestions.mark_explicit(&key);
        }
    }

    /// The pending suggestion of each connected output, by storage key.
    pub fn layout_suggestions(&self) -> Vec<(String, Suggestion)> {
        self.translator
            .output_keys()
            .values()
            .filter_map(|key| {
                let suggestion = self.layout_suggestions.pending(&key.key)?;
                Some((key.key.clone(), suggestion))
            })
            .collect()
    }

    /// Applies the pending suggestion of the output that has `name` through the per-output
    /// layout pick. Returns whether there was one to apply.
    pub fn accept_layout_suggestion(&mut self, name: &str) -> Result<bool, AppError> {
        let Some(key) = self.monitor_key(name).map(str::to_owned) else {
            return Ok(false);
        };
        let Some(id) = self
            .translator
            .output_keys()
            .iter()
            .find_map(|(id, stored)| (stored.key == key).then_some(*id))
        else {
            return Ok(false);
        };
        let Some(label) = self.translator.output_names().get(&id).cloned() else {
            return Ok(false);
        };
        let Some(suggestion) = self.layout_suggestions.accept(&key) else {
            return Ok(false);
        };
        let workspace = self.state.workspace.raw();
        preferences::set_workspace_output_layout(self, workspace, &label, suggestion.layout)?;
        Ok(true)
    }

    /// Dismisses the pending suggestion of the output that has `name` for its class and stores
    /// the dismissal. Returns whether there was one.
    pub fn dismiss_layout_suggestion(&mut self, name: &str) -> Result<bool, AppError> {
        let Some(key) = self.monitor_key(name).map(str::to_owned) else {
            return Ok(false);
        };
        self.layout_suggestions.dismiss_stored(
            &key,
            &mut SessionContext {
                clock: &*self.clock,
                store: &mut self.store,
                diagnostics: &mut self.diagnostics,
                commands: &mut Vec::new(),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    mod suggestion;

    use tessera_app_test_support::assert_eq;
    use tessera_core::PhysicalUnknown;

    use super::super::session_component::FakeSessionContext;
    use super::*;

    fn portrait(key: &str) -> OutputFacts {
        OutputFacts {
            key: key.to_owned(),
            frame: Rect::new(0, 0, 1080, 1920).expect("non-empty frame"),
            physical: PhysicalSize::Unknown(PhysicalUnknown::NotProvided),
            current: LayoutId::Tall,
            remembered: false,
        }
    }

    #[test]
    fn a_dismissal_is_stored_through_the_session_context() {
        let mut fake = FakeSessionContext::new();
        let mut suggestions = LayoutSuggestions::default();
        suggestions.observe(&[portrait("DP-1")], true);

        let dismissed = suggestions
            .dismiss_stored("DP-1", &mut fake.context())
            .expect("dismissal stored");

        assert!(dismissed);
        assert_eq!(
            stored_dismissals(fake.context().config()),
            BTreeSet::from([("DP-1".to_owned(), OutputClass::Portrait)])
        );
        assert!(
            !suggestions
                .dismiss_stored("DP-1", &mut fake.context())
                .unwrap()
        );
    }
}
