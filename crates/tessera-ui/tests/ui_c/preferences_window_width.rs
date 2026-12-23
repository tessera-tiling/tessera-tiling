// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::{PreferencesWindowPolicy, window_width};
use tessera_ui::toolkit::layout::{Resize, Size, WindowSpec};

#[test]
fn preferences_window_is_non_maximizable_and_locked_to_nominal_width() {
    let spec = WindowSpec::PREFERENCES;
    assert_eq!(spec.width(), 1120);
    assert!(!spec.maximizable());
    assert!(!spec.fullscreenable());
    assert_eq!(spec.resize(), Resize::Vertical);
}

#[test]
fn wide_work_area_caps_at_the_preferred_width() {
    let width = WindowSpec::PREFERENCES.width();
    assert_eq!(window_width(width + 200), width);
    let policy = PreferencesWindowPolicy::for_work_area(Size {
        width: width + 800,
        height: 1080,
    });
    assert!(!policy.maximizable);
    assert!(!policy.fullscreenable);
    assert_eq!(policy.resize, Resize::Vertical);
    assert_eq!(policy.fixed_width, width);
}

#[test]
fn narrower_work_area_caps_the_width_to_it() {
    let width = WindowSpec::PREFERENCES.width();
    assert_eq!(window_width(width - 120), width - 120);
    let policy = PreferencesWindowPolicy::for_work_area(Size {
        width: width - 120,
        height: 700,
    });
    assert_eq!(policy.fixed_width, width - 120);
}

#[test]
fn narrow_work_area_stays_compact() {
    let (compact, tight) = (
        WindowSpec::PREFERENCES.compact_width(),
        WindowSpec::PREFERENCES.tight_width(),
    );
    assert!(window_width(tight) <= compact);
}
