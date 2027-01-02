// SPDX-License-Identifier: GPL-3.0-or-later
//! The sign that the card of a warning and of a failure draws has the pixels of the approved
//! artwork. The panel is laid out and never shown.
//! `cargo test -p tessera-ui-macos --test native_views -- status_signs_match_the_approved_artwork --exact`.

pub fn run() {
    use objc2_app_kit::NSImageView;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::preview::artwork::Playback;
    use tessera_ui::toolkit::component::Level;
    use tessera_ui::toolkit::drawn::DrawnValues;

    let drawn = DrawnValues::DEFAULT;
    let side = drawn.hud.sign;
    for level in [Level::Warning, Level::Failure] {
        let expected = level
            .hud_sign_artwork()
            .expect("the level has a sign")
            .frame(true, None, None, Playback::Still)
            .expect("the approved artwork")
            .raster(side, side)
            .expect("the artwork rasterizes");
        let tree = Hud::tree(&HudNotice::told(level, "Status"));
        let title = tessera_ui_macos::notice_title_for_test(
            &tree,
            &Localizer::with_locale("en"),
            drawn,
            1440,
        )
        .expect("the card has a title with its sign");
        // Without its panel the sign is drawn at 1x, as the pixels below, on every display.
        title.removeFromSuperview();
        let image = crate::common::first_of::<NSImageView>(&title)
            .and_then(|sign| sign.image())
            .expect("the sign has a picture");
        let actual = tessera_ui_test_support::macos::thumbnail::pixels(&image);
        let expected = expected.rgba.as_chunks::<4>().0;
        assert_eq!(actual.len(), expected.len(), "{level:?}: another size");
        let opaque: Vec<_> = actual
            .iter()
            .zip(expected)
            .filter(|(_, expected)| expected[3] == 255)
            .collect();
        let matched = opaque
            .iter()
            .filter(|(actual, expected)| {
                actual
                    .iter()
                    .zip(*expected)
                    .all(|(a, b)| a.abs_diff(*b) <= 12)
            })
            .count();
        assert!(
            !opaque.is_empty() && matched * 10 >= opaque.len() * 8,
            "{level:?}: {matched}/{} matching pixels",
            opaque.len()
        );
    }
}
