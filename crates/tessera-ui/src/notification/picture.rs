// SPDX-License-Identifier: GPL-3.0-or-later
use crate::hud::HudNotice;
use crate::hud::HudPictureSource;
use crate::preview::PreviewRect;
use crate::toolkit::component::Miniature;

#[derive(Clone, Debug, PartialEq)]
pub struct NoticeSample {
    pub miniature: Miniature,
    pub areas: Vec<PreviewRect>,
}
#[cfg(test)]
thread_local! { static RASTER_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

/// The fixed samples belonging to a native notification.
#[derive(Clone, Debug, PartialEq)]
pub enum NoticePicture {
    Comparison {
        current: NoticeSample,
        suggested: NoticeSample,
        description: String,
    },
    Applied {
        layout: NoticeSample,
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
        let full = comparison && platform != PicturePlatform::Freedesktop;
        let (width, height, sample_width, sample_height) = if full {
            (364usize, 180usize, 150u32, 105u32)
        } else {
            (160usize, 112usize, 160u32, 112u32)
        };
        let render = |sample: &NoticeSample| {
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

fn picture_frame(
    sample: &NoticeSample,
    drawn: &crate::toolkit::drawn::DrawnValues,
    dark: bool,
) -> Option<crate::preview::artwork::Frame> {
    use crate::preview::{PictureFit, PreviewRect, miniature_cells, thumbnail_plan};
    let cells = miniature_cells(&sample.miniature);
    let mut plan = thumbnail_plan(
        &cells,
        sample.miniature.hidden,
        drawn,
        224.,
        140.,
        sample.miniature.picture_aspect,
    )?;
    plan.canvas = None;
    plan.scene_size = (224., 140.);
    plan.fit = PictureFit {
        left: 0.,
        top: 0.,
        scale: 1.,
    };
    let picture_width = sample
        .miniature
        .picture_aspect
        .filter(|a| *a > 0.)
        .map_or(224., |a| (140. / a).min(224.));
    let offset = (224. - picture_width) / 2.;
    if let Some(badge) = &mut plan.badge {
        badge.corner = (offset + picture_width - badge.right, 140. - badge.bottom);
    }
    for (cell, rect) in plan.cells.iter_mut().zip(&sample.areas) {
        cell.body.rect = PreviewRect {
            x: offset + picture_width * (7. + rect.x * 216.) / 224.,
            y: 7. + rect.y * 132.,
            width: picture_width * (rect.width * 216. - 6.).max(0.) / 224.,
            height: (rect.height * 132. - 6.).max(0.),
        };
    }
    Some(plan.artwork(crate::preview::preview_palette(drawn, dark)))
}

fn sample(source: &HudPictureSource, mut miniature: Miniature) -> Option<NoticeSample> {
    if let HudPictureSource::BuiltIn(layout) = source {
        miniature = crate::preview::tiles::thumbnail_miniature(
            *layout,
            crate::preview::tiles::HUD_SAMPLE_WINDOWS,
        );
    } else if let Some(first) = miniature.tiled.first_mut() {
        first.main = true;
    }
    Some(NoticeSample {
        miniature,
        areas: areas(source)?,
    })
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
