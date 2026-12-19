// SPDX-License-Identifier: GPL-3.0-or-later
//! Named layout presets the user saved: one layout with its options and slot.

use std::collections::BTreeMap;

use crate::layout::LayoutId;

/// Named workspace layout preset capturing layout algorithm, ratio, main pane count,
/// and optional per-area split ratios / weights.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LayoutPreset {
    #[serde(with = "layout_id_serde")]
    pub layout: LayoutId,
    pub main_pane_ratio: f64,
    pub main_pane_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bsp_splits: Vec<u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weights: Vec<u16>,
}

/// Session store of named layout presets, keyed by preset name.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PresetStore(BTreeMap<String, LayoutPreset>);

impl PresetStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn save(&mut self, name: impl Into<String>, preset: LayoutPreset) {
        self.0.insert(name.into(), preset);
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&LayoutPreset> {
        self.0.get(name)
    }

    pub fn delete(&mut self, name: &str) -> bool {
        self.0.remove(name).is_some()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &LayoutPreset)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

mod layout_id_serde {
    use crate::layout::LayoutId;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(layout: &LayoutId, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(layout.key())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<LayoutId, D::Error> {
        let key = String::deserialize(deserializer)?;
        LayoutId::from_key(&key).ok_or_else(|| Error::custom(format!("unknown layout {key:?}")))
    }
}
