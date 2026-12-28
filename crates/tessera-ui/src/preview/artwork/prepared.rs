// SPDX-License-Identifier: GPL-3.0-or-later
use super::{ArtworkLabel, Frame, Playback, Thumbnail};

/// One raster and its native labels, ready for presentation without parsing or painting.
pub struct PaintedFrame {
    pub pixels: Thumbnail,
    pub labels: Vec<ArtworkLabel>,
}
impl Frame {
    pub fn paint(&self, width: u32, height: u32) -> Option<PaintedFrame> {
        let scale = (f64::from(width) / self.view_box.0).min(f64::from(height) / self.view_box.1);
        let mut labels = self.labels();
        for label in &mut labels {
            label.center.0 =
                label.center.0 * scale + (f64::from(width) - self.view_box.0 * scale) / 2.;
            label.center.1 =
                label.center.1 * scale + (f64::from(height) - self.view_box.1 * scale) / 2.;
            label.size *= scale;
        }
        Some(PaintedFrame {
            pixels: self.raster(width, height)?,
            labels,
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
        let (duration_ms, loop_ms, frame_ms) = (first.duration_ms, first.loop_ms, first.frame_ms);
        let mut frames = vec![first.paint(width, height)?];
        for ms in (frame_ms..duration_ms.max(loop_ms)).step_by(frame_ms as usize) {
            frames.push(sample(Playback::At(ms))?.paint(width, height)?);
        }
        if loop_ms == 0 && duration_ms > 0 {
            frames.push(sample(Playback::Still)?.paint(width, height)?);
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
pub struct PreparedSwap {
    frames: Vec<[PaintedFrame; 2]>,
    pub duration_ms: u32,
    pub frame_ms: u32,
}
impl PreparedSwap {
    pub fn new(
        before: &crate::preview::PicturePlan,
        after: &crate::preview::PicturePlan,
        palette: &crate::preview::PreviewPalette,
        size: (u32, u32),
        reduced_motion: bool,
    ) -> Option<Self> {
        let frame_ms = super::super::plan::FRAME_MS;
        let mut frames = Vec::new();
        let paint =
            |plan: &crate::preview::PicturePlan| plan.artwork(palette).paint(size.0, size.1);
        if !reduced_motion {
            let mut left = before.clone();
            let mut right = after.clone();
            let rects = |plan: &crate::preview::PicturePlan| {
                plan.windows.iter().map(|w| w.body.rect).collect::<Vec<_>>()
            };
            let (a, b) = (rects(before), rects(after));
            for t in (0..super::PASS_MS).step_by(frame_ms as usize) {
                let (first, second) =
                    super::swap_frames(&a, &b, before.scene_size, Playback::At(t))?;
                for (window, rect) in left.windows.iter_mut().zip(first) {
                    window.body.rect = rect;
                }
                for (window, rect) in right.windows.iter_mut().zip(second) {
                    window.body.rect = rect;
                }
                frames.push([paint(&left)?, paint(&right)?]);
            }
        }
        frames.push([paint(before)?, paint(after)?]);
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
    pub fn at(&self, elapsed_ms: u32) -> &[PaintedFrame; 2] {
        if elapsed_ms >= self.duration_ms {
            return self.frames.last().unwrap();
        }
        &self.frames[((elapsed_ms % super::PASS_MS) / self.frame_ms) as usize]
    }
}
