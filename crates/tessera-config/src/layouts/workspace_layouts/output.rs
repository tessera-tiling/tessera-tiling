// SPDX-License-Identifier: GPL-3.0-or-later
//! Layouts remembered per output, outside any workspace.

use std::collections::BTreeMap;

use tessera_core::layout::LayoutId;

use super::{MalformedExtension, OUTPUT_LAYOUTS_MALFORMED};
use crate::{AppConfig, OUTPUT_LAYOUTS_KEY, RawValue};

impl AppConfig {
    /// Layouts chosen per output for `IndependentPerOutput`, keyed by the
    /// backend output name (for example `HDMI-1`).
    ///
    /// Entries whose layout key Tessera does not implement are skipped here but
    /// stay in the stored document, so a newer configuration is never damaged
    /// by an older build.
    pub fn output_layouts(&self) -> BTreeMap<String, LayoutId> {
        match self.extra.get(OUTPUT_LAYOUTS_KEY) {
            Some(RawValue::Mapping(entries)) => entries
                .iter()
                .filter_map(|(output, value)| match value {
                    RawValue::String(key) => {
                        crate::codec::stored_layout(key).map(|layout| (output.clone(), layout))
                    }
                    _ => None,
                })
                .collect(),
            _ => BTreeMap::new(),
        }
    }

    /// Records the layout chosen for `output`, touching no other entry.
    ///
    /// Returns whether the stored document changed. An unreadable entry of
    /// `output` itself is never replaced: it is kept as it is and the error
    /// is returned, until the user fixes the file. A stored value that is not
    /// a mapping is malformed in the same way.
    pub fn set_output_layout(
        &mut self,
        output: &str,
        layout: LayoutId,
    ) -> Result<bool, MalformedExtension> {
        let key = layout.key();
        let slot = self
            .extra
            .entry(OUTPUT_LAYOUTS_KEY.to_owned())
            .or_insert_with(|| RawValue::Mapping(BTreeMap::new()));
        let RawValue::Mapping(entries) = slot else {
            return Err(OUTPUT_LAYOUTS_MALFORMED);
        };
        if entries.get(output).is_some_and(
            |value| !matches!(value, RawValue::String(key) if crate::codec::stored_layout(key).is_some()),
        ) {
            return Err(OUTPUT_LAYOUTS_MALFORMED);
        }
        if matches!(entries.get(output), Some(RawValue::String(current)) if current == key) {
            return Ok(false);
        }
        entries.insert(output.to_owned(), RawValue::String(key.to_owned()));
        Ok(true)
    }
}
