// SPDX-License-Identifier: GPL-3.0-or-later
//! `hud-duration-ms`: how long the HUD stays up. Never shorter than 600 ms,
//! never longer than the documented maximum; the default is 1200 ms and a
//! value outside that range is reported, kept in the file and read as the default.

use std::fs;
use std::time::Duration;

use crate::support::TempConfig;

use tessera_config::{AppConfig, ConfigDiagnostic, RawValue, load_config, save_config};
use tessera_settings::{HUD_DURATION_MS_DEFAULT, Preferences};

const UNKNOWN_CHOICE_ID: &str = "error-config-unknown-preference-value";

fn load(
    text: &str,
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    AppConfig,
    Vec<ConfigDiagnostic>,
) {
    let temp = TempConfig::with(text);
    let (config, diagnostics) = temp.load();
    (temp.dir, temp.path, config, diagnostics)
}

#[test]
fn a_document_without_the_key_reads_the_default_and_survives_a_save_without_writing_it() {
    assert_eq!(
        tessera_settings::unsigned_bounds("hud-duration-ms"),
        Some((600, 5000))
    );
    let (_dir, path, mut config, diagnostics) = load("window-resize-step: 10\n");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let default = Duration::from_millis(u64::from(HUD_DURATION_MS_DEFAULT));
    assert_eq!(config.hud_duration(), default);

    let mut prefs = config.preferences().unwrap();
    prefs.mouse_follows_focus = true;
    config.set_preferences(&prefs).unwrap();
    save_config(&path, &config).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("hud-duration-ms"), "{saved}");
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(reloaded.hud_duration(), default);
}

#[test]
fn a_value_in_range_is_read_and_survives_a_round_trip_without_diagnostics() {
    for ms in [600_u32, 601, 2500, 5000] {
        let (_dir, path, mut config, diagnostics) = load(&format!("hud-duration-ms: {ms}\n"));
        assert!(diagnostics.is_empty(), "{ms}: {diagnostics:?}");
        assert_eq!(config.hud_duration(), Duration::from_millis(u64::from(ms)));

        let mut prefs = config.preferences().unwrap();
        prefs.mouse_follows_focus = true;
        config.set_preferences(&prefs).unwrap();
        save_config(&path, &config).unwrap();
        let (reloaded, diagnostics) = load_config(&path).unwrap();
        assert!(diagnostics.is_empty(), "{ms}: {diagnostics:?}");
        assert_eq!(
            reloaded.hud_duration(),
            Duration::from_millis(u64::from(ms))
        );
    }
}

#[test]
fn setting_the_duration_writes_it_and_reads_back() {
    let (_dir, path, mut config, _) = load("");
    let prefs = Preferences {
        hud_duration_ms: 1500,
        ..config.preferences().unwrap()
    };
    config.set_preferences(&prefs).unwrap();
    save_config(&path, &config).unwrap();
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("hud-duration-ms: 1500")
    );
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(reloaded.hud_duration(), Duration::from_millis(1500));
}

#[test]
fn a_value_out_of_range_is_reported_read_as_the_default_and_kept() {
    for (text, detail) in [("599", "599"), ("0", "0"), ("5001", "5001"), ("-1", "-1")] {
        let (_dir, path, mut config, diagnostics) = load(&format!(
            "hud-duration-ms: {text}\nwindow-resize-step: 10\n"
        ));
        assert_eq!(
            diagnostics,
            [ConfigDiagnostic {
                code: UNKNOWN_CHOICE_ID.to_owned(),
                field: Some("hud-duration-ms".to_owned()),
                detail: detail.to_owned(),
                args: Vec::new(),
            }],
            "{text}"
        );
        // Another preference of the same file is not dragged down with it.
        let prefs = config.preferences().unwrap();
        assert_eq!(prefs.window_resize_step, 10.0, "{text}");
        assert_eq!(config.hud_duration(), Duration::from_millis(1200), "{text}");

        let mut prefs = prefs;
        prefs.mouse_follows_focus = true;
        config.set_preferences(&prefs).unwrap();
        save_config(&path, &config).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(
            saved.contains(&format!("hud-duration-ms: {text}\n")),
            "{text}: {saved}"
        );
        let (reloaded, _) = load_config(&path).unwrap();
        assert!(matches!(
            reloaded.extra["hud-duration-ms"],
            RawValue::Integer(_) | RawValue::Unsigned(_)
        ));
    }
}

#[test]
fn a_fractional_value_fails_the_load_like_every_other_typed_preference() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    for text in [
        "hud-duration-ms: 700.5\n",
        "hud-duration-ms: 'abc'\n",
        "hud-duration-ms: null\n",
    ] {
        fs::write(&path, text).unwrap();
        let error = load_config(&path).expect_err(text);
        assert!(
            error.to_string().contains("hud-duration-ms"),
            "{text}: {error}"
        );
    }
}
