// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn selected_area_and_focus_follow_the_accent() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    crate::support::synced(|| {
        let (_open, window) = open("accent-paint");
        let root = window.upcast_ref::<gtk4::Widget>();
        let card = all(root, &|w| {
            w.has_css_class("tessera-area-card") && w.has_css_class("tessera-area-current")
        })
        .into_iter()
        .next()
        .expect("selected area card");
        let button = all(&card, &|w| w.is::<gtk4::Button>() && w.is_focusable())
            .into_iter()
            .next()
            .expect("focusable area control");
        let other = all(root, &|w| {
            w.is::<gtk4::Button>() && w.is_focusable() && w != &button
        })
        .into_iter()
        .next()
        .expect("another focusable control");

        for dark in [false, true] {
            tessera_ui_gtk_toolkit::preferences::style::set_provider_dark(&window, dark);
            for accent in [[0xc6, 0x46, 0x00], [0x10, 0x7c, 0x10]] {
                tessera_ui::plugin::notify_accent(Some(accent));
                crate::support::settle();
                let expected = tessera_ui::accent::accent_in_force(dark).expect("accent");
                let bounds = card.compute_bounds(root).expect("card bounds");
                let pixels = crate::support::painted_pixels(root);
                let width = root.width() as usize;
                let x = (bounds.x() + bounds.width() / 2.0) as usize;
                let y = bounds.y().max(4.0) as usize;
                assert!(
                    (y - 4..=y + 4).any(|row| {
                        let p = &pixels[(row * width + x) * 4..][..4];
                        p[2].abs_diff(expected[0]) <= 5
                            && p[1].abs_diff(expected[1]) <= 5
                            && p[0].abs_diff(expected[2]) <= 5
                    }),
                    "selected area border must paint {expected:?}; RGBA pixels at x={x}, y={}..={}: {:?}; card bounds {bounds:?}",
                    y - 4,
                    y + 4,
                    (y - 4..=y + 4)
                        .map(|row| {
                            let p = &pixels[(row * width + x) * 4..][..4];
                            [p[2], p[1], p[0], p[3]]
                        })
                        .collect::<Vec<_>>()
                );
                other.grab_focus();
                crate::support::settle();
                let unfocused = crate::support::painted_pixels(root);
                button.grab_focus();
                window.set_focus_visible(true);
                crate::support::settle();
                assert!(
                    button.has_visible_focus(),
                    "area control has keyboard focus"
                );
                let focused = crate::support::painted_pixels(root);
                let bounds = button.compute_bounds(root).expect("button bounds");
                let left = (bounds.x() as i32 - 4).max(0) as usize;
                let top = (bounds.y() as i32 - 4).max(0) as usize;
                let right = ((bounds.x() + bounds.width()) as usize + 4).min(width - 1);
                let bottom =
                    ((bounds.y() + bounds.height()) as usize + 4).min(root.height() as usize - 1);
                assert!(
                    (top..=bottom).any(|row| (left..=right).any(|col| {
                        let i = (row * width + col) * 4;
                        focused[i..i + 4] != unfocused[i..i + 4]
                    })),
                    "focused area control must paint a focus indicator; bounds {bounds:?}"
                );
            }
        }
        tessera_ui::plugin::notify_accent(None);
        window.close();
    });
}
