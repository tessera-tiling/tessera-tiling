// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Frame, Playback, Thumbnail};
/// Maximum bytes retained by one prepared animation, including frame storage.
pub const PREPARED_BYTES_LIMIT: usize = 128 * 1024 * 1024;

fn allocation(width: u32, height: u32, count: usize) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?
        .checked_mul(count)?
        .checked_add(count.checked_mul(std::mem::size_of::<PaintedFrame>())?)
        .filter(|bytes| *bytes <= PREPARED_BYTES_LIMIT)
}

/// One complete raster, ready for presentation without parsing or painting.
pub struct PaintedFrame {
    pub pixels: Thumbnail,
}
impl Frame {
    pub fn paint(&self, width: u32, height: u32) -> Option<PaintedFrame> {
        Some(PaintedFrame {
            pixels: self.raster(width, height)?,
        })
    }
}

/// Owned by the open picture. Replace it on input, scale or appearance changes.
pub struct PreparedAnimation {
    frames: Vec<PaintedFrame>,
    pub duration_ms: u32,
    pub loop_ms: u32,
    pub frame_ms: u32,
}
impl PreparedAnimation {
    /// Prepare before starting the presentation clock. A still allocates one frame.
    pub fn new(
        width: u32,
        height: u32,
        mut sample: impl FnMut(Playback) -> Option<Frame>,
    ) -> Option<Self> {
        let first = sample(Playback::At(0))?;
        let (duration_ms, loop_ms, frame_ms) =
            (first.duration_ms, first.loop_ms, first.frame_ms.max(1));
        let count = 1usize
            .checked_add((duration_ms.max(loop_ms).saturating_sub(1) / frame_ms) as usize)?
            .checked_add(usize::from(loop_ms == 0 && duration_ms > 0))?;
        allocation(width, height, count)?;
        let mut frames = Vec::with_capacity(count);
        let first = first.paint(width, height)?;
        frames.push(first);
        for ms in (frame_ms..duration_ms.max(loop_ms)).step_by(frame_ms as usize) {
            let frame = sample(Playback::At(ms))?.paint(width, height)?;
            frames.push(frame);
        }
        if loop_ms == 0 && duration_ms > 0 {
            let frame = sample(Playback::Still)?.paint(width, height)?;
            frames.push(frame);
        }
        Some(Self {
            frames,
            duration_ms,
            loop_ms,
            frame_ms,
        })
    }
    pub fn at(&self, elapsed_ms: u32) -> &PaintedFrame {
        let t = if self.loop_ms > 0 {
            elapsed_ms % self.loop_ms
        } else if elapsed_ms >= self.duration_ms {
            return self.frames.last().unwrap();
        } else {
            elapsed_ms
        };
        &self.frames[(t / self.frame_ms) as usize]
    }
}

/// Prepare a single pass. Both passes share the same pixels, and the final pair stays still.
#[derive(Debug)]
pub struct PreparedSwap<T = PaintedFrame> {
    frames: Vec<[T; 2]>,
    pub duration_ms: u32,
    pub frame_ms: u32,
}
impl PreparedSwap {
    /// Prepares both sample thumbnails using the HUD card's own thumbnail plan.
    pub fn for_hud(
        before: &crate::toolkit::component::Miniature,
        after: &crate::toolkit::component::Miniature,
        drawn: &crate::toolkit::drawn::DrawnValues,
        size: (u32, u32),
        dark: bool,
        reduced_motion: bool,
    ) -> Option<Self> {
        let frame_ms = super::super::plan::FRAME_MS;
        let count = if reduced_motion {
            1
        } else {
            1 + (super::PASS_MS.saturating_sub(1) / frame_ms + 1) as usize
        };
        allocation(size.0, size.1, count.checked_mul(2)?)?;
        let render = |playback| {
            let (left, right) = super::comparison_miniatures(before, after, playback)?;
            Some([
                hud_thumbnail_frame(&left, drawn, dark)?.paint(size.0, size.1)?,
                hud_thumbnail_frame(&right, drawn, dark)?.paint(size.0, size.1)?,
            ])
        };
        let mut frames = Vec::with_capacity(count);
        if !reduced_motion {
            for time in (0..super::PASS_MS).step_by(frame_ms as usize) {
                frames.push(render(Playback::At(time))?);
            }
        }
        frames.push(render(Playback::Still)?);
        Some(Self {
            frames,
            duration_ms: if reduced_motion {
                0
            } else {
                2 * super::PASS_MS
            },
            frame_ms,
        })
    }

    pub fn new(
        before: &crate::preview::PicturePlan,
        after: &crate::preview::PicturePlan,
        palette: &crate::preview::PreviewPalette,
        size: (u32, u32),
        reduced_motion: bool,
    ) -> Option<Self> {
        if before.windows.len() != after.windows.len()
            || before.cells.len() != after.cells.len()
            || before.windows.len() + before.cells.len() < 2
            || before.scene_size != after.scene_size
        {
            return None;
        }
        let frame_ms = super::super::plan::FRAME_MS;
        let count = if reduced_motion {
            1
        } else {
            1 + (super::PASS_MS.saturating_sub(1) / frame_ms + 1) as usize
        };
        allocation(size.0, size.1, count.checked_mul(2)?)?;
        let mut frames = Vec::with_capacity(count);
        let paint =
            |plan: &crate::preview::PicturePlan| plan.artwork(palette).paint(size.0, size.1);
        if !reduced_motion {
            let mut left = before.clone();
            let mut right = after.clone();
            let rects = |plan: &crate::preview::PicturePlan| {
                plan.windows
                    .iter()
                    .map(|w| w.body.rect)
                    .chain(plan.cells.iter().map(|c| c.body.rect))
                    .collect::<Vec<_>>()
            };
            let (a, b) = (rects(before), rects(after));
            for t in (0..super::PASS_MS).step_by(frame_ms as usize) {
                let (first, second) =
                    super::swap_frames(&a, &b, before.scene_size, Playback::At(t))?;
                for (rect, value) in left
                    .windows
                    .iter_mut()
                    .map(|w| &mut w.body.rect)
                    .chain(left.cells.iter_mut().map(|c| &mut c.body.rect))
                    .zip(first)
                {
                    *rect = value;
                }
                for (rect, value) in right
                    .windows
                    .iter_mut()
                    .map(|w| &mut w.body.rect)
                    .chain(right.cells.iter_mut().map(|c| &mut c.body.rect))
                    .zip(second)
                {
                    *rect = value;
                }
                let pair = [paint(&left)?, paint(&right)?];
                frames.push(pair);
            }
        }
        let pair = [paint(before)?, paint(after)?];
        frames.push(pair);
        Some(Self {
            frames,
            duration_ms: if reduced_motion {
                0
            } else {
                2 * super::PASS_MS
            },
            frame_ms,
        })
    }
    /// Converts every prepared frame once, before presentation starts.
    pub fn map<T>(
        self,
        mut convert: impl FnMut(PaintedFrame) -> Option<T>,
    ) -> Option<PreparedSwap<T>> {
        let frames = self
            .frames
            .into_iter()
            .map(|[left, right]| Some([convert(left)?, convert(right)?]))
            .collect::<Option<Vec<_>>>()?;
        Some(PreparedSwap {
            frames,
            duration_ms: self.duration_ms,
            frame_ms: self.frame_ms,
        })
    }
}

impl<T> PreparedSwap<T> {
    pub fn at(&self, elapsed_ms: u32) -> &[T; 2] {
        if elapsed_ms >= self.duration_ms {
            return self.frames.last().unwrap();
        }
        &self.frames[((elapsed_ms % super::PASS_MS) / self.frame_ms) as usize]
    }
}

fn hud_thumbnail_frame(
    miniature: &crate::toolkit::component::Miniature,
    drawn: &crate::toolkit::drawn::DrawnValues,
    dark: bool,
) -> Option<Frame> {
    use std::fmt::Write;
    let plan = crate::preview::tiles::card_thumbnail_plan(miniature, drawn);
    let color = |value: crate::toolkit::names::ColorSpec| {
        let c = value.resolve(dark);
        (
            format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue),
            f64::from(c.alpha_percent) / 100.,
        )
    };
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}">"#,
        plan.size.0, plan.size.1
    );
    let (fill, opacity) = color(plan.backdrop_fill);
    let rect = plan.backdrop.rect;
    write!(svg, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{fill}" fill-opacity="{opacity}"/>"#, rect.x, rect.y, rect.width, rect.height, plan.backdrop.radius).ok()?;
    for tile in &plan.tiles {
        let (fill, alpha) = color(tile.fill);
        let (stroke, stroke_alpha) = color(tile.stroke);
        let rect = tile.shape.rect;
        write!(svg, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{fill}" fill-opacity="{alpha}" stroke="{stroke}" stroke-opacity="{stroke_alpha}" stroke-width="{}""#, rect.x, rect.y, rect.width, rect.height, tile.shape.radius, tile.stroke_width).ok()?;
        if let Some((dash, gap)) = tile.dash {
            write!(svg, r#" stroke-dasharray="{dash} {gap}""#).ok()?;
        }
        svg.push_str("/>");
    }
    if let Some(badge) = &plan.badge {
        let shape = badge.shape(badge.label.chars().count() as f64 * badge.text_size * 0.65);
        let (fill, alpha) = color(badge.fill);
        let (ink, ink_alpha) = color(badge.ink);
        let rect = shape.rect;
        write!(svg, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{fill}" fill-opacity="{alpha}"/><text x="{}" y="{}" text-anchor="middle" dominant-baseline="central" font-size="{}" fill="{ink}" fill-opacity="{ink_alpha}">{}</text>"#, rect.x, rect.y, rect.width, rect.height, shape.radius, rect.x + rect.width / 2., rect.y + rect.height / 2., badge.text_size, badge.label).ok()?;
    }
    svg.push_str("</svg>");
    Some(Frame::still(svg.into()))
}
