// SPDX-License-Identifier: GPL-3.0-or-later
//! The keys to hold stand apart from everything else of their band.
use crate::{LOCALES, panel};
use tessera_ui::panel::Cell;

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
