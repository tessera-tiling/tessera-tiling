// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::hud::HudPictureSource;
use crate::toolkit::component::Level;
use tessera_core::layout::LayoutId;
#[test]
fn swap_picture_wide_matches_approved_still_artwork() {
    use crate::preview::artwork::{Artwork, Diagram, Playback};

    let notice = HudNotice::told(Level::Info, "A layout fits")
        .with_applied_picture(HudPictureSource::BuiltIn(LayoutId::Wide));
    let actual = picture_for_notice(&notice)
        .unwrap()
        .raster(
            PicturePlatform::Freedesktop,
            &crate::toolkit::drawn::DrawnValues::DEFAULT,
            false,
            false,
        )
        .unwrap()
        .pixels;
    let approved = Artwork::Diagram(Diagram::SwapNotice)
        .frame(false, None, None, Playback::Still)
        .unwrap()
        .raster(160, 112)
        .unwrap();
    let difference: u64 = actual
        .rgba
        .iter()
        .zip(&approved.rgba)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    assert!(
        difference < actual.rgba.len() as u64 * 12,
        "approved artwork pixel difference: {difference}"
    );
}

#[test]
fn swap_picture_plan_offer_contains_the_comparison() {
    let mut notice = HudNotice::told(Level::Info, "A layout fits");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    let tree = crate::toolkit::tray::notification_of("Tessera", &notice);
    let Some(NoticePicture::Comparison {
        current,
        suggested,
        description,
    }) = &tree.root().notice_picture
    else {
        panic!("offer must carry a comparison");
    };
    assert_eq!(
        current.areas,
        areas(&HudPictureSource::BuiltIn(LayoutId::Tall)).unwrap()
    );
    assert_eq!(
        suggested.areas,
        areas(&HudPictureSource::BuiltIn(LayoutId::Wide)).unwrap()
    );
    assert_eq!(description, "A layout fits");
    let picture = tree.root().notice_picture.as_ref().unwrap();
    let raster = picture
        .raster(
            PicturePlatform::Windows,
            &crate::toolkit::drawn::DrawnValues::DEFAULT,
            false,
            false,
        )
        .expect("Windows comparison raster");
    assert_eq!((raster.pixels.width, raster.pixels.height), (364, 180));
    assert_eq!(raster.description, "A layout fits");
    for (sample, x) in [(current, 16), (suggested, 198)] {
        assert_eq!(sample.areas.len(), 4);
        let expected = picture_frame(sample, &crate::toolkit::drawn::DrawnValues::DEFAULT, false)
            .unwrap()
            .raster(150, 105)
            .unwrap();
        for y in 0..105 {
            let start = ((y + 38) * 364 + x) * 4;
            assert_eq!(
                &raster.pixels.rgba[start..start + 150 * 4],
                &expected.rgba[y * 150 * 4..(y + 1) * 150 * 4]
            );
        }
    }
}

#[test]
fn swap_picture_plan_no_fit_has_no_picture() {
    let notice = HudNotice::told(Level::Info, "No layout fits");
    let tree = crate::toolkit::tray::notification_of("Tessera", notice);
    assert!(tree.root().notice_picture.is_none());
}

#[test]
fn swap_picture_plan_receipt_has_only_the_applied_sample() {
    let notice = HudNotice::told(Level::Success, "Swap applied")
        .with_applied_picture(HudPictureSource::BuiltIn(LayoutId::Wide));
    let tree = crate::toolkit::tray::notification_of("Tessera", notice);
    let Some(NoticePicture::Applied {
        layout,
        description,
    }) = &tree.root().notice_picture
    else {
        panic!("receipt must carry the applied layout");
    };
    assert_eq!(
        layout.areas,
        areas(&HudPictureSource::BuiltIn(LayoutId::Wide)).unwrap()
    );
    assert_eq!(description, "Swap applied");
    let picture = tree.root().notice_picture.as_ref().unwrap();
    let raster = picture
        .raster(
            PicturePlatform::Windows,
            &crate::toolkit::drawn::DrawnValues::DEFAULT,
            false,
            false,
        )
        .unwrap();
    assert_eq!((raster.pixels.width, raster.pixels.height), (160, 112));
    assert_eq!(raster.suggested_crop, [0., 0., 1., 1.]);
    assert!(
        raster
            .pixels
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] != 0)
    );
}

#[test]
fn swap_picture_plan_selects_compact_and_mirrors_the_crop() {
    let mut notice = HudNotice::told(Level::Info, "A layout fits");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    let picture = picture_for_notice(&notice).unwrap();
    let drawn = &crate::toolkit::drawn::DrawnValues::DEFAULT;
    let compact = picture
        .raster(PicturePlatform::Freedesktop, drawn, false, false)
        .unwrap();
    let left_to_right = picture
        .raster(PicturePlatform::Macos, drawn, false, false)
        .unwrap();
    let right_to_left = picture
        .raster(PicturePlatform::Macos, drawn, false, true)
        .unwrap();
    assert_eq!((compact.pixels.width, compact.pixels.height), (160, 112));
    assert_eq!(compact.suggested_crop, [0., 0., 1., 1.]);
    assert!(
        compact
            .pixels
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] != 0)
    );
    assert!(left_to_right.suggested_crop[0] > right_to_left.suggested_crop[0]);
    assert_eq!(
        left_to_right.suggested_crop[2..],
        right_to_left.suggested_crop[2..]
    );
}

#[test]
fn swap_picture_plan_is_still_and_uses_the_active_accent() {
    let mut notice = HudNotice::told(Level::Info, "A layout fits");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    let picture = picture_for_notice(&notice).unwrap();
    let drawn = crate::toolkit::drawn::DrawnValues::DEFAULT;
    let original = picture
        .raster(PicturePlatform::Windows, &drawn, false, false)
        .unwrap();
    assert_eq!(
        original,
        picture
            .raster(PicturePlatform::Windows, &drawn, false, false)
            .unwrap()
    );
    let mut changed = drawn;
    changed.light.preview.accent.fill = crate::preview::PreviewColor(145, 40, 200);
    let tinted = picture
        .raster(PicturePlatform::Windows, &changed, false, false)
        .unwrap();
    assert_ne!(original.pixels, tinted.pixels);
    let dark = picture
        .raster(PicturePlatform::Windows, &changed, true, false)
        .unwrap();
    assert_ne!(tinted.pixels, dark.pixels);
}

#[test]
fn swap_picture_plan_hud_delivery_never_rasterizes_native_picture() {
    use crate::hud::{Hud, HudPlacement, HudSurface};
    use crate::notification::{HudNotificationStrategy, NotificationStrategy};
    use std::{cell::RefCell, rc::Rc, time::Duration};

    struct Surface;
    impl HudSurface for Surface {
        fn show(&self, _: &crate::toolkit::component::Tree) {}
        fn destroy(&self) {}
        fn set_timeout(&self, _: Duration) {}
        fn placement(&self) -> HudPlacement {
            HudPlacement::Surface
        }
        fn place_within(&self, _: tessera_core::geometry::Rect) {}
    }
    let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(Surface)))));
    let strategy =
        HudNotificationStrategy::new(hud, || tessera_core::geometry::Rect::new(0, 0, 1000, 800));
    let mut notice = HudNotice::told(Level::Info, "A layout fits");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    let before = RASTER_CALLS.with(|calls| calls.get());
    strategy.try_deliver("Tessera", &notice).unwrap();
    assert_eq!(RASTER_CALLS.with(|calls| calls.get()), before);
}

#[test]
fn swap_picture_plan_keeps_the_localized_description() {
    let localizer = tessera_i18n::Localizer::with_locale("pt-BR");
    let text = localizer.text("swap-offer-title");
    assert_ne!(
        text,
        tessera_i18n::Localizer::with_locale("en").text("swap-offer-title")
    );
    let mut notice = HudNotice::told(Level::Info, &text);
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    let picture = picture_for_notice(&notice).unwrap();
    let raster = picture
        .raster(
            PicturePlatform::Windows,
            &crate::toolkit::drawn::DrawnValues::DEFAULT,
            false,
            false,
        )
        .unwrap();
    assert_eq!(raster.description, text);
}

#[test]
fn swap_picture_native_encodes_a_valid_png() {
    let raster = PictureRaster {
        pixels: crate::thumbnail::Thumbnail {
            width: 1,
            height: 1,
            rgba: vec![11, 22, 33, 255],
        },
        suggested_crop: [0., 0., 1., 1.],
        description: "layout".into(),
    };
    let bytes = raster.png().expect("encoded PNG");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn swap_picture_violet_main_pane_is_not_blue() {
    let notice = HudNotice::told(Level::Info, "layout")
        .with_applied_picture(HudPictureSource::BuiltIn(LayoutId::Wide));
    let mut drawn = crate::toolkit::drawn::DrawnValues::DEFAULT;
    drawn.light.preview.accent.fill = crate::preview::PreviewColor(145, 40, 200);
    let pixels = picture_for_notice(&notice)
        .unwrap()
        .raster(PicturePlatform::Freedesktop, &drawn, false, false)
        .unwrap()
        .pixels;
    let pixel = &pixels.rgba[(25 * pixels.width + 40) * 4..][..4];
    assert!(pixel[0] > pixel[1] && pixel[2] > pixel[1], "{pixel:?}");
}

#[test]
fn swap_picture_keeps_floating_and_hidden_marks() {
    let notice = HudNotice::told(Level::Info, "layout")
        .with_applied_picture(HudPictureSource::BuiltIn(LayoutId::Wide));
    let Some(NoticePicture::Applied { mut layout, .. }) = picture_for_notice(&notice) else {
        panic!()
    };
    let drawn = crate::toolkit::drawn::DrawnValues::DEFAULT;
    let render = |sample: &NoticeSample| {
        picture_frame(sample, &drawn, false)
            .unwrap()
            .raster(160, 112)
            .unwrap()
    };
    let original = render(&layout);
    layout.miniature.hidden = 2;
    let hidden = render(&layout);
    assert_ne!(original, hidden);
    let piece = layout.miniature.tiled.pop().unwrap();
    layout.miniature.floating.push(piece);
    assert_ne!(hidden, render(&layout));
}
