// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavioral guards found by manual mutation testing of the persistence,
//! decoding and validation paths: each pins a boundary or a branch that a
//! plausible one-token change would have flipped unnoticed.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use tessera_config::persistence::{SaveRequest, decode_config, save_with};
use tessera_config::{
    AppConfig, ConfigError, InvalidReason, RawValue, save_config, validate_raw_value,
};

fn decode(text: &str) -> Result<AppConfig, ConfigError> {
    decode_config(text, Path::new("config.yml")).map(|(config, _)| config)
}

fn changed() -> AppConfig {
    AppConfig {
        window_margin_size: 7,
        ..AppConfig::default()
    }
}

/// Saves `changed()` over a file holding `text` and returns what it holds then.
fn save_over(text: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    fs::write(&path, text).unwrap();
    save_config(&path, &changed()).unwrap();
    fs::read_to_string(&path).unwrap()
}

#[test]
fn a_path_ending_in_dot_dot_is_refused_for_having_no_file_name() {
    let dir = tempfile::tempdir().unwrap();
    let inner = dir.path().join("inner");
    fs::create_dir(&inner).unwrap();
    fs::write(inner.join("keep.yml"), "window-margin-size: 3\n").unwrap();

    let request = SaveRequest::new(None, &|_| Ok(()));
    let error = save_with(&inner.join(".."), &AppConfig::default(), &request).unwrap_err();

    match error {
        ConfigError::Save { source, .. } => assert_eq!(source.kind(), ErrorKind::InvalidInput),
        other => panic!("expected a Save error, got {other:?}"),
    }
    assert_eq!(
        fs::read_to_string(inner.join("keep.yml")).unwrap(),
        "window-margin-size: 3\n"
    );
}

#[test]
fn a_pixel_count_spelled_as_the_largest_u32_float_is_accepted() {
    let config = decode("window-margin-size: 4294967295.0\n").unwrap();
    assert_eq!(config.window_margin_size, u32::MAX);
    assert!(decode("window-margin-size: 4294967296.0\n").is_err());
    assert!(decode("window-margin-size: 12.5\n").is_err());
}

#[test]
fn a_zero_small_window_size_in_any_spelling_reads_as_the_default() {
    for text in [
        "small-window-size: 0\n",
        "small-window-size: 0.0\n",
        "small-window-size: -0.0\n",
        "small-window-size: -3\n",
        "small-window-size: -3.5\n",
    ] {
        assert_eq!(
            decode(text).unwrap().small_window_size,
            AppConfig::default().small_window_size,
            "{text}"
        );
    }
    assert_eq!(
        decode("small-window-size: 1\n").unwrap().small_window_size,
        1
    );
}

#[test]
fn a_null_known_key_is_refused_not_read_as_its_default() {
    for key in ["tiling-enabled", "window-margins", "layouts", "floating"] {
        let result = decode(&format!("{key}: ~\n"));
        assert!(
            matches!(
                result,
                Err(ConfigError::Invalid {
                    reason: InvalidReason::NullValue,
                    ..
                })
            ),
            "{key}: {result:?}"
        );
    }
}

#[test]
fn schema_bounds_are_inclusive_at_both_ends() {
    let uint = |value: u64| validate_raw_value("hud-duration-ms", &RawValue::Unsigned(value));
    assert!(uint(599).is_err());
    assert!(uint(600).is_ok());
    assert!(uint(5000).is_ok());
    assert!(uint(5001).is_err());

    let float = |value: f64| validate_raw_value("window-resize-step", &RawValue::Float(value));
    assert!(float(0.99).is_err());
    assert!(float(1.0).is_ok());
    assert!(float(100.0).is_ok());
    assert!(float(100.01).is_err());
    assert!(float(f64::NAN).is_err());
    assert!(float(f64::INFINITY).is_err());
}

#[test]
fn a_comment_only_file_keeps_its_comment_and_gains_the_changed_value() {
    assert_eq!(
        save_over("# only a comment\n"),
        "# only a comment\nwindow-margin-size: 7\n"
    );
}

#[test]
fn a_comment_only_file_is_untouched_by_a_save_of_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    fs::write(&path, "# only a comment\n").unwrap();
    save_config(&path, &AppConfig::default()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "# only a comment\n");
}

#[test]
fn a_null_root_without_a_trailing_newline_gives_way_to_the_settings() {
    assert_eq!(save_over("~"), "window-margin-size: 7\n");
    assert_eq!(save_over("null"), "window-margin-size: 7\n");
}

#[test]
fn a_null_root_line_goes_whole_and_leaves_no_blank_line() {
    assert_eq!(save_over("~\n"), "window-margin-size: 7\n");
    assert_eq!(save_over("# kept\n~\n"), "# kept\nwindow-margin-size: 7\n");
}

#[test]
fn a_config_with_the_largest_accepted_pixel_counts_stays_valid() {
    let text = "window-max-count: 4294967295\nwindow-margin-size: 4294967295\n\
                window-minimum-width: 4294967295\nwindow-minimum-height: 4294967295\n\
                small-window-size: 4096\nscreen-padding-top: 4294967295\n\
                screen-padding-right: 4294967295\nscreen-padding-bottom: 4294967295\n\
                screen-padding-left: 4294967295\n";
    decode(text).unwrap();
    for key in [
        "window-max-count",
        "window-margin-size",
        "window-minimum-width",
        "window-minimum-height",
        "small-window-size",
        "screen-padding-top",
        "screen-padding-right",
        "screen-padding-bottom",
        "screen-padding-left",
    ] {
        let (_, max) = tessera_settings::limits::unsigned_bounds(key).unwrap();
        validate_raw_value(key, &RawValue::Unsigned(u64::from(max))).unwrap();
    }
    assert!(
        validate_raw_value("small-window-size", &RawValue::Unsigned(4097)).is_err(),
        "small-window-size above its 4096 px cap must be rejected"
    );
}
