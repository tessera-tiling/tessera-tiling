// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences row ↔ action table every UI provider must realize the same
//! way.
//!
//! [`preference_rows`] is the one declaration of what each searchable row of
//! every section of `SECTIONS` asks of the application: the
//! [`PreferencesChange`] it reports, whether that change is saved in the
//! configuration, which input a provider can drive it with and the rejection
//! that input must meet. Three checks use it:
//!
//! - [`preference_rows_cover_the_sections`]: no row of `SECTIONS` lacks an
//!   entry, no entry names a row that does not exist, and the control id of
//!   each change is a title of a row that reports it (the list of unsaved
//!   edits names a refused control by that id);
//! - [`preference_rows_dispatch`]: through the application layer, every change
//!   is accepted and persisted (round trip through the configuration file), and
//!   the changes it must refuse leave the configuration alone;
//! - [`provider_rows_conform`]: a provider's own controls report exactly the
//!   change of the table, reject what the table says they must reject, and
//!   every row the provider does not expose is declared, never silent.

use std::collections::{BTreeMap, BTreeSet};

use tessera_core::layout::LayoutId;
use tessera_core::overflow::OverflowPolicy;
use tessera_i18n::Localizer;
use tessera_settings::{NotificationStyle, UiStyle};

use crate::preferences::navigation::{SECTIONS, build_search_index};
use crate::preferences::{
    ArrangementChoice, ChangeFailure, Margins, PreferencesChange, PreferencesModel, RuleFields,
    ShortcutAction, preference_control_id,
};
use crate::view_model::{PreferencesDraft, UiModel};

/// The change of one variant of a row: `true` and `false` name two different
/// values, so a saved change is told apart from a default.
pub type Variant = Box<dyn Fn(bool) -> PreferencesChange>;

/// What a row does once the application receives its change.
pub enum RowAction {
    /// Saved in the configuration: the two variants save different values and
    /// each survives a reload from disk.
    Persisted(Variant),
    /// Opens something on the host (a folder): checked for its control id only.
    Launches(PreferencesChange),
    /// Reports no change; the reason says what the control does instead.
    ViewOnly(&'static str),
}

/// How a provider can operate the row with a plain input.
pub enum Drive {
    /// A switch: input `on` reports `variant(on)`.
    Toggle,
    /// A text entry: `valid` reports `variant(true)`; `reject` reports nothing
    /// and shows the localized message `error_id`. A `recorded` row (a
    /// shortcut) may be filled by recording a key combination instead of
    /// typing: a provider that does so can only produce valid input and
    /// answers `reject` with `None`; one that takes typed text must still
    /// refuse it.
    Text {
        valid: String,
        reject: &'static str,
        error_id: &'static str,
        recorded: bool,
    },
}
/// An arrow key from a stored value between the main-pane slider's steps.
#[derive(Clone, Copy, Debug)]
pub struct MainPaneArrowCase {
    pub initial: u32,
    pub increase: bool,
    pub expected: u32,
}

/// The shared arrow-key cases; the core's list must still have the five advertised steps.
pub fn main_pane_arrow_cases() -> [MainPaneArrowCase; 2] {
    use tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES;
    assert_eq!(MAIN_PANE_SIZES, [30, 40, 50, 60, 70]);
    [
        MainPaneArrowCase {
            initial: 57,
            increase: true,
            expected: MAIN_PANE_SIZES[3],
        },
        MainPaneArrowCase {
            initial: 57,
            increase: false,
            expected: MAIN_PANE_SIZES[2],
        },
    ]
}

/// A press or the end of a drag on the main-pane slider, `at` this part of the track from its start.
#[derive(Clone, Copy, Debug)]
pub struct MainPanePointerCase {
    pub initial: u32,
    pub at: f64,
    pub expected: u32,
}

/// The shared pointer cases, from the two sizes the slider shows without stopping at them.
pub fn main_pane_pointer_cases() -> [MainPanePointerCase; 2] {
    use tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES;
    let [between, outside] = MAIN_PANE_KEPT_SIZES;
    [
        MainPanePointerCase {
            initial: between,
            at: 0.25,
            expected: MAIN_PANE_SIZES[1],
        },
        MainPanePointerCase {
            initial: outside,
            at: 0.75,
            expected: MAIN_PANE_SIZES[3],
        },
    ]
}

/// Sizes between and outside the steps: the slider shows each one and reports no change for it.
pub const MAIN_PANE_KEPT_SIZES: [u32; 2] = [57, 80];

/// One row of the table.
pub struct PreferenceRow {
    /// The search key of the row (`section.row`).
    pub anchor: String,
    pub action: RowAction,
    pub drive: Option<Drive>,
    /// A change the application must refuse, leaving the configuration alone.
    pub refused: Option<PreferencesChange>,
}

/// What the provider operating a row is given.
#[derive(Clone, Copy, Debug)]
pub enum RowInput<'a> {
    Toggle(bool),
    /// A valid entry: the control reports the row's change.
    Text(&'a str),
    /// An invalid entry: the control reports nothing and shows `message`,
    /// the localized rejection the provider must answer with.
    Invalid {
        text: &'a str,
        message: &'a str,
    },
}

/// What the application layer did with one change. `C` is the stored
/// configuration the application keeps; the contract compares it whole.
pub struct RowOutcome<C> {
    pub result: Result<(), ChangeFailure>,
    pub before: C,
    /// The configuration the running session holds after the change.
    pub after: C,
    /// The configuration read back from the saved file.
    pub reloaded: C,
}

mod checks;
mod table;

pub use checks::{BuiltAnchors, state_built_anchors};
pub use checks::{
    anchors_match, operate_through_state, page_conditions, preference_rows_cover_the_sections,
    preference_rows_dispatch, provider_rows_conform, searchable_anchors, section_control_ids,
};
pub use table::preference_rows;

#[cfg(test)]
mod tests {
    use crate::PreferencesModel;
    use crate::preferences::CycleState;
    use crate::preferences::pages::layouts::{self, Refusals};
    use crate::toolkit::component::NodeKind;
    use crate::toolkit::id::{NodeId, Surface};

    #[test]
    fn layouts_behavior_groups_are_direct_groups_without_fold() {
        let localizer = tessera_i18n::Localizer::with_locale("en-US");
        let mut model = PreferencesModel::new(&localizer);
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        let cycle = CycleState::new(&model, &localizer);
        let page = layouts::page(
            &NodeId::root(Surface::Preferences),
            &cycle,
            &model,
            &Refusals::default(),
            Vec::new(),
        );
        let behavior_card = page
            .children
            .iter()
            .find(|n| n.id.to_string().ends_with("/behavior"))
            .and_then(|b| {
                b.children
                    .iter()
                    .find(|n| n.id.to_string().ends_with("/card"))
            })
            .expect("behavior card");

        assert!(
            !behavior_card.children.is_empty(),
            "behavior card should have direct groups"
        );
        for child in &behavior_card.children {
            assert_eq!(
                child.kind,
                NodeKind::Group,
                "behavior group {} must be NodeKind::Group, not Fold",
                child.id
            );
        }
    }
}
