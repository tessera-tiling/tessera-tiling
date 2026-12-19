// SPDX-License-Identifier: GPL-3.0-or-later
//! Explicit caller overrides, the highest precedence layer, and the document
//! to save once they are taken back out.

use crate::AppConfig;

/// The override fields, handed to the macro `$m` by name; `ConfigOverrides` lists them too.
macro_rules! override_fields {
    ($m:ident) => {
        $m!(
            window_margins,
            window_margin_size,
            tiling_enabled,
            window_max_count
        )
    };
}

impl AppConfig {
    /// Applies explicit caller overrides, the highest precedence layer.
    ///
    /// Only `Some` fields win; `None` leaves the value loaded from the file.
    pub fn apply_overrides(&mut self, overrides: &ConfigOverrides) {
        macro_rules! apply {
            ($($field:ident),+) => {$(
                if let Some(value) = overrides.$field {
                    self.$field = value;
                }
            )+};
        }
        override_fields!(apply);
    }

    /// The document to write back: this in-memory configuration with every
    /// field `overrides` sets put back to its value in `file`, the configuration
    /// the file held before the overrides were applied.
    ///
    /// A field the session changed since (it no longer holds the overridden
    /// value) is a user choice and is kept, so only the command line's values
    /// stay out of the file.
    pub fn without_overrides(&self, overrides: &ConfigOverrides, file: &AppConfig) -> AppConfig {
        let mut overridden = file.clone();
        overridden.apply_overrides(overrides);
        let mut document = self.clone();
        macro_rules! restore {
            ($($field:ident),+) => {$(
                if overrides.$field.is_some() && self.$field == overridden.$field {
                    document.$field.clone_from(&file.$field);
                }
            )+};
        }
        override_fields!(restore);
        document
    }
}

/// Explicit configuration overrides, the highest precedence layer.
///
/// Callers build this from their own sources (a CLI flag, an environment
/// variable, a test) and hand it to [`AppConfig::apply_overrides`]; this crate
/// deliberately invents no command line of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigOverrides {
    /// Overrides `window-margins`.
    pub window_margins: Option<bool>,
    /// Overrides `window-margin-size`.
    pub window_margin_size: Option<u32>,
    /// Overrides `tiling-enabled`.
    pub tiling_enabled: Option<bool>,
    /// Overrides `window-max-count`.
    pub window_max_count: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_config_tiling_control_overrides() {
        let mut config = AppConfig::default();

        let overrides = ConfigOverrides {
            tiling_enabled: Some(false),
            window_max_count: Some(5),
            ..ConfigOverrides::default()
        };
        config.apply_overrides(&overrides);
        assert!(!config.tiling_enabled);
        assert_eq!(config.window_max_count, 5);
    }

    #[test]
    fn the_saved_document_leaves_out_only_the_values_still_overridden() {
        let file = AppConfig {
            window_max_count: 9,
            ..AppConfig::default()
        };
        let overrides = ConfigOverrides {
            tiling_enabled: Some(false),
            window_max_count: Some(3),
            ..ConfigOverrides::default()
        };
        let mut running = file.clone();
        running.apply_overrides(&overrides);
        // The user turns tiling back on during the run: a choice of theirs.
        running.tiling_enabled = true;
        running.window_margin_size = 12;

        let document = running.without_overrides(&overrides, &file);
        assert_eq!(document.window_max_count, 9);
        assert!(document.tiling_enabled);
        assert_eq!(document.window_margin_size, 12);
    }
}
