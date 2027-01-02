// SPDX-License-Identifier: GPL-3.0-or-later
//! The ranges the preferences accept: the ends are valid, the values just outside are refused.

use tessera_core::window_limit::{SMALL_WINDOW_SIZE_MAX, SMALL_WINDOW_SIZE_MIN};
use tessera_settings::{
    HUD_DURATION_KEY, HUD_DURATION_MS_MAX, HUD_DURATION_MS_MIN, InvalidPreferenceKind, Preferences,
    UNSIGNED_KEYS, WINDOW_RESIZE_STEP_KEY, WINDOW_RESIZE_STEP_MAX, WINDOW_RESIZE_STEP_MIN,
    float_bounds, unsigned_bounds,
};

fn with_step(window_resize_step: f64) -> Preferences {
    Preferences {
        window_resize_step,
        ..Preferences::default()
    }
}

#[test]
fn the_default_preferences_are_valid() {
    assert_eq!(Preferences::default().validate(), Ok(()));
}

#[test]
fn a_resize_step_at_either_end_is_valid() {
    for step in [WINDOW_RESIZE_STEP_MIN, WINDOW_RESIZE_STEP_MAX] {
        assert_eq!(with_step(step).validate(), Ok(()), "{step}");
    }
}

#[test]
fn a_resize_step_outside_its_range_or_not_finite_is_refused() {
    for step in [
        WINDOW_RESIZE_STEP_MIN - 0.01,
        WINDOW_RESIZE_STEP_MAX + 0.01,
        f64::NAN,
        f64::INFINITY,
    ] {
        let error = with_step(step).validate().unwrap_err();
        assert_eq!(error.key, WINDOW_RESIZE_STEP_KEY, "{step}");
        assert_eq!(
            error.kind,
            InvalidPreferenceKind::NotAFinitePercentageInRange {
                min: WINDOW_RESIZE_STEP_MIN,
                max: WINDOW_RESIZE_STEP_MAX,
            }
        );
    }
}

#[test]
fn a_hud_duration_outside_its_range_is_refused_and_the_ends_are_valid() {
    for ms in [HUD_DURATION_MS_MIN, HUD_DURATION_MS_MAX] {
        let preferences = Preferences {
            hud_duration_ms: ms,
            ..Preferences::default()
        };
        assert_eq!(preferences.validate(), Ok(()), "{ms}");
    }
    for ms in [HUD_DURATION_MS_MIN - 1, HUD_DURATION_MS_MAX + 1] {
        let preferences = Preferences {
            hud_duration_ms: ms,
            ..Preferences::default()
        };
        let error = preferences.validate().unwrap_err();
        assert_eq!(error.key, HUD_DURATION_KEY, "{ms}");
        assert_eq!(
            error.kind,
            InvalidPreferenceKind::NotANumberInRange {
                min: HUD_DURATION_MS_MIN,
                max: HUD_DURATION_MS_MAX,
            }
        );
    }
}

#[test]
fn every_unsigned_key_has_ordered_bounds_and_other_keys_have_none() {
    for key in UNSIGNED_KEYS {
        let (min, max) = unsigned_bounds(key).unwrap_or_else(|| panic!("`{key}` has no bounds"));
        assert!(min <= max, "{key}: {min} > {max}");
        assert_eq!(float_bounds(key), None, "{key}");
    }
    assert_eq!(unsigned_bounds(WINDOW_RESIZE_STEP_KEY), None);
    assert_eq!(unsigned_bounds("no-such-key"), None);
    assert_eq!(
        unsigned_bounds(HUD_DURATION_KEY),
        Some((HUD_DURATION_MS_MIN, HUD_DURATION_MS_MAX))
    );
}

#[test]
fn small_window_size_uses_core_maximum() {
    assert_eq!(
        unsigned_bounds("small-window-size"),
        Some((SMALL_WINDOW_SIZE_MIN, SMALL_WINDOW_SIZE_MAX))
    );
}

#[test]
fn the_resize_step_has_float_bounds() {
    assert_eq!(
        float_bounds(WINDOW_RESIZE_STEP_KEY),
        Some((WINDOW_RESIZE_STEP_MIN, WINDOW_RESIZE_STEP_MAX))
    );
    assert_eq!(float_bounds("no-such-key"), None);
}

#[test]
fn the_layout_width_settings_accept_their_ends_and_refuse_the_values_just_outside() {
    use tessera_settings::{
        ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY, CENTERED_MAX_WIDTH_PERCENT_KEY, Preferences,
    };
    let defaults = Preferences::default();
    assert_eq!(defaults.centered_max_width_percent, 60);
    assert_eq!(defaults.adaptive_column_min_width_mm, 300);
    for (key, min, max) in [
        (CENTERED_MAX_WIDTH_PERCENT_KEY, 30, 100),
        (ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY, 150, 800),
    ] {
        assert_eq!(unsigned_bounds(key), Some((min, max)), "{key}");
        let with = |value| {
            let mut preferences = Preferences::default();
            if key == CENTERED_MAX_WIDTH_PERCENT_KEY {
                preferences.centered_max_width_percent = value;
            } else {
                preferences.adaptive_column_min_width_mm = value;
            }
            preferences.validate()
        };
        assert_eq!(with(min), Ok(()), "{key}");
        assert_eq!(with(max), Ok(()), "{key}");
        for refused in [min - 1, max + 1] {
            let error = with(refused).unwrap_err();
            assert_eq!(error.key, key, "{refused}");
            assert_eq!(
                error.kind,
                InvalidPreferenceKind::NotANumberInRange { min, max },
                "{refused}"
            );
        }
    }
}
