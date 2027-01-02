// SPDX-License-Identifier: GPL-3.0-or-later
//! Every numeric setting is validated by the UI with the bounds
//! `tessera-settings` declares: the min and the max are accepted, the values just outside
//! are rejected. A key without a UI validator fails the test.

use tessera_settings::{UNSIGNED_KEYS, float_bounds, unsigned_bounds};
use tessera_ui::preferences::edit::number_bounds;
use tessera_ui::{NumericField, parse_numeric, parse_resize_step};

type Accepts = Box<dyn Fn(&str) -> bool>;

/// The UI validator of an unsigned key: the numeric field or slider that edits it.
fn unsigned_validator(key: &str) -> Option<Accepts> {
    let field = match key {
        "screen-padding-top"
        | "screen-padding-right"
        | "screen-padding-bottom"
        | "screen-padding-left" => Some(NumericField::Padding),
        "small-window-size" => Some(NumericField::SmallWindowThreshold),
        _ => None,
    };
    if let Some(field) = field {
        return Some(Box::new(move |text| parse_numeric(field, text).is_ok()));
    }
    let id = match key {
        "window-margin-size" => "tiling.gap",
        "window-minimum-width" => "layouts.min-width",
        "window-minimum-height" => "layouts.min-height",
        "window-max-count" => "layouts.max-count",
        "hud-duration-ms" => "application.hud-duration",
        "centered-max-width-percent" => "layouts.centered-max-width",
        "adaptive-column-min-width-mm" => "layouts.adaptive-min-column",
        _ => return None,
    };
    let (low, high) = number_bounds(id)?;
    Some(Box::new(move |text| {
        text.parse::<u32>()
            .is_ok_and(|value| (low..=high).contains(&value))
    }))
}

#[test]
fn ui_validation_matches_the_settings_bounds() {
    for key in UNSIGNED_KEYS {
        let accepts =
            unsigned_validator(key).unwrap_or_else(|| panic!("`{key}` has no UI validator"));
        let (min, max) = unsigned_bounds(key).expect("an unsigned key has bounds");
        let (min, max) = (u64::from(min), u64::from(max));
        assert!(accepts(&min.to_string()), "{key} rejects min {min}");
        assert!(accepts(&max.to_string()), "{key} rejects max {max}");
        if min > 0 {
            let below = (min - 1).to_string();
            assert!(!accepts(&below), "{key} accepts {below}");
        }
        let above = (max + 1).to_string();
        assert!(!accepts(&above), "{key} accepts {above}");
    }
    let (min, max) = float_bounds("window-resize-step").expect("the resize step has bounds");
    assert_eq!(parse_resize_step(&min.to_string()), Some(min));
    assert_eq!(parse_resize_step(&max.to_string()), Some(max));
    assert_eq!(parse_resize_step(&format!("{}.99", min - 1.0)), None);
    assert_eq!(parse_resize_step(&format!("{max}.01")), None);
}
