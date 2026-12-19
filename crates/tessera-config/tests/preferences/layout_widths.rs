// SPDX-License-Identifier: GPL-3.0-or-later
//! `centered-max-width-percent` and `adaptive-column-min-width-mm`: the widths
//! the centered and adaptive-columns layouts use. A value in range is read, a
//! value outside it is reported, kept in the file and read as the default.

use crate::support::TempConfig;

use tessera_config::ConfigDiagnostic;
use tessera_settings::{
    ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT, CENTERED_MAX_WIDTH_PERCENT_DEFAULT, Preferences,
};

const UNKNOWN_CHOICE_ID: &str = "error-config-unknown-preference-value";

fn read(text: &str) -> (Preferences, Vec<ConfigDiagnostic>) {
    let (config, diagnostics) = TempConfig::with(text).load();
    (config.preferences().unwrap(), diagnostics)
}

#[test]
fn an_absent_key_reads_the_default() {
    let (prefs, diagnostics) = read("window-resize-step: 10\n");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        prefs.centered_max_width_percent,
        CENTERED_MAX_WIDTH_PERCENT_DEFAULT
    );
    assert_eq!(
        prefs.adaptive_column_min_width_mm,
        ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT
    );
}

#[test]
fn a_value_in_range_is_read() {
    let (prefs, diagnostics) =
        read("centered-max-width-percent: 30\nadaptive-column-min-width-mm: 800\n");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(prefs.centered_max_width_percent, 30);
    assert_eq!(prefs.adaptive_column_min_width_mm, 800);
}

#[test]
fn a_value_out_of_range_is_reported_and_read_as_the_default() {
    for (key, text) in [
        ("centered-max-width-percent", "29"),
        ("centered-max-width-percent", "101"),
        ("adaptive-column-min-width-mm", "149"),
        ("adaptive-column-min-width-mm", "801"),
    ] {
        let (prefs, diagnostics) = read(&format!("{key}: {text}\nwindow-resize-step: 10\n"));
        assert_eq!(
            diagnostics,
            [ConfigDiagnostic {
                code: UNKNOWN_CHOICE_ID.to_owned(),
                field: Some(key.to_owned()),
                detail: text.to_owned(),
                args: Vec::new(),
            }],
            "{key}: {text}"
        );
        assert_eq!(prefs.window_resize_step, 10.0, "{key}: {text}");
        assert_eq!(
            prefs.centered_max_width_percent,
            CENTERED_MAX_WIDTH_PERCENT_DEFAULT
        );
        assert_eq!(
            prefs.adaptive_column_min_width_mm,
            ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT
        );
    }
}
