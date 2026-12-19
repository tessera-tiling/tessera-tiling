// SPDX-License-Identifier: GPL-3.0-or-later
//! Floating rules as the preferences window edits them.

use std::collections::BTreeMap;

/// One `floating` entry: an application identifier, optionally narrowed to
/// window titles.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FloatingBundle {
    /// Application identifier, for example `com.apple.Safari`.
    pub bundle_id: String,
    /// Window titles that float while the application stays tiled. Empty means
    /// the whole application floats (or stays tiled for a blacklist entry).
    pub window_titles: Vec<String>,
    /// Whether the rule applies to new windows. Absent in the file means
    /// enabled; only a disabled rule writes `enabled: false`.
    pub enabled: bool,
    /// Open matching tiled windows directly in the main pane.
    pub open_in_main: bool,
    /// Pin matching windows across all workspaces.
    pub sticky: bool,
    /// Open matching windows in real OS fullscreen (refused without the
    /// backend capability, never silently maximized).
    pub open_fullscreen: bool,
    /// Optional initial floating geometry in work-area percentages.
    pub float_placement: Option<tessera_core::rules::FloatPlacement>,
}

impl FloatingBundle {
    /// Creates an enabled floating bundle rule for `bundle_id` with default extensions.
    pub fn new(bundle_id: impl Into<String>) -> Self {
        Self {
            bundle_id: bundle_id.into(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }
    }
}

/// A stored value the window never reads: it only carries it back to the
/// store, which gave it. Same shape as the store's own value tree, so a round
/// trip changes nothing.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum StoredValue {
    Null,
    Bool(bool),
    Integer(i64),
    Unsigned(u64),
    Float(f64),
    String(String),
    Sequence(Vec<StoredValue>),
    Mapping(BTreeMap<String, StoredValue>),
}

/// A floating rule that was removed, keeping its stored template intact for
/// restoration or a safe transactional save.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RemovedFloatingRule {
    /// The decoded floating bundle that was removed.
    pub bundle: FloatingBundle,
    /// The template entry the store held for the rule, if any.
    pub template: Option<StoredValue>,
    /// The index from which the rule was removed.
    pub index: usize,
}
