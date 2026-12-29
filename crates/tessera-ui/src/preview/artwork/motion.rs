// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::{ease, easing::cubic_bezier};
use super::{Cow, PreviewRect};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Playback {
    Still,
    At(u32),
}
impl Playback {
    pub const fn at(ms: u32, reduced: bool, replay: bool) -> Self {
        if reduced && !replay {
            Self::Still
        } else {
            Self::At(ms)
        }
    }

    /// Select the frame at an elapsed time, wrapping loops and settling finite animations.
    pub fn scheduled(
        duration_ms: u32,
        loop_ms: u32,
        frame_ms: u32,
        elapsed_ms: u128,
        reduced: bool,
    ) -> Self {
        if reduced {
            return Self::Still;
        }
        let time = if loop_ms > 0 {
            (elapsed_ms % u128::from(loop_ms)) as u32
        } else if elapsed_ms >= u128::from(duration_ms) {
            return Self::Still;
        } else {
            elapsed_ms as u32
        };
        let interval = frame_ms.max(1);
        Self::At(time / interval * interval)
    }
}

pub const PASS_MS: u32 = 2450;

/// Both lists are in window identity order, before stacking hides any duplicates.
pub fn swap_frames(
    before: &[PreviewRect],
    after: &[PreviewRect],
    size: (f64, f64),
    playback: Playback,
) -> Option<(Vec<PreviewRect>, Vec<PreviewRect>)> {
    if before.len() != after.len() || before.len() < 2 {
        return None;
    }
    let mut left = before.to_vec();
    let Playback::At(ms) = playback else {
        return Some((left, after.to_vec()));
    };
    if ms >= 2 * PASS_MS {
        return Some((left, after.to_vec()));
    }
    let t = f64::from(ms % PASS_MS) / f64::from(PASS_MS);
    let slide = |from: f64, to: f64| cubic_bezier([0.2, 0.8, 0.2, 1.], (t - from) / (to - from));
    let approach = slide(0.06, 0.22) - slide(0.28, 0.42);
    for (i, sign) in [(0, 1.), (left.len() - 1, -1.)] {
        left[i].x += size.0 * 0.16 * sign * approach;
        left[i].y += size.1 * 0.08 * sign * approach;
    }
    let progress = slide(0.45, 0.7);
    let lerp = |a: f64, b: f64| a + (b - a) * progress;
    let right = before
        .iter()
        .zip(after)
        .map(|(a, b)| PreviewRect {
            x: lerp(a.x, b.x),
            y: lerp(a.y, b.y),
            width: lerp(a.width, b.width),
            height: lerp(a.height, b.height),
        })
        .collect();
    Some((left, right))
}

/// Produces the two fixed HUD samples at one point in the comparison.
/// The existing HUD thumbnail painter supplies their styling and accent.
pub fn comparison_miniatures(
    before: &crate::toolkit::component::Miniature,
    after: &crate::toolkit::component::Miniature,
    playback: Playback,
) -> Option<(
    crate::toolkit::component::Miniature,
    crate::toolkit::component::Miniature,
)> {
    let identities = |mini: &crate::toolkit::component::Miniature| {
        mini.tiled
            .iter()
            .chain(&mini.floating)
            .map(|piece| piece.window)
            .collect::<Vec<_>>()
    };
    let before_ids = identities(before);
    if before_ids.len() < 2 || before_ids != identities(after) {
        return Some((before.clone(), after.clone()));
    }
    let rects = |mini: &crate::toolkit::component::Miniature| {
        mini.tiled
            .iter()
            .chain(&mini.floating)
            .map(|piece| piece.rect)
            .collect::<Vec<_>>()
    };
    let size = crate::toolkit::drawn::PREVIEW_AREA;
    let (left_rects, right_rects) = swap_frames(
        &rects(before),
        &rects(after),
        (f64::from(size.width()), f64::from(size.height())),
        playback,
    )?;
    let mut left = before.clone();
    let mut right = after.clone();
    for (piece, rect) in left
        .tiled
        .iter_mut()
        .chain(&mut left.floating)
        .zip(left_rects)
    {
        piece.rect = rect;
    }
    for (piece, rect) in right
        .tiled
        .iter_mut()
        .chain(&mut right.floating)
        .zip(right_rects)
    {
        piece.rect = rect;
    }
    Some((left, right))
}
// Approved paths use the same command sequence at both ends of each segment.
fn interpolate(a: &str, b: &str, t: f64) -> Option<String> {
    if a == b || t <= 0. {
        return Some(a.to_owned());
    }
    if t >= 1. {
        return Some(b.to_owned());
    }
    let number = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-');
    let mut target = b.split(|c| !number(c)).filter(|s| !s.is_empty());
    let mut result = String::with_capacity(a.len());
    let mut rest = a;
    while let Some(i) = rest.find(number) {
        result.push_str(&rest[..i]);
        rest = &rest[i..];
        let n = rest.find(|c| !number(c)).unwrap_or(rest.len());
        let x = rest[..n].parse::<f64>().ok()?;
        let y = target.next()?.parse::<f64>().ok()?;
        write!(result, "{:.4}", x + (y - x) * t).ok()?;
        rest = &rest[n..];
    }
    result.push_str(rest);
    Some(result)
}

fn value(node: roxmltree::Node<'_, '_>, ms: u32) -> Option<String> {
    let dur = node
        .attribute("dur")?
        .strip_suffix("ms")?
        .parse::<u32>()
        .ok()?;
    let at = f64::from(ms) / f64::from(dur);
    let mut values = node.attribute("values")?.split(';');
    let mut splines = node.attribute("keySplines")?.split(';');
    let mut prev = values.next()?;
    let mut start = 0.;
    for end in node.attribute("keyTimes")?.split(';').skip(1) {
        let end = end.parse::<f64>().ok()?;
        let next = values.next()?;
        let spline = splines.next()?;
        if at < end {
            let t = (at - start) / (end - start);
            return interpolate(prev, next, if spline == "0 0 1 1" { t } else { ease(t) });
        }
        start = end;
        prev = next;
    }
    Some(prev.to_owned())
}

struct Timeline {
    doc: roxmltree::Document<'static>,
    duration: u32,
    edits: Vec<(std::ops::Range<usize>, Option<roxmltree::NodeId>, bool)>,
}

impl Timeline {
    fn compile(source: &'static str) -> Option<Self> {
        let doc = roxmltree::Document::parse(source).ok()?;
        let run = doc
            .descendants()
            .find(|n| n.attribute("class") == Some("run"))?;
        let mut edits = Vec::new();
        let mut duration = 0;
        for node in run
            .descendants()
            .filter(|n| n.has_tag_name("animate") || n.has_tag_name("animateTransform"))
        {
            let parent = node.parent()?;
            let attr = node.attribute("attributeName")?;
            duration = duration.max(
                node.attribute("dur")?
                    .strip_suffix("ms")?
                    .parse::<u32>()
                    .ok()?,
            );
            if let Some(old) = parent.attribute_node(attr) {
                edits.push((old.range_value(), Some(node.id()), false));
            } else {
                let pos = parent.range().start + 1 + parent.tag_name().name().len();
                edits.push((pos..pos, Some(node.id()), true));
            }
            edits.push((node.range(), None, false));
        }
        edits.sort_unstable_by_key(|e| e.0.start);
        Some(Self {
            doc,
            duration,
            edits,
        })
    }
}

// Only built-in, immutable files reach this cache. Never retain user data or tinted frames.
fn timeline(source: &'static str) -> Option<std::sync::Arc<Timeline>> {
    use std::sync::{Arc, LazyLock, Mutex};
    static TRACKS: LazyLock<Mutex<std::collections::HashMap<usize, Arc<Timeline>>>> =
        LazyLock::new(Default::default);
    let mut tracks = TRACKS.lock().unwrap();
    let key = source.as_ptr() as usize;
    if let Some(t) = tracks.get(&key) {
        return Some(Arc::clone(t));
    }
    let t = Arc::new(Timeline::compile(source)?);
    tracks.insert(key, Arc::clone(&t));
    Some(t)
}

pub(super) fn duration(source: &'static str) -> u32 {
    if !source.contains("<style>") {
        return 0;
    }
    timeline(source).map_or(0, |t| t.duration)
}

pub(super) fn sample(source: &'static str, playback: Playback) -> Option<Cow<'static, str>> {
    let Some((head, groups)) = source.split_once("<style>") else {
        return Some(Cow::Borrowed(source));
    };
    let (run, still) = groups
        .split_once("<g class=\"run\">")?
        .1
        .split_once("</g><g class=\"still\">")?;
    let settled = || {
        Cow::Owned(format!(
            "{head}{}</svg>",
            still.rsplit_once("</g>").unwrap().0
        ))
    };
    let Playback::At(ms) = playback else {
        return Some(settled());
    };
    let tracks = timeline(source)?;
    if ms >= tracks.duration {
        return Some(settled());
    }
    let mut result = String::with_capacity(still.len());
    result.push_str(head);
    let mut offset = run.as_ptr() as usize - source.as_ptr() as usize;
    let end = offset + run.len();
    for (range, id, insert) in &tracks.edits {
        result.push_str(&source[offset..range.start]);
        offset = range.end;
        if let Some(id) = id {
            let node = tracks.doc.get_node(*id)?;
            if *insert {
                write!(result, " {}=\"", node.attribute("attributeName")?).ok()?;
            }
            let sample = value(node, ms)?;
            if let Some(transform) = node.attribute("type") {
                write!(result, "{transform}({sample})").ok()?;
            } else {
                result.push_str(&sample);
            }
            if *insert {
                result.push('"');
            }
        }
    }
    result.push_str(&source[offset..end]);
    result.push_str("</svg>");
    Some(Cow::Owned(result))
}
