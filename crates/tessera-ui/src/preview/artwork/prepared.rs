// SPDX-License-Identifier: GPL-3.0-or-later
use super::{ArtworkLabel, Frame, Playback, Thumbnail};
/// Maximum bytes retained by one prepared animation, including labels and frame storage.
pub const PREPARED_BYTES_LIMIT: usize = 128 * 1024 * 1024;

fn allocation(width: u32, height: u32, count: usize) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?
        .checked_mul(count)?
        .checked_add(count.checked_mul(std::mem::size_of::<PaintedFrame>())?)
        .filter(|bytes| *bytes <= PREPARED_BYTES_LIMIT)
}

fn labels_size(frame: &PaintedFrame) -> Option<usize> {
    frame
        .labels
        .capacity()
        .checked_mul(std::mem::size_of::<ArtworkLabel>())?
        .checked_add(frame.labels.iter().try_fold(0usize, |total, label| {
            total.checked_add(label.text.capacity())
        })?)
}

fn keep_labels(used: &mut usize, frame: &PaintedFrame) -> Option<()> {
    *used = used.checked_add(labels_size(frame)?)?;
    (*used <= PREPARED_BYTES_LIMIT).then_some(())
}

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
        let (duration_ms, loop_ms, frame_ms) =
            (first.duration_ms, first.loop_ms, first.frame_ms.max(1));
        let count = 1usize
            .checked_add((duration_ms.max(loop_ms).saturating_sub(1) / frame_ms) as usize)?
            .checked_add(usize::from(loop_ms == 0 && duration_ms > 0))?;
        let mut used = allocation(width, height, count)?;
        let mut frames = Vec::with_capacity(count);
        let first = first.paint(width, height)?;
        keep_labels(&mut used, &first)?;
        frames.push(first);
        for ms in (frame_ms..duration_ms.max(loop_ms)).step_by(frame_ms as usize) {
            let frame = sample(Playback::At(ms))?.paint(width, height)?;
            keep_labels(&mut used, &frame)?;
            frames.push(frame);
        }
        if loop_ms == 0 && duration_ms > 0 {
            let frame = sample(Playback::Still)?.paint(width, height)?;
            keep_labels(&mut used, &frame)?;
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
        let count = if reduced_motion {
            1
        } else {
            1 + (super::PASS_MS.saturating_sub(1) / frame_ms + 1) as usize
        };
        let mut used = allocation(size.0, size.1, count.checked_mul(2)?)?;
        let mut frames = Vec::with_capacity(count);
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
                let pair = [paint(&left)?, paint(&right)?];
                for frame in &pair {
                    keep_labels(&mut used, frame)?;
                }
                frames.push(pair);
            }
        }
        let pair = [paint(before)?, paint(after)?];
        for frame in &pair {
            keep_labels(&mut used, frame)?;
        }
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
    pub fn at(&self, elapsed_ms: u32) -> &[PaintedFrame; 2] {
        if elapsed_ms >= self.duration_ms {
            return self.frames.last().unwrap();
        }
        &self.frames[((elapsed_ms % super::PASS_MS) / self.frame_ms) as usize]
    }
}
