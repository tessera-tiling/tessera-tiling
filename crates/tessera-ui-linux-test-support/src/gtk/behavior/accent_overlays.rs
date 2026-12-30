// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice};
use tessera_ui::{HudHost, HudSurface};
use tessera_ui_test_support::conformance::guide::fixture;

pub(super) fn check(runtime: &tessera_ui_gtk_toolkit::GtkRuntimeAdapter, open: &OpenPreferences) {
    let raw = tessera_ui::accent::raw_accent_in_force(true).expect("raw accent in force");

    let mut guide = runtime.create_panel().expect("GTK panel");
    let mut panel = fixture("dark");
    assert_eq!(guide.accent(), Some(raw));
    panel.paint_with(raw);
    let face = panel.fill;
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
    check_card(open, raw);
}

fn check_card(open: &OpenPreferences, raw: [u8; 3]) {
    use tessera_ui::preview::PreviewColor;
    use tessera_ui::preview::artwork::{PictureContext, Playback};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::hud::HudParts;
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui_gtk_toolkit::preferences::GtkEnvironmentAppearance;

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
    let drawn = DrawnValues::DEFAULT.for_notice(&GtkEnvironmentAppearance);
    let card = hud.card().expect("the HUD card");
    let area = descendants(&card)
        .into_iter()
        .find(|widget| {
            widget.is::<gtk4::DrawingArea>()
                && widget.is_mapped()
                && widget.width() == drawn.hud.thumbnail_width as i32
                && widget.height() == drawn.hud.thumbnail_height() as i32
        })
        .expect("the layout thumbnail");
    let (width, height) = (area.width() as u32, area.height() as u32);
    let dark = tessera_ui_gtk_toolkit::preferences::style::scheme::is_dark(&area);
    let thumbnail = HudParts::of(&tree)
        .and_then(|parts| parts.thumbnail)
        .expect("the neutral thumbnail");
    let raster = |values: DrawnValues| {
        let node = ResolvedNode::of(
            thumbnail,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width,
                height,
            }),
            &en,
            Rc::new(values),
        );
        node.picture_artwork(PictureContext {
            dark,
            high_contrast: false,
            size: (f64::from(width), f64::from(height)),
            playback: Playback::Still,
        })
        .and_then(|frame| frame.raster(width, height))
        .expect("neutral HUD thumbnail")
        .rgba
    };
    let expected = raster(drawn);
    let other = raster(drawn.with_accent(PreviewColor(255 - raw[0], 255 - raw[1], 255 - raw[2])));
    assert_ne!(
        expected, other,
        "a different accent must change the neutral thumbnail"
    );
    let painted = super::super::wait_until(|| {
        let actual = painted_pixels(&area);
        actual.len() == expected.len()
            && actual
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected.as_chunks::<4>().0.iter())
                .all(|(a, e)| {
                    a[3].abs_diff(e[3]) <= 3
                        && a[..3]
                            .iter()
                            .zip(e[..3].iter().rev())
                            .all(|(actual, expected)| {
                                let premultiplied =
                                    ((u16::from(*expected) * u16::from(e[3]) + 127) / 255) as u8;
                                actual.abs_diff(premultiplied) <= 3
                            })
                })
    });
    hud.hud.destroy();
    assert!(
        painted,
        "the HUD must paint the neutral thumbnail for accent {raw:?}"
    );
}
