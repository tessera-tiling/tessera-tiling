// SPDX-License-Identifier: GPL-3.0-or-later
use crate::hud::HudNotice;
use crate::hud::HudPictureSource;
use crate::preview::PreviewRect;

#[cfg(test)]
thread_local! { static RASTER_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

/// The fixed samples belonging to a native notification.
#[derive(Clone, Debug, PartialEq)]
pub enum NoticePicture {
    Comparison {
        current: Vec<PreviewRect>,
        suggested: Vec<PreviewRect>,
        description: String,
    },
    Applied {
        layout: Vec<PreviewRect>,
        description: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PicturePlatform {
    Freedesktop,
    Macos,
    Windows,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PictureRaster {
    pub pixels: crate::thumbnail::Thumbnail,
    pub suggested_crop: [f64; 4],
    pub description: String,
}
impl PictureRaster {
    pub fn png(&self) -> Option<Vec<u8>> {
        let width = u32::try_from(self.pixels.width)
            .ok()
            .filter(|width| *width > 0)?;
        let height = u32::try_from(self.pixels.height)
            .ok()
            .filter(|height| *height > 0)?;
        if self.pixels.rgba.len()
            != self
                .pixels
                .width
                .checked_mul(self.pixels.height)?
                .checked_mul(4)?
        {
            return None;
        }
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .ok()?
                .write_image_data(&self.pixels.rgba)
                .ok()?;
        }
        Some(bytes)
    }
}

impl NoticePicture {
    pub fn raster(
        &self,
        platform: PicturePlatform,
        _drawn: &crate::toolkit::drawn::DrawnValues,
        dark: bool,
        rtl: bool,
    ) -> Option<PictureRaster> {
        #[cfg(test)]
        RASTER_CALLS.with(|calls| calls.set(calls.get() + 1));
        use crate::preview::artwork::{Artwork, Playback};

        let (current, suggested, description, comparison) = match self {
            Self::Comparison {
                current,
                suggested,
                description,
            } => (current, suggested, description, true),
            Self::Applied {
                layout,
                description,
            } => (layout, layout, description, false),
        };
        let full = comparison && platform != PicturePlatform::Freedesktop;
        let (width, height, sample_width, sample_height) = if full {
            (364usize, 180usize, 150u32, 105u32)
        } else {
            (160usize, 112usize, 160u32, 112u32)
        };
        let render =
            |sample: &Vec<PreviewRect>| picture_frame(sample).raster(sample_width, sample_height);
        let second = render(suggested)?;
        let mut pixels = crate::thumbnail::Thumbnail {
            width,
            height,
            rgba: vec![0; width * height * 4],
        };
        let copy = |destination: &mut crate::thumbnail::Thumbnail,
                    source: &crate::thumbnail::Thumbnail,
                    x: usize,
                    y: usize,
                    mirror: bool| {
            for row in 0..source.height {
                for col in 0..source.width {
                    let from = (row * source.width
                        + if mirror { source.width - 1 - col } else { col })
                        * 4;
                    let to = ((row + y) * destination.width + col + x) * 4;
                    destination.rgba[to..to + 4].copy_from_slice(&source.rgba[from..from + 4]);
                }
            }
        };
        let crop = if full {
            let first = render(current)?;
            let (left, right) = if rtl {
                (&second, &first)
            } else {
                (&first, &second)
            };
            copy(&mut pixels, left, 16, 38, false);
            copy(&mut pixels, right, 198, 38, false);
            let arrow = Artwork::Icon("arrow")
                .frame(dark, None, None, Playback::Still)?
                .raster(20, 20)?;
            copy(&mut pixels, &arrow, 172, 80, rtl);
            [
                if rtl { 16. / 364. } else { 198. / 364. },
                38. / 180.,
                150. / 364.,
                105. / 180.,
            ]
        } else {
            copy(&mut pixels, &second, 0, 0, false);
            [0., 0., 1., 1.]
        };
        Some(PictureRaster {
            pixels,
            suggested_crop: crop,
            description: description.clone(),
        })
    }
}

fn areas(source: &HudPictureSource) -> Option<Vec<PreviewRect>> {
    let (area, frames) = match source {
        HudPictureSource::BuiltIn(layout) => {
            let scene = crate::preview::build_scene(*layout, &Default::default())?;
            (
                scene.area,
                scene
                    .windows
                    .into_iter()
                    .map(|window| window.frame)
                    .collect::<Vec<_>>(),
            )
        }
        HudPictureSource::Evaluated {
            area, placements, ..
        } => {
            let mut placements = placements.clone();
            placements.sort_by_key(|placement| placement.window);
            (
                *area,
                placements
                    .into_iter()
                    .map(|placement| placement.frame)
                    .collect::<Vec<_>>(),
            )
        }
    };
    Some(
        frames
            .into_iter()
            .map(|frame| PreviewRect {
                x: (f64::from(frame.x()) - f64::from(area.x())) / f64::from(area.width()),
                y: (f64::from(frame.y()) - f64::from(area.y())) / f64::from(area.height()),
                width: f64::from(frame.width()) / f64::from(area.width()),
                height: f64::from(frame.height()) / f64::from(area.height()),
            })
            .collect(),
    )
}

fn picture_frame(areas: &[PreviewRect]) -> crate::preview::artwork::Frame {
    use std::fmt::Write;
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 224 140"><defs><linearGradient id="sea" x1="18%" y1="0%" x2="78%" y2="100%"><stop stop-color="#3f82d9"/><stop offset="1" stop-color="#1757aa"/></linearGradient><linearGradient id="ice" x1="18%" y1="0%" x2="78%" y2="100%"><stop stop-color="#e4edfa"/><stop offset="1" stop-color="#bdd4f2"/></linearGradient></defs>"##,
    );
    for (index, rect) in areas.iter().enumerate() {
        let (x, y) = (7. + rect.x * 216., 7. + rect.y * 132.);
        let (w, h) = (
            (rect.width * 216. - 6.).max(0.),
            (rect.height * 132. - 6.).max(0.),
        );
        let radii = [
            if rect.x <= 0. && rect.y <= 0. {
                16.
            } else {
                4.9
            },
            if rect.x + rect.width >= 1. && rect.y <= 0. {
                16.
            } else {
                4.9
            },
            if rect.x + rect.width >= 1. && rect.y + rect.height >= 1. {
                16.
            } else {
                4.9
            },
            if rect.x <= 0. && rect.y + rect.height >= 1. {
                16.
            } else {
                4.9
            },
        ]
        .map(|r: f64| r.min(w / 2.).min(h / 2.));
        let path = |inset: f64| {
            let [a, b, c, d] = radii.map(|r| (r - inset).max(0.));
            let (right, bottom) = (w - inset, h - inset);
            format!(
                "M{} {inset}H{}Q{right} {inset} {right} {}V{}Q{right} {bottom} {} {bottom}H{}Q{inset} {bottom} {inset} {}V{}Q{inset} {inset} {} {inset}Z",
                inset + a,
                right - b,
                inset + b,
                bottom - c,
                right - c,
                inset + d,
                bottom - d,
                inset + a,
                inset + a
            )
        };
        let outer = path(0.);
        write!(svg, r##"<g transform="translate({x} {y})">"##).unwrap();
        if index == 0 {
            write!(svg, r##"<defs><clipPath id="pane"><path d="{outer}"/></clipPath></defs><g clip-path="url(#pane)"><rect width="{w}" height="{h}" fill="url(#sea)"/><g transform="scale({w} {h})"><path fill="#000" opacity=".18" d="M0 .86C.37 .47 .65 .71 1 .26V1H0Z"/><path fill="#fff" opacity=".22" d="M0 .52C.35 .78 .57 .56 1 .89V1H0Z"/></g></g>"##).unwrap();
        } else {
            write!(
                svg,
                r##"<path fill="#667a91" d="{outer}"/><path fill="url(#ice)" d="{}"/>"##,
                path(0.75)
            )
            .unwrap();
        }
        let color = if index == 0 { "#fff" } else { "#667a91" };
        for dot in [11., 17.8, 24.6] {
            write!(
                svg,
                r##"<rect x="{dot}" y="9" width="4" height="4" rx="2" fill="{color}"/>"##
            )
            .unwrap();
        }
        svg.push_str("</g>");
    }
    svg.push_str("</svg>");
    crate::preview::artwork::Frame::still(svg.into())
}

pub(crate) fn picture_for_notice(notice: &HudNotice) -> Option<NoticePicture> {
    if let Some((current, suggested)) = &notice.comparison {
        Some(NoticePicture::Comparison {
            current: areas(current)?,
            suggested: areas(suggested)?,
            description: notice.text.clone(),
        })
    } else {
        Some(NoticePicture::Applied {
            layout: areas(notice.applied_picture.as_ref()?)?,
            description: notice.text.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::HudPictureSource;
    use crate::toolkit::component::Level;
    use tessera_core::layout::LayoutId;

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
            *current,
            areas(&HudPictureSource::BuiltIn(LayoutId::Tall)).unwrap()
        );
        assert_eq!(
            *suggested,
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
            assert_eq!(sample.len(), 4);
            let expected = picture_frame(sample).raster(150, 105).unwrap();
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
            *layout,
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
                .chunks_exact(4)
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
                .chunks_exact(4)
                .any(|pixel| pixel[3] != 0)
        );
        assert!(left_to_right.suggested_crop[0] > right_to_left.suggested_crop[0]);
        assert_eq!(
            left_to_right.suggested_crop[2..],
            right_to_left.suggested_crop[2..]
        );
    }

    #[test]
    fn swap_picture_plan_is_still_and_ignores_the_active_accent() {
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
        changed.light.preview.accent.fill = crate::preview::PreviewColor(20, 170, 70);
        let tinted = picture
            .raster(PicturePlatform::Windows, &changed, false, false)
            .unwrap();
        assert_eq!(original.pixels, tinted.pixels);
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
        let strategy = HudNotificationStrategy::new(hud, || {
            tessera_core::geometry::Rect::new(0, 0, 1000, 800)
        });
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
}
