// SPDX-License-Identifier: GPL-3.0-or-later
//! Layouts remembered per output and per global workspace, stored in the
//! [`OUTPUT_LAYOUTS_KEY`] and [`WORKSPACE_LAYOUTS_KEY`] extensions.
//!
//! Malformed-value contract, shared by every writer here:
//!
//! - No `set_*` call replaces, forgets or removes an unreadable entry, not
//!   even of its own key (the output, the workspace, the per-output entry or
//!   the output's split list it names): it returns [`MalformedExtension`] and
//!   the stored value survives byte for byte until the user fixes the file by
//!   hand. Readable entries are edited normally and neighbouring keys are
//!   never touched.
//! - A container that cannot hold the write (the extension itself, a
//!   workspace entry, or its `outputs`, `bsp-splits` or `bsp-flipped` field) is never
//!   replaced either, with the same result.

mod bsp;
mod decode;
mod desktops;
mod encode;
mod entries;
mod monitors;
mod output;
mod renumber;
mod validate;

use crate::error::shown;
use crate::{ConfigDiagnostic, OUTPUT_LAYOUTS_KEY, RawValue, WORKSPACE_LAYOUTS_KEY};

pub(crate) use bsp::drop_strip_weights;
pub use desktops::MAX_DESKTOPS;
pub use entries::WorkspaceLayoutEntry;
pub use monitors::{MonitorNames, overlay_for_monitors};
pub(crate) use validate::{unsupported_fields, validate};

/// A layout extension whose stored value cannot be read or updated safely.
/// The value is kept as it is and nothing is stored, so the setter cannot
/// tell the caller "nothing changed": the caller must report it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("the stored `{key}` value is malformed and was kept as it is")]
pub struct MalformedExtension {
    /// The configuration key holding the malformed value.
    pub key: &'static str,
}

const OUTPUT_LAYOUTS_MALFORMED: MalformedExtension = MalformedExtension {
    key: OUTPUT_LAYOUTS_KEY,
};
const WORKSPACE_LAYOUTS_MALFORMED: MalformedExtension = MalformedExtension {
    key: WORKSPACE_LAYOUTS_KEY,
};

const ENTRY_LAYOUT_FIELD: &str = "layout";
const ENTRY_RATIO_FIELD: &str = "main-pane-ratio";
const ENTRY_COUNT_FIELD: &str = "main-pane-count";
const ENTRY_CUSTOM_FIELD: &str = "custom-layout";
const ENTRY_OUTPUTS_FIELD: &str = "outputs";
const ENTRY_BSP_SPLITS_FIELD: &str = "bsp-splits";
const ENTRY_BSP_FLIPPED_FIELD: &str = "bsp-flipped";

/// Why a stored workspace layout entry cannot be read. The variants carry
/// data, never prose: each one names a catalog message.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum LayoutReason {
    /// The workspace key is not a number.
    #[error("workspace index is not a number")]
    WorkspaceIndexNotNumber,
    /// A layout key this build does not provide.
    #[error("unknown layout `{layout}`")]
    UnknownLayout {
        /// The stored layout key.
        layout: String,
    },
    /// The mapping has no `layout`, or it is not a layout key.
    #[error("`layout` is missing or not a layout key")]
    LayoutMissing,
    /// `main-pane-ratio` is not a number in range.
    #[error("`main-pane-ratio` must be a number in range, got {got:?}")]
    RatioOutOfRange {
        /// The value found.
        got: RawValue,
    },
    /// `main-pane-count` is not an integer of at least 1.
    #[error("`main-pane-count` must be an integer of at least 1, got {got:?}")]
    CountBelowOne {
        /// The value found.
        got: RawValue,
    },
    /// An entry is neither a layout key nor a mapping.
    #[error("expected a layout key or mapping, got {got:?}")]
    NotKeyOrMapping {
        /// The value found.
        got: RawValue,
    },
    /// `outputs` is not a mapping of output names.
    #[error("`outputs` must map output names to layouts, got {got:?}")]
    OutputsNotMapping {
        /// The value found.
        got: RawValue,
    },
    /// `bsp-splits` is not a mapping of output names.
    #[error("`bsp-splits` must map output names to split positions, got {got:?}")]
    SplitsNotMapping {
        /// The value found.
        got: RawValue,
    },
    /// A split list holds something other than integers in its range.
    #[error("split positions must be integers from {low} to {high}, got {got:?}")]
    SplitsOutOfRange {
        /// Inclusive lower bound.
        low: u16,
        /// Inclusive upper bound.
        high: u16,
        /// The value found.
        got: RawValue,
    },
    /// `bsp-flipped` is not a mapping of output names to lists of booleans.
    #[error("`bsp-flipped` must map output names to lists of true and false, got {got:?}")]
    FlipsUnreadable {
        /// The value found.
        got: RawValue,
    },
}

impl LayoutReason {
    /// Fluent message id of the reason.
    pub fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::WorkspaceIndexNotNumber => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_WORKSPACE_INDEX,
            Self::UnknownLayout { .. } => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_UNKNOWN,
            Self::LayoutMissing => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_MISSING,
            Self::RatioOutOfRange { .. } => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_RATIO,
            Self::CountBelowOne { .. } => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_COUNT,
            Self::NotKeyOrMapping { .. } => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_SHAPE,
            Self::OutputsNotMapping { .. } => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_OUTPUTS_SHAPE,
            Self::SplitsNotMapping { .. } => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_SPLITS_SHAPE,
            Self::SplitsOutOfRange { .. } => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_SPLITS_RANGE,
            Self::FlipsUnreadable { .. } => tessera_i18n::ids::ERROR_CONFIG_LAYOUT_FLIPS_SHAPE,
        }
    }

    /// Named Fluent variables of the message, empty when it has none.
    fn args(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::WorkspaceIndexNotNumber | Self::LayoutMissing => Vec::new(),
            Self::UnknownLayout { layout } => vec![("layout", layout.clone())],
            Self::RatioOutOfRange { got }
            | Self::CountBelowOne { got }
            | Self::NotKeyOrMapping { got }
            | Self::OutputsNotMapping { got }
            | Self::SplitsNotMapping { got }
            | Self::FlipsUnreadable { got } => vec![("got", shown(got))],
            Self::SplitsOutOfRange { low, high, got } => vec![
                ("low", low.to_string()),
                ("high", high.to_string()),
                ("got", shown(got)),
            ],
        }
    }
}

/// A [`LayoutReason`] and where in the stored extension it was found.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("{}: {}", self.path(), .reason)]
pub struct LayoutProblem {
    workspace: Option<String>,
    within: Option<String>,
    /// What is wrong.
    pub reason: LayoutReason,
}

impl LayoutProblem {
    pub(super) fn new(reason: LayoutReason) -> Self {
        Self {
            workspace: None,
            within: None,
            reason,
        }
    }

    pub(super) fn in_workspace(self, workspace: &str) -> Self {
        Self {
            workspace: Some(workspace.to_owned()),
            ..self
        }
    }

    /// Places the problem at `segments` below its workspace entry.
    pub(super) fn within(self, segments: &[&str]) -> Self {
        Self {
            within: Some(segments.join(".")),
            ..self
        }
    }

    /// The configuration path of the offending value, as the unsupported-key
    /// diagnostics spell it.
    pub fn path(&self) -> String {
        let mut path = WORKSPACE_LAYOUTS_KEY.to_owned();
        if let Some(workspace) = &self.workspace {
            path.push('[');
            path.push_str(workspace);
            path.push(']');
        }
        if let Some(within) = &self.within {
            path.push('.');
            path.push_str(within);
        }
        path
    }

    /// The load diagnostic: the reason's catalog id on the extension key, with
    /// the path of the offending value as its untranslated detail.
    pub(crate) fn diagnostic(&self) -> ConfigDiagnostic {
        ConfigDiagnostic {
            code: self.reason.message_id().as_str().to_owned(),
            field: Some(WORKSPACE_LAYOUTS_KEY.to_owned()),
            detail: self.path(),
            args: self.reason.args(),
        }
    }
}
