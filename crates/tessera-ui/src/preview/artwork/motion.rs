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
    let svg = format!("{head}{run}</svg>");
    let doc = roxmltree::Document::parse(&svg).ok()?;
    let mut edits = Vec::new();
    let mut finished = true;
    for node in doc
        .descendants()
        .filter(|n| n.has_tag_name("animate") || n.has_tag_name("animateTransform"))
    {
        let parent = node.parent()?;
        let attr = node.attribute("attributeName")?;
        let mut sample = value(node, ms)?;
        finished &= ms
            >= node
                .attribute("dur")?
                .strip_suffix("ms")?
                .parse::<u32>()
                .ok()?;
        if let Some(transform) = node.attribute("type") {
            sample = format!("{transform}({sample})");
        }
        if let Some(old) = parent.attribute_node(attr) {
            edits.push((old.range_value(), sample));
        } else {
            let pos = parent.range().start + 1 + parent.tag_name().name().len();
            edits.push((pos..pos, format!(" {attr}=\"{sample}\"")));
        }
        edits.push((node.range(), String::new()));
    }
    if finished {
        return Some(settled());
    }
    edits.sort_unstable_by_key(|e| e.0.start);
    let mut result = String::with_capacity(svg.len());
    let mut offset = 0;
    for (range, replacement) in edits {
        result.push_str(&svg[offset..range.start]);
        result.push_str(&replacement);
        offset = range.end;
    }
    result.push_str(&svg[offset..]);
    Some(Cow::Owned(result))
}
