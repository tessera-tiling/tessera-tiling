// SPDX-License-Identifier: GPL-3.0-or-later
//! The bounds a shell extension's indicator menu must stay within.

use tessera_ui::tray::{IndicatorEntry, IndicatorExcess, IndicatorLimits};

const LIMITS: IndicatorLimits = IndicatorLimits {
    max_items: 4,
    max_depth: 2,
    max_text: 3,
    image_width: 3,
    image_height: 2,
};

#[derive(Clone, Default)]
struct Entry {
    text: &'static str,
    image: Vec<u8>,
    children: Vec<Entry>,
}

impl IndicatorEntry for Entry {
    fn texts(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.text)
    }

    fn image(&self) -> &[u8] {
        &self.image
    }

    fn children(&self) -> &[Self] {
        &self.children
    }
}

fn menu(children: Vec<Entry>) -> Entry {
    Entry {
        children,
        ..Entry::default()
    }
}

fn too_large(limit: &'static str, found: usize) -> Result<(), IndicatorExcess> {
    Err(IndicatorExcess::TooLarge { limit, found })
}

#[test]
fn entries_are_counted_across_every_level() {
    let two = || menu(vec![Entry::default()]);
    assert_eq!(LIMITS.check_menu(&[two(), two()]), Ok(()));
    assert_eq!(
        LIMITS.check_menu(&[two(), two(), Entry::default()]),
        too_large("the entry count", 5)
    );
}

#[test]
fn a_menu_below_the_deepest_level_is_refused() {
    assert_eq!(LIMITS.check_menu(&[menu(vec![Entry::default()])]), Ok(()));
    assert_eq!(
        LIMITS.check_menu(&[menu(vec![menu(vec![Entry::default()])])]),
        too_large("the submenu depth", 3)
    );
}

#[test]
fn a_text_is_bounded_in_characters_at_every_level() {
    let text = |text| {
        menu(vec![Entry {
            text,
            ..Entry::default()
        }])
    };
    assert_eq!(LIMITS.check_menu(&[text("\u{e9}\u{e9}\u{e9}")]), Ok(()));
    assert_eq!(
        LIMITS.check_menu(&[text("four")]),
        too_large("the text length", 4)
    );
}

#[test]
fn an_image_is_empty_or_exactly_the_indicator_size() {
    assert_eq!(LIMITS.check_image(&[]), Ok(()));
    assert_eq!(LIMITS.check_image(&[0; 24]), Ok(()));
    for wrong in [23, 25] {
        assert_eq!(
            LIMITS.check_image(&vec![0; wrong]),
            Err(IndicatorExcess::BadImage)
        );
    }
    let entry = Entry {
        image: vec![0; 4],
        ..Entry::default()
    };
    assert_eq!(LIMITS.check_menu(&[entry]), Err(IndicatorExcess::BadImage));
}
