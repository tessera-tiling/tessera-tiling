// SPDX-License-Identifier: GPL-3.0-or-later
//! Every text of the panel fits the cell the core gives it.
use super::{LOCALES, panel};

/// A width that the text cannot go under in a system font: 0.44 em for each letter and
/// 0.9 em for each CJK character.
fn least_width(text: &str, size: i32) -> f64 {
    text.chars()
        .map(|c| if c as u32 >= 0x1100 { 0.9 } else { 0.44 })
        .sum::<f64>()
        * f64::from(size)
}

/// "SHALL show each text whole, in the ten languages".
#[test]
fn each_text_fits_its_cell_in_the_ten_languages() {
    let mut faults = vec![];
    for locale in LOCALES {
        for cell in panel(locale).scene(&[]).cells {
            let lines = f64::from((cell.height / 16).max(1));
            let least = least_width(&cell.text, cell.size);
            if cell.radius == 0 && least > lines * f64::from(cell.width) {
                faults.push(format!(
                    "{locale}: {:?} needs {least:.0} px, has {lines} x {} px",
                    cell.text, cell.width
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn compact_card_names_align_and_the_marker_clears_the_edge() {
    let panel = panel("en");
    let scene = panel.scene(&[]);
    let cards = &panel
        .bands
        .iter()
        .find(|band| band.cards.iter().any(|card| card.active))
        .unwrap()
        .cards;
    let cell = |text: &str| scene.cells.iter().find(|cell| cell.text == text).unwrap();
    let marker = cell(&panel.active);
    let background = scene
        .cells
        .iter()
        .find(|c| {
            c.text.is_empty()
                && c.x < marker.x
                && c.x + c.width > marker.x
                && c.y < marker.y
                && c.y + c.height >= marker.y
        })
        .unwrap();
    assert!(marker.y + marker.height < background.y + background.height);
    assert!(marker.y + marker.height >= background.y + background.height - 12);
    for card in cards {
        let at = scene.cells.iter().position(|c| c.text == card.label);
        let (key, name) = (&scene.cells[at.unwrap() - 1], &scene.cells[at.unwrap()]);
        let below = if card.active { marker.height } else { 0 };
        assert_eq!(
            2 * name.y + name.height + below,
            2 * key.y + key.height,
            "{}",
            card.label
        );
    }
}
