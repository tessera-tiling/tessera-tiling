// SPDX-License-Identifier: GPL-3.0-or-later
//! The secondary text and the borders derive from `@window_fg_color`, so they follow the
//! scheme and the high-contrast palette instead of a fixed grey.

use tessera_ui::toolkit::names::Color;
use tessera_ui_tables::adwaita::Libadwaita;

#[test]
fn secondary_text_follows_window_fg() {
    let css = Libadwaita.stylesheet();
    for role in [Color::SecondaryText, Color::Separator, Color::Outline] {
        let percent = role
            .emphasis_percent()
            .expect("the core gives the role an emphasis");
        let name = Libadwaita.color(role);
        let name = name.strip_prefix('@').expect("a named colour");
        assert!(
            css.contains(&format!(
                "@define-color {name} alpha(@window_fg_color, 0.{percent:02});"
            )),
            "{role:?}"
        );
    }
}
