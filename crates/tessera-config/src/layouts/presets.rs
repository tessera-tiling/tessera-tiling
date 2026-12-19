// SPDX-License-Identifier: GPL-3.0-or-later
//! Named layout preset persistence under the [`PRESETS_KEY`] configuration key.

use tessera_core::{LayoutPreset, PresetStore};

use crate::{AppConfig, PRESETS_KEY, RawValue};

impl AppConfig {
    /// Decodes the saved named layout presets from `presets:`.
    ///
    /// Malformed entries are skipped without failing configuration load.
    #[must_use]
    pub fn presets(&self) -> PresetStore {
        let Some(raw) = self.extra.get(PRESETS_KEY) else {
            return PresetStore::default();
        };
        let Ok(value) = serde_json::to_value(raw) else {
            return PresetStore::default();
        };
        serde_json::from_value(value).unwrap_or_default()
    }

    /// Writes `presets` into `AppConfig::extra` under [`PRESETS_KEY`], removing
    /// the key when `presets` is empty.
    pub fn set_presets(&mut self, presets: &PresetStore) {
        if presets.is_empty() {
            self.extra.remove(PRESETS_KEY);
            return;
        }
        if let Ok(value) = serde_json::to_value(presets)
            && let Ok(raw) = serde_json::from_value::<RawValue>(value)
        {
            self.extra.insert(PRESETS_KEY.to_owned(), raw);
        }
    }

    /// Saves or overwrites one named preset in `presets:`.
    pub fn save_preset(&mut self, name: impl Into<String>, preset: LayoutPreset) {
        let mut store = self.presets();
        store.save(name, preset);
        self.set_presets(&store);
    }

    /// Removes one named preset from `presets:`, returning `true` if it existed.
    pub fn delete_preset(&mut self, name: &str) -> bool {
        let mut store = self.presets();
        let removed = store.delete(name);
        if removed {
            self.set_presets(&store);
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use tessera_core::LayoutPreset;
    use tessera_core::layout::LayoutId;

    use crate::{load_config, save_config};

    #[test]
    fn presets_round_trip_through_yaml_without_diagnostics() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        let mut config = crate::AppConfig::default();
        config.save_preset(
            "dev",
            LayoutPreset {
                layout: LayoutId::Wide,
                main_pane_ratio: 0.6,
                main_pane_count: 2,
                bsp_splits: vec![400, 600],
                weights: vec![500, 500],
            },
        );
        save_config(&path, &config).unwrap();
        let (reloaded, diagnostics) = load_config(&path).unwrap();
        assert!(diagnostics.is_empty(), "diagnostics: {diagnostics:?}");
        let loaded = reloaded.presets();
        let preset = loaded.get("dev").expect("preset should round-trip");
        assert_eq!(preset.layout, LayoutId::Wide);
        assert_eq!(preset.main_pane_count, 2);
        assert_eq!(preset.bsp_splits, vec![400, 600]);
    }
}
