// SPDX-License-Identifier: GPL-3.0-or-later
//! The core derives the form of the window from the width a library reports, and declares the
//! final size of the window from the screen: a library only reports a width and applies a size.

use tessera_ui::toolkit::layout::{Size, WindowSpec};

#[test]
fn the_window_size_is_the_spec_size_capped_to_the_screen() {
    let spec = WindowSpec::PREFERENCES;
    let big = Size {
        width: spec.width() + 400,
        height: spec.height() + 400,
    };
    assert_eq!(
        spec.fit(big),
        Size {
            width: spec.width(),
            height: spec.height()
        }
    );
    let small = Size {
        width: WindowSpec::PREFERENCES.compact_width() - 80,
        height: spec.min_height(),
    };
    assert_eq!(spec.fit(small), small);
    let mixed = Size {
        width: spec.width() + 1,
        height: 500,
    };
    assert_eq!(
        spec.fit(mixed),
        Size {
            width: spec.width(),
            height: 500
        }
    );
}

#[test]
fn the_page_column_maximum_is_the_prototype_column() {
    use tessera_ui::toolkit::design_values::DesignValues;
    use tessera_ui::toolkit::names::Measure;
    assert_eq!(DesignValues::metric(Measure::PageColumnMaxWidth), Some(704));
}
