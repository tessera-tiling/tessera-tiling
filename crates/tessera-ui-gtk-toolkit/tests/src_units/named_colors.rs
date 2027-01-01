// SPDX-License-Identifier: GPL-3.0-or-later
//! Named colours must not disappear when they equal the probe's initial foreground.
use crate::support::test_helpers::{StyleProviderGuard, display_test};
use tessera_ui::toolkit::names::Color;
use tessera_ui_gtk_toolkit::preferences::style::palette::probe_theme_color;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_named_white_colour_is_not_missing() {
    display_test("a_named_white_colour_is_not_missing", || {
        let _guard = StyleProviderGuard::install_with_theme(
            "",
            Some(
                "@define-color theme_bg_color white; @define-color theme_base_color white; @define-color theme_fg_color white;",
            ),
        );
        for role in [Color::WindowBackground, Color::Card, Color::Text] {
            let colour = probe_theme_color(role).expect("the theme names white");
            assert_eq!(
                [colour.red, colour.green, colour.blue],
                [255; 3],
                "{role:?}"
            );
        }
        assert!(
            probe_theme_color(Color::Inset).is_none(),
            "the theme gives this role no name"
        );
    });
}
