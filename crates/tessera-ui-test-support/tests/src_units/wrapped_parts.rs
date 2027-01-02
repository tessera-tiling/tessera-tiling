// SPDX-License-Identifier: GPL-3.0-or-later
//! Each fault of the row of the drag modifier is named, and a row without one passes.

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{CycleState, PreferencesModel};
use tessera_ui_test_support::conformance::{drag_row_faults, fill_wrapped_parts, places_line};

fn at(x: i32, y: i32, width: u32) -> Rect {
    Rect::new(x, y, width, 20).expect("a part with a size")
}

#[test]
fn the_link_stands_after_the_keys_or_under_them() {
    let (title, keys) = (at(0, 0, 100), [at(110, 0, 40), at(160, 0, 40)]);
    assert!(drag_row_faults(title, &keys, at(210, 0, 90)).is_empty());
    assert!(drag_row_faults(title, &keys, at(0, 24, 90)).is_empty());
    // Under a title that keeps its keys on the next line, the link may stand beside both.
    let below = [at(0, 24, 40), at(50, 24, 40)];
    assert!(drag_row_faults(title, &below, at(110, 12, 90)).is_empty());

    assert_eq!(drag_row_faults(title, &keys, at(190, 0, 90)).len(), 1);
    assert_eq!(drag_row_faults(title, &keys, at(0, 10, 90)).len(), 3);
}

#[test]
fn a_chord_on_two_lines_is_a_fault() {
    let broken = [at(110, 0, 40), at(0, 24, 40)];
    assert_eq!(
        drag_row_faults(at(0, 0, 100), &broken, at(210, 0, 90)).len(),
        1
    );
    assert_eq!(
        drag_row_faults(at(0, 0, 100), &broken[..1], at(210, 0, 90)).len(),
        1
    );
}

#[test]
fn the_filled_model_uses_the_layout_in_every_area() {
    for locale in tessera_i18n::shipped_locales() {
        let words = Localizer::with_locale(locale);
        let mut model = PreferencesModel::new(&words);
        fill_wrapped_parts(&mut model);
        let shown = CycleState::new(&model, &words)
            .in_use_text(model.selected_layout)
            .map(|line| line.resolve(&words));
        assert_eq!(shown, Some(places_line(&words)), "{locale}");
    }
}
