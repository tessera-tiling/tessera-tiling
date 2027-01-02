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
    assert_eq!(current.layout, LayoutId::Tall);
    assert_eq!(suggested.layout, LayoutId::Wide);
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
    for (sample, x) in [(current, 34), (suggested, 200)] {
        assert_eq!(sample.tiled.len() + sample.floating.len(), 4);
        let expected = picture_frame(sample, &crate::toolkit::drawn::DrawnValues::DEFAULT, false)
            .unwrap()
            .raster(130, 91)
            .unwrap();
        for y in 0..91 {
            let start = ((y + 44) * 364 + x) * 4;
            assert_eq!(
                &raster.pixels.rgba[start..start + 130 * 4],
                &expected.rgba[y * 130 * 4..(y + 1) * 130 * 4]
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
    assert_eq!(layout.layout, LayoutId::Wide);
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

/// The pixels of a `width` by `height` part of `picture` at `x`, `y`.
fn part(
    picture: &crate::thumbnail::Thumbnail,
    [x, y, width, height]: [usize; 4],
) -> crate::thumbnail::Thumbnail {
    let rows = (y..y + height).flat_map(|row| {
        let start = (row * picture.width + x) * 4;
        picture.rgba[start..start + width * 4].iter().copied()
    });
    crate::thumbnail::Thumbnail {
        width,
        height,
        rgba: rows.collect(),
    }
}

#[test]
fn swap_picture_macos_crop_is_the_suggested_sample_and_the_arrow_points_to_it() {
    assert_both_samples_and_the_arrow(PicturePlatform::Macos, (150, 105));
}

/// Notification Center of Windows shows the first 334 of the 364 pixels, and the frame of the notice
/// covers 5 pixels at each side of them. A banner shows all 364.
#[test]
fn swap_picture_windows_content_is_whole_in_the_banner_and_in_notification_center() {
    let mut notice = HudNotice::told(Level::Info, "A layout fits");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    let picture = picture_for_notice(&notice).unwrap();
    let drawn = &crate::toolkit::drawn::DrawnValues::DEFAULT;
    for (dark, rtl) in [(false, false), (false, true), (true, false), (true, true)] {
        let whole = picture
            .raster(PicturePlatform::Windows, drawn, dark, rtl)
            .unwrap()
            .pixels;
        let ink: Vec<usize> = (0..whole.width)
            .filter(|x| (0..whole.height).any(|y| whole.rgba[(y * whole.width + x) * 4 + 3] != 0))
            .collect();
        let (first, last) = (ink[0], ink[ink.len() - 1]);
        assert!(
            first >= 5 && last < 334 - 5,
            "Notification Center cuts {first} to {last}, dark={dark} rtl={rtl}"
        );
        assert!(
            (first + last).abs_diff(whole.width - 1) <= 2,
            "{first} to {last} is not in the middle of a banner, dark={dark} rtl={rtl}"
        );
    }
    assert_both_samples_and_the_arrow(PicturePlatform::Windows, (130, 91));
}

/// Both samples are drawn whole at `size`, the crop is the suggested one, and between them there is
/// only the arrow, which points to it.
fn assert_both_samples_and_the_arrow(platform: PicturePlatform, size: (u32, u32)) {
    let mut notice = HudNotice::told(Level::Info, "A layout fits");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    let picture = picture_for_notice(&notice).unwrap();
    let NoticePicture::Comparison {
        current, suggested, ..
    } = &picture
    else {
        panic!("an offer carries a comparison");
    };
    let drawn = &crate::toolkit::drawn::DrawnValues::DEFAULT;
    for (dark, rtl) in [(false, false), (false, true), (true, false), (true, true)] {
        let raster = picture.raster(platform, drawn, dark, rtl).unwrap();
        let whole = &raster.pixels;
        let sample = |sample| {
            picture_frame(sample, drawn, dark)
                .unwrap()
                .raster(size.0, size.1)
                .unwrap()
        };
        let [x, y, width, height] = raster.suggested_crop;
        let pixels = |part: f64, of: usize| (part * of as f64).round() as usize;
        let crop = [
            pixels(x, whole.width),
            pixels(y, whole.height),
            pixels(width, whole.width),
            pixels(height, whole.height),
        ];
        // Not `assert_eq!`, which prints every pixel.
        assert!(
            part(whole, crop) == sample(suggested),
            "the crop is not the suggested layout, dark={dark} rtl={rtl}"
        );
        let other = [whole.width - crop[0] - crop[2], crop[1], crop[2], crop[3]];
        assert!(
            part(whole, other) == sample(current),
            "the other side is not the current layout, dark={dark} rtl={rtl}"
        );

        // Between both samples there is only the arrow. The ink off its shaft is its head.
        let left = crop[0].min(other[0]) + crop[2];
        let gap = part(whole, [left, 0, whole.width - 2 * left, whole.height]);
        let ink: Vec<(usize, usize)> = (0..gap.width * gap.height)
            .filter(|at| gap.rgba[at * 4 + 3] > 127)
            .map(|at| (at % gap.width, at / gap.width))
            .collect();
        assert!(!ink.is_empty(), "no arrow, dark={dark} rtl={rtl}");
        let top = ink.iter().map(|(_, y)| *y).min().unwrap();
        let bottom = ink.iter().map(|(_, y)| *y).max().unwrap();
        let head: Vec<usize> = ink
            .iter()
            .filter(|(_, y)| (2 * *y).abs_diff(top + bottom) > 6)
            .map(|(x, _)| *x)
            .collect();
        assert!(!head.is_empty(), "no arrow head, dark={dark} rtl={rtl}");
        let middle =
            ink.iter().map(|(x, _)| *x).min().unwrap() + ink.iter().map(|(x, _)| *x).max().unwrap();
        let points_right = 2 * head.iter().sum::<usize>() > middle * head.len();
        assert_eq!(
            points_right,
            crop[0] > other[0],
            "the arrow points away from the suggested layout, dark={dark} rtl={rtl}"
        );
    }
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
    let text = localizer.text("ui-swap-offer-title");
    assert_ne!(
        text,
        tessera_i18n::Localizer::with_locale("en").text("ui-swap-offer-title")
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
    let render = |sample: &Miniature| {
        picture_frame(sample, &drawn, false)
            .unwrap()
            .raster(160, 112)
            .unwrap()
    };
    let original = render(&layout);
    layout.hidden = 2;
    let hidden = render(&layout);
    assert_ne!(original, hidden);
    let piece = layout.tiled.pop().unwrap();
    layout.floating.push(piece);
    assert_ne!(hidden, render(&layout));
}

#[test]
fn swap_picture_preserves_window_geometry_by_identity() {
    use crate::toolkit::component::MiniaturePiece;
    use tessera_core::{
        geometry::Rect,
        layout::{Placement, WindowId},
    };
    let piece = |id| MiniaturePiece {
        window: Some(WindowId::new(id)),
        rect: PreviewRect {
            x: 0.,
            y: 0.,
            width: 1.,
            height: 1.,
        },
        letter: String::new(),
        main: id == 1,
    };
    let miniature = Miniature {
        layout: LayoutId::Wide,
        tiled: vec![piece(1), piece(4)],
        floating: vec![piece(2)],
        hidden: 1,
        picture_aspect: None,
    };
    let source = HudPictureSource::Evaluated {
        name: "custom".into(),
        area: Rect::new(0, 0, 100, 100).unwrap(),
        placements: (1..=4)
            .map(|id| Placement {
                window: WindowId::new(id),
                frame: Rect::new(((id - 1) * 25) as i32, 0, 25, 100).unwrap(),
            })
            .collect(),
    };
    let sample = sample(&source, miniature).unwrap();
    assert_eq!(sample.tiled[0].rect.x, 0.);
    assert_eq!(sample.tiled[1].rect.x, 120.);
    assert_eq!(sample.floating[0].rect.x, 40.);
    assert!(sample.tiled[0].main);
    assert_eq!(sample.hidden, 1);
    let plan = picture_plan(&sample, &crate::toolkit::drawn::DrawnValues::DEFAULT).unwrap();
    assert_eq!(plan.cells.len(), 3);
    assert_eq!(plan.cells[0].fill, crate::preview::PaletteRole::AccentFill);
    assert_eq!(plan.cells[1].fill, crate::preview::PaletteRole::WindowFill);
    assert_eq!(plan.cells[2].fill, crate::preview::PaletteRole::WindowFill);
    assert!(plan.cells[0].body.rect.x < plan.cells[2].body.rect.x);
    assert!(plan.cells[2].body.rect.x < plan.cells[1].body.rect.x);
    for cell in &plan.cells {
        assert!(cell.outline.rect.x >= cell.body.rect.x);
        assert!(
            cell.outline.rect.x + cell.outline.rect.width
                <= cell.body.rect.x + cell.body.rect.width
        );
    }
    assert!(!plan.cells[2].shadow.is_empty());
    let shadow = plan.cells[2].shadow[0].rect;
    assert!((shadow.x - plan.cells[2].body.rect.x).abs() < 1.);
    assert!(shadow.y >= plan.cells[2].body.rect.y);
}

#[test]
fn swap_picture_evaluated_grid_matches_hud_pane_roles() {
    use tessera_core::{
        geometry::Rect,
        layout::{Placement, WindowId},
    };
    let source = HudPictureSource::Evaluated {
        name: "Grid".into(),
        area: Rect::new(0, 0, 100, 100).unwrap(),
        placements: (0..4)
            .map(|i| Placement {
                window: WindowId::new(i + 1),
                frame: Rect::new(((i % 2) * 50) as i32, ((i / 2) * 50) as i32, 50, 50).unwrap(),
            })
            .collect(),
    };
    let mut notice = HudNotice::told(Level::Info, "layout");
    notice.comparison = Some((source.clone(), source));
    let hud = crate::toolkit::hud::hud(&notice);
    let hud_sample = crate::toolkit::hud::HudParts::of(&hud)
        .unwrap()
        .comparison
        .unwrap()
        .suggested
        .miniature
        .as_ref()
        .unwrap();
    let Some(NoticePicture::Comparison { suggested, .. }) = picture_for_notice(&notice) else {
        panic!()
    };
    assert!(hud_sample.tiled.iter().all(|piece| !piece.main));
    assert_eq!(
        hud_sample
            .tiled
            .iter()
            .map(|piece| piece.main)
            .collect::<Vec<_>>(),
        suggested
            .tiled
            .iter()
            .map(|piece| piece.main)
            .collect::<Vec<_>>()
    );
    assert!(
        picture_plan(&suggested, &crate::toolkit::drawn::DrawnValues::DEFAULT)
            .unwrap()
            .cells
            .iter()
            .all(|cell| cell.fill == crate::preview::PaletteRole::WindowFill)
    );
}
