// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The mark on the selected row a dragged layout lands on reads 3:1 under every accent GNOME
/// offers. The accent itself does not: orange reads 2.995:1 in light and 2.82:1 in dark.
#[test]
fn the_drop_edge_of_the_selected_row_reads_under_every_gnome_accent() {
    // `accent_color` libadwaita 1.8 derives from each accent: (name, light, dark).
    const ACCENTS: [(&str, [f64; 3], [f64; 3]); 9] = [
        ("blue", [4., 97., 190.], [129., 208., 255.]),
        ("teal", [0., 113., 132.], [123., 223., 244.]),
        ("green", [21., 119., 46.], [141., 230., 152.]),
        ("yellow", [144., 83., 0.], [255., 192., 87.]),
        ("orange", [182., 34., 0.], [255., 156., 91.]),
        ("red", [192., 0., 35.], [255., 136., 140.]),
        ("pink", [162., 50., 108.], [255., 160., 216.]),
        ("purple", [137., 57., 164.], [251., 167., 255.]),
        ("slate", [82., 102., 120.], [187., 209., 229.]),
    ];
    let black_share = 1.0 - f64::from(DesignValues::GTK_LIGHT_FOCUS_ACCENT_PERCENT) / 100.0;
    let white_share: f64 = FOCUS_DARK
        .strip_prefix("mix(@accent_color, white, ")
        .and_then(|rest| rest.strip_suffix(')'))
        .and_then(|share| share.parse().ok())
        .expect("the dark ink mixes the accent with white");
    let drawn = DrawnValues::DEFAULT;
    // The selected fill as the native sessions painted it.
    for (dark, scope, scheme, ground, toward, share) in [
        (false, "", &drawn.light, [239.; 3], 0.0, black_share),
        (
            true,
            ".tessera-dark ",
            &drawn.dark,
            [68., 68., 71.],
            255.0,
            white_share,
        ),
    ] {
        let css = tessera_ui_gtk_toolkit::preferences::style::rules::rules(
            scope,
            "window.tessera-preferences",
            scheme,
            &drawn,
        );
        let ink = if dark {
            FOCUS_DARK.to_owned()
        } else {
            tessera_ui_gtk_toolkit::preferences::style::rules::text_safe_ring("@accent_color")
        };
        for edge in ["above", "below"] {
            let selector = format!(
                "window.tessera-preferences.{} row.tessera-cycle-row.tessera-area-current.tessera-drop-{edge} {{",
                tessera_ui_gtk_toolkit::preferences::style::SYSTEM_ACCENT_CLASS
            );
            let (_, rest) = css.split_once(&selector).expect("the selected-row mark");
            let (rule, _) = rest.split_once('}').expect("the rule closes");
            assert!(rule.contains(&ink), "dark={dark}, {edge}: {rule}");
        }
        for (name, light_accent, dark_accent) in ACCENTS {
            let accent = if dark { dark_accent } else { light_accent };
            let mark = accent.map(|channel| channel + share * (toward - channel));
            let ratio = wcag::contrast_ratio(mark, ground);
            assert!(ratio >= 3.0, "{name}, dark={dark}: {ratio:.2}:1");
        }
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn focused_control_ring_tracks_user_accent_in_both_schemes() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    display_test(
        "focused_control_ring_tracks_user_accent_in_both_schemes",
        || {
            tessera_ui_gtk_toolkit::preferences::style::install_user_accent();
            // The GTK theme fades the outline in. Without animations the ring shows at once.
            let settings = gtk4::Settings::default().expect("GTK settings");
            let animations = settings.is_gtk_enable_animations();
            settings.set_gtk_enable_animations(false);
            for dark in [false, true] {
                let _guard = crate::support::test_helpers::StyleProviderGuard::install_at(
                    &tessera_ui_gtk_toolkit::preferences::style::stylesheet(
                        &DrawnValues::for_design(tessera_ui::Design::Xfce),
                    ),
                    Some(if dark {
                        DARK_THEME_COLORS
                    } else {
                        THEME_COLORS
                    }),
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
                );
                let win = scheme_window(dark);
                let parent = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                let button = gtk4::Button::with_label("Focus");
                button.set_margin_top(12);
                button.set_margin_bottom(12);
                button.set_margin_start(12);
                button.set_margin_end(12);
                parent.append(&button);
                let other = gtk4::Button::with_label("Other");
                parent.append(&other);
                win.window.set_child(Some(&parent));
                win.present_and_settle();
                tessera_ui_gtk_toolkit::preferences::style::install_legible_accent(&win.window);
                for (accent, user) in [([0xc6, 0x46, 0x00], true), ([0x10, 0x7c, 0x10], false)] {
                    tessera_ui::accent::report_system_accent(accent);
                    tessera_ui::plugin::notify_accent(user.then_some(accent));
                    settle();
                    let expected = tessera_ui::toolkit::focus_ring::color(dark);
                    // A paint right after the focus can be early: the check repeats and fails on
                    // what the last paint shows, with the changed opaque pixels beside the value
                    // the neutral rule declares.
                    let mut found = false;
                    let mut seen: Vec<[u8; 3]> = Vec::new();
                    for _ in 0..30 {
                        // GTK hides the visible focus three seconds after it was asked for.
                        win.window.set_focus_visible(true);
                        other.grab_focus();
                        crate::support::test_helpers::settle_frames();
                        let (before, width, height) = paint_widget(&win.window, &win.window);
                        button.grab_focus();
                        crate::support::test_helpers::settle_frames();
                        let (after, _, _) = paint_widget(&win.window, &win.window);
                        let bounds = button.compute_bounds(&win.window).expect("button bounds");
                        let left = (bounds.x() as i32 - 4).max(0) as usize;
                        let top = (bounds.y() as i32 - 4).max(0) as usize;
                        let right = ((bounds.x() + bounds.width()) as usize + 4).min(width - 1);
                        let bottom = ((bounds.y() + bounds.height()) as usize + 4).min(height - 1);
                        seen.clear();
                        found = (top..=bottom).any(|y| {
                            (left..=right).any(|x| {
                                let i = (y * width + x) * 4;
                                let p = &after[i..i + 4];
                                if p != &before[i..i + 4] && p[3] > 200 {
                                    seen.push([p[2], p[1], p[0]]);
                                }
                                p != &before[i..i + 4]
                                    && p[3] > 200
                                    && p[2].abs_diff(expected[0]) < 4
                                    && p[1].abs_diff(expected[1]) < 4
                                    && p[0].abs_diff(expected[2]) < 4
                                    && wcag::contrast_ratio(
                                        [f64::from(p[2]), f64::from(p[1]), f64::from(p[0])],
                                        [
                                            f64::from(before[i + 2]),
                                            f64::from(before[i + 1]),
                                            f64::from(before[i]),
                                        ],
                                    ) >= 3.0
                            })
                        });
                        if found {
                            break;
                        }
                    }
                    assert!(
                        found,
                        "focused control ring must paint {expected:?} with 3:1 contrast dark={dark} user={user} accent={accent:?}; visible focus {}; changed opaque pixels {seen:?}",
                        button.has_visible_focus()
                    );
                }
            }
            settings.set_gtk_enable_animations(animations);
            tessera_ui::plugin::notify_accent(None);
        },
    );
}
