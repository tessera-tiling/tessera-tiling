// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn adwaita_matching_rules_equal_beta_for_system_accent() {
    let raw = [53, 132, 228];
    for dark in [false, true] {
        let scope = if dark { ".tessera-dark" } else { "" };
        let paint = preference_paint(raw, dark);
        let accent = paint.control_mark();
        let a = to_hex(accent);
        let focus = to_hex(tessera_ui::toolkit::focus_ring::color(dark));
        let scope_window = format!("window.{WINDOW_CLASS}{scope}");
        let labels = label_rules(&scope_window, accent, paint)
            + &preference_rules(
                &scope_window,
                paint,
                theme(Color::Text, dark),
                theme(Color::SecondaryText, dark),
                super::super::GtkEnvironmentAppearance.prefers_high_contrast(),
                &secondary_grounds(dark),
            );
        let w = format!("window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS}{scope}");
        let expected = format!(
            "{labels}\n{w} .tessera-sidebar .navigation-sidebar row:focus-visible, {w} .tessera-sidebar .navigation-results button:focus-visible {{ outline: {} solid {focus}; outline-offset: -{}; }}\n{scope_window} .tessera-area-current:not(.tessera-cycle-row) {{ box-shadow: {} {a}; }}\n{scope_window} switch:checked {{ background-color: {a}; background-image: none; border-color: {a}; }}\n{scope_window} scale > trough > highlight, {scope_window} scale > trough > slider {{ background-color: {a}; background-image: none; border-color: {a}; }}\n",
            tessera_ui_tables::gtk::chrome::OUTLINE_WIDTH,
            tessera_ui_tables::gtk::chrome::OUTLINE_WIDTH,
            tessera_ui_tables::gtk::chrome::RING_OUTLINE
        );
        let actual = scheme_rules(scope, raw, dark);
        let eligible = |css: &str| {
            css.lines()
                .map(str::trim)
                .filter(|line| {
                    !line.is_empty()
                        && !line
                            .split_once('{')
                            .map_or(*line, |(selectors, _)| selectors)
                            .split(',')
                            .all(|selector| selector.contains(":not(.tessera-adw)"))
                })
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(eligible(&actual), eligible(&expected));
    }
}
