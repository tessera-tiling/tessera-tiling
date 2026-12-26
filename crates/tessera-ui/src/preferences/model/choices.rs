// SPDX-License-Identifier: GPL-3.0-or-later
//! Which outputs take part in tiling, and whether they share one layout.

use crate::preferences::scope_output_label;
use tessera_i18n::Localizer;

/// Which outputs participate in tiling.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ScopeChoice {
    AllOutputs,
    Output(String),
}

/// Shared or per-output layout selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ArrangementChoice {
    Shared,
    IndependentPerOutput,
}

impl ScopeChoice {
    /// The untranslated code the copyable report prints.
    pub fn code(&self) -> String {
        match self {
            Self::AllOutputs => "all-outputs".to_owned(),
            Self::Output(name) => name.clone(),
        }
    }

    /// The localized name the window and the HUD show.
    pub fn label(&self, localizer: &Localizer) -> String {
        match self {
            Self::AllOutputs => localizer.text("ui-action-scope-all-outputs"),
            Self::Output(name) => scope_output_label(localizer, name),
        }
    }
}

impl ArrangementChoice {
    /// The untranslated code the copyable report prints.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::IndependentPerOutput => "independent-per-output",
        }
    }

    /// The catalog id of the localized name.
    pub const fn message_id(self) -> tessera_i18n::Message {
        match self {
            Self::Shared => tessera_i18n::ids::UI_ACTION_ARRANGEMENT_SHARED,
            Self::IndependentPerOutput => tessera_i18n::ids::UI_ACTION_ARRANGEMENT_INDEPENDENT,
        }
    }
}
