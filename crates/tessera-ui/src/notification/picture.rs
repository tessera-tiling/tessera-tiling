// SPDX-License-Identifier: GPL-3.0-or-later
use crate::hud::HudNotice;
use crate::hud::HudPictureSource;
use crate::preview::PreviewRect;
use crate::toolkit::component::Miniature;

#[cfg(test)]
thread_local! { static RASTER_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

/// The fixed samples belonging to a native notification.
#[derive(Clone, Debug, PartialEq)]
pub enum NoticePicture {
    Comparison {
        current: Miniature,
        suggested: Miniature,
        description: String,
    },
    Applied {
        layout: Miniature,
        description: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PicturePlatform {
    Freedesktop,
    Macos,
    Windows,
}

/// The size of the picture of a comparison, in pixels.
const COMPARISON: (usize, usize) = (364, 180);

/// Where the two samples of a comparison stand in its picture, in pixels. The arrow stands in the
/// middle of the picture.
struct Places {
    sample: (u32, u32),
    left: usize,
    right: usize,
    top: usize,
}

impl PicturePlatform {
    /// `None` where a notice shows one sample.
    fn places(self) -> Option<Places> {
        match self {
            Self::Freedesktop => None,
            Self::Macos => Some(Places {
                sample: (150, 105),
                left: 16,
                right: 198,
                top: 38,
            }),
            // A banner shows the whole picture. Notification Center shows its first 334 pixels, and
            // the frame of the notice covers the last ones of them.
            Self::Windows => Some(Places {
                sample: (130, 91),
                left: 34,
                right: 200,
                top: 44,
            }),
        }
    }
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
        drawn: &crate::toolkit::drawn::DrawnValues,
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
        let places = if comparison { platform.places() } else { None };
        let ((width, height), (sample_width, sample_height)) = match &places {
            Some(places) => (COMPARISON, places.sample),
            None => ((160, 112), (160, 112)),
        };
        let render = |sample: &Miniature| {
            picture_frame(sample, drawn, dark)?.raster(sample_width, sample_height)
        };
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
        let crop = if let Some(places) = places {
            let first = render(current)?;
            let (left, right) = if rtl {
                (&second, &first)
            } else {
                (&first, &second)
            };
            copy(&mut pixels, left, places.left, places.top, false);
            copy(&mut pixels, right, places.right, places.top, false);
            let arrow = Artwork::Icon("arrow")
                .frame(dark, None, None, Playback::Still)?
                .raster(20, 20)?;
            copy(&mut pixels, &arrow, 172, 80, rtl);
            let x = if rtl { places.left } else { places.right };
            [
                x as f64 / width as f64,
                places.top as f64 / height as f64,
                f64::from(sample_width) / width as f64,
                f64::from(sample_height) / height as f64,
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

fn normalized(
    area: tessera_core::geometry::Rect,
    frame: tessera_core::geometry::Rect,
) -> PreviewRect {
    let bounds = crate::toolkit::drawn::PREVIEW_AREA;
    PreviewRect {
        x: (f64::from(frame.x()) - f64::from(area.x())) * f64::from(bounds.width())
            / f64::from(area.width()),
        y: (f64::from(frame.y()) - f64::from(area.y())) * f64::from(bounds.height())
            / f64::from(area.height()),
        width: f64::from(frame.width()) * f64::from(bounds.width()) / f64::from(area.width()),
        height: f64::from(frame.height()) * f64::from(bounds.height()) / f64::from(area.height()),
    }
}

fn picture_plan(
    sample: &Miniature,
    drawn: &crate::toolkit::drawn::DrawnValues,
) -> Option<crate::preview::PicturePlan> {
    let mut cells = crate::preview::miniature_cells(sample);
    let bounds = crate::toolkit::drawn::PREVIEW_AREA;
    for cell in &mut cells {
        let rect = cell.rect;
        cell.rect = PreviewRect {
            x: 7. + rect.x * 216. / f64::from(bounds.width()),
            y: 7. + rect.y * 132. / f64::from(bounds.height()),
            width: (rect.width * 216. / f64::from(bounds.width()) - 6.).max(0.),
            height: (rect.height * 132. / f64::from(bounds.height()) - 6.).max(0.),
        };
    }
    let mut values = *drawn;
    values.preview.area = tessera_core::geometry::Rect::new(0, 0, 224, 140)?;
    let mut plan = crate::preview::thumbnail_plan(
        &cells,
        sample.hidden,
        &values,
        224.,
        140.,
        sample.picture_aspect,
    )?;
    plan.canvas = None;
    Some(plan)
}

fn picture_frame(
    sample: &Miniature,
    drawn: &crate::toolkit::drawn::DrawnValues,
    dark: bool,
) -> Option<crate::preview::artwork::Frame> {
    Some(picture_plan(sample, drawn)?.artwork(crate::preview::preview_palette(drawn, dark)))
}

fn sample(source: &HudPictureSource, mut miniature: Miniature) -> Option<Miniature> {
    match source {
        HudPictureSource::BuiltIn(layout) => {
            miniature = crate::preview::tiles::thumbnail_miniature(
                *layout,
                crate::preview::tiles::HUD_SAMPLE_WINDOWS,
            );
            let scene = crate::preview::build_scene(*layout, &Default::default())?;
            let mut frames = Vec::new();
            for window in scene.windows {
                if !frames.contains(&window.frame) {
                    frames.push(window.frame);
                }
            }
            for (piece, frame) in miniature
                .tiled
                .iter_mut()
                .chain(&mut miniature.floating)
                .zip(frames)
            {
                piece.rect = normalized(scene.area, frame);
            }
        }
        HudPictureSource::Evaluated {
            area, placements, ..
        } => {
            for piece in miniature.tiled.iter_mut().chain(&mut miniature.floating) {
                let frame = placements
                    .iter()
                    .find(|p| Some(p.window) == piece.window)?
                    .frame;
                piece.rect = normalized(*area, frame);
            }
        }
    }
    Some(miniature)
}
pub(crate) fn picture_for_notice(notice: &HudNotice) -> Option<NoticePicture> {
    let mut card = notice.clone();
    let receipt = card.comparison.is_none();
    if receipt {
        let applied = card.applied_picture.clone()?;
        card.comparison = Some((applied.clone(), applied));
    }
    let tree = crate::toolkit::hud::hud(&card);
    let parts = crate::toolkit::hud::HudParts::of(&tree)?.comparison?;
    let (current, suggested) = card.comparison.as_ref()?;
    let now = sample(current, parts.now.miniature.clone()?)?;
    let next = sample(suggested, parts.suggested.miniature.clone()?)?;
    if receipt {
        Some(NoticePicture::Applied {
            layout: next,
            description: notice.text.clone(),
        })
    } else {
        Some(NoticePicture::Comparison {
            current: now,
            suggested: next,
            description: notice.text.clone(),
        })
    }
}

#[cfg(test)]
mod tests;
