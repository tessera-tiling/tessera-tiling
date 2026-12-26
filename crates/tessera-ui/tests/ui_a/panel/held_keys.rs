// SPDX-License-Identifier: GPL-3.0-or-later
//! The keys to hold stand apart from everything else of their band.
use super::{LOCALES, panel};
use tessera_ui::panel::{Cell, Held};

fn meet(a: &Cell, b: &Cell) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// The held keys stand left of the cards and of the columns, which start at x = 174.
#[test]
fn the_held_keys_stay_left_of_the_cards_and_columns() {
    let mut faults = vec![];
    for locale in LOCALES {
        let panel = panel(locale);
        let scene = panel.scene(&[]);
        for (i, a) in scene.cells.iter().enumerate() {
            for b in &scene.cells[i + 1..] {
                let caps = a.radius == 8 && a.x < 174 && !a.edit && a.y > 50;
                if caps && b.x >= 174 && b.height < 200 && meet(a, b) {
                    faults.push(format!(
                        "{locale}: key {:?} x {}..{} is under {:?} at x {}",
                        a.text,
                        a.x,
                        a.x + a.width,
                        if b.text.is_empty() { "a card" } else { &b.text },
                        b.x
                    ));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}\n{}", faults.len(), faults.join("\n"));
}

/// Keys that do not fit beside each other take another row, above the hint and the next band.
#[test]
fn four_held_keys_cover_nothing() {
    for locale in LOCALES {
        let mut panel = panel(locale);
        for band in &mut panel.bands {
            band.modifiers = ["Strg", "Alt", "Umschalt", "Super"]
                .map(str::to_owned)
                .into();
            band.columns = Default::default();
        }
        panel.bands[1].cards.clear();
        panel.bands[1].columns[0] = vec![panel.bands[0].cards[0].clone()];
        let cells = panel.scene(&[]).cells;
        let texts: Vec<_> = cells.iter().filter(|c| !c.text.is_empty()).collect();
        for (i, a) in texts.iter().enumerate() {
            for b in &texts[i + 1..] {
                assert!(!meet(a, b), "{locale}: {:?} covers {:?}", a.text, b.text);
            }
        }
    }
}

/// Only the keys to press of the other bands go dim. The keys to hold keep the pair of the accent,
/// the other way round while they are down, and one key of a longer combination changes nothing.
#[rstest::rstest]
#[case::blue([10, 132, 255])]
#[case::mid_blue([53, 132, 228])]
#[case::yellow([255, 236, 0])]
#[case::white([255; 3])]
#[case::black([0; 3])]
fn the_keys_to_hold_stay_readable_whatever_is_held(#[case] accent: [u8; 3]) {
    let mut panel = panel("en");
    panel.paint_with(accent);
    let idle = panel.scene(&[]);
    let (fill, ink) = (panel.fill, panel.ink);
    let is_key = |text: &String| panel.bands.iter().any(|band| band.modifiers.contains(text));
    for band in &panel.bands {
        let mut lit = panel.clone();
        lit.held = band.chord;
        let mut down = 0;
        for (cell, before) in lit.scene(&[]).cells.iter().zip(&idle.cells) {
            if cell.x >= 166 {
                continue;
            }
            if !is_key(&cell.text) {
                assert_eq!(cell, before, "only the keys change on the left");
                continue;
            }
            let pair = (cell.fill.expect("a key has a face"), cell.ink);
            assert!([(fill, ink), (ink, fill)].contains(&pair), "{cell:?}");
            let found =
                tessera_ui::wcag::contrast_ratio(pair.0.map(f64::from), pair.1.map(f64::from));
            assert!(found >= 4.5, "{:?} has {found:.2}", cell.text);
            down += usize::from(pair != (fill, ink));
        }
        assert_eq!(
            down,
            band.modifiers.len(),
            "the held keys, and no other, are down"
        );
    }
    let none = Held::default();
    for held in [
        Held { ctrl: true, ..none },
        Held { alt: true, ..none },
        Held {
            shift: true,
            ..none
        },
        Held { meta: true, ..none },
        none,
    ] {
        let mut one = panel.clone();
        one.held = held;
        assert_eq!(one.scene(&[]), idle, "{held:?}");
    }
}
