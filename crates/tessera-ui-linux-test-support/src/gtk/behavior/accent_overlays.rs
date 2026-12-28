// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice};
use tessera_ui::{HudHost, HudSurface};
use tessera_ui_test_support::conformance::guide::fixture;

pub(super) fn check(runtime: &tessera_ui_gtk_toolkit::GtkRuntimeAdapter, open: &OpenPreferences) {
    let raw = tessera_ui::accent::raw_accent_in_force(true).expect("raw accent in force");
    let face = tessera_ui::accent::accent_fill(raw).0;
    let mut guide = runtime.create_panel().expect("GTK panel");
    let mut panel = fixture("dark");
    assert_eq!(guide.accent(), Some(raw));
    panel.paint_with(raw);
    guide.show(&panel);
    assert!(
        super::super::wait_until(|| gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk4::Window>().ok())
            .any(
                |window| window.title().as_deref() == Some(panel.title.as_str())
                    && paints(window.upcast_ref(), face)
            )),
        "the next shortcuts panel must paint {face:?}"
    );
    guide.close();
    check_card(open, tessera_ui::accent::layout_card_fill(raw));
}

fn check_card(open: &OpenPreferences, face: [u8; 3]) {
    let en = Localizer::with_locale("en");
    let hud = LiveHud::new(&open.app, &en);
    let tree = Hud::tree(&HudNotice::layout_card(
        tessera_core::layout::LayoutId::Tall,
        None,
        None,
        &en,
    ));
    hud.hud.set_timeout(std::time::Duration::from_secs(30));
    hud.hud.show(&tree);
    settle_layout();
    let mut closest = None;
    let painted = super::super::wait_until(|| {
        let measured = painted_pixels(hud.hud.window().upcast_ref());
        let sample = measured
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] >= 250)
            .map(|&[b, g, r, _]| [r, g, b])
            .min_by_key(|color| {
                color
                    .iter()
                    .zip(face)
                    .map(|(a, b)| u32::from(a.abs_diff(b)))
                    .sum::<u32>()
            });
        if sample.is_some() {
            closest = sample;
        }
        closest.is_some_and(|color| color.iter().zip(face).all(|(a, b)| a.abs_diff(b) <= 2))
    });
    hud.hud.destroy();
    assert!(
        painted,
        "the next layout card must paint {face:?}; closest {closest:?}"
    );
}
