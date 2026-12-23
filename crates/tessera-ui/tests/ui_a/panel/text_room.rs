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
