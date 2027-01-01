// SPDX-License-Identifier: GPL-3.0-or-later
//! The widths of the controls of a row, as the prototype gives them on each system.

use tessera_ui::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;

use crate::adwaita::Libadwaita;
use crate::gtk::XfceGreybird;
use crate::iced::IcedTable;
use crate::macos::AppKitTable;
use crate::qt::QtTable;
use crate::windows::Win32Translation;

/// The value of `name` on each system the prototype draws.
fn on_each_system(name: Measure) -> [(&'static str, u32); 6] {
    [
        ("GNOME", Libadwaita.metric(name)),
        ("KDE", QtTable::REFERENCE.metric(name)),
        ("Xfce", XfceGreybird.metric(name)),
        ("macOS", AppKitTable.metric(name)),
        ("Windows", Win32Translation.metric(name)),
        ("iced", IcedTable.metric(name)),
    ]
}

/// `.mcp-levels button { min-width: 72px }`.
#[test]
fn a_level_has_one_least_width_on_every_system() {
    for (system, width) in on_each_system(Measure::LevelMinWidth) {
        assert_eq!(width, 72, "{system}");
    }
}

/// `input[type=number] { width: 76px }`, and 96 px on Xfce.
#[test]
fn a_number_box_is_as_wide_as_the_prototype_draws_it() {
    for (system, width) in on_each_system(Measure::NumberBoxWidth) {
        let expected = if system == "Xfce" { 96 } else { 76 };
        assert_eq!(width, expected, "{system}");
    }
}

/// The table of KDE is the one that knows the font of the reader.
#[test]
fn the_number_box_of_kde_grows_with_the_font() {
    let width = |body| {
        let table = QtTable {
            body,
            ..QtTable::REFERENCE
        };
        let chrome = table.chrome(&DrawnValues::for_design(Design::Kde));
        chrome
            .into_iter()
            .find_map(|(name, value)| (name == "measureNumericWidth").then_some(value))
    };
    let body = QtTable::REFERENCE.body;
    assert_eq!(width(body), Some(76.0));
    assert_eq!(width(body * 1.5), Some(114.0));
}

/// `input[type=range] { width: 150px }`, in the wide window and in the narrow one.
#[test]
fn a_slider_is_as_wide_as_the_prototype_draws_it_in_both_forms() {
    for name in [
        Measure::SliderWidth,
        Measure::SliderPreferredWidth,
        Measure::SliderNarrowWidth,
    ] {
        for (system, width) in on_each_system(name) {
            assert_eq!(width, 150, "{system} {name:?}");
        }
    }
}
