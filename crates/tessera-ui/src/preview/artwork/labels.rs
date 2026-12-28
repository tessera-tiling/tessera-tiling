// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Frame, PreviewColor};

/// Native text layer in SVG view-box units. The raster contains its backing.
#[derive(Clone, Debug, PartialEq)]
pub struct ArtworkLabel {
    pub text: String,
    pub center: (f64, f64),
    pub size: f64,
    pub weight: u16,
    pub color: PreviewColor,
    pub opacity: f64,
}

impl Frame {
    pub fn labels(&self) -> Vec<ArtworkLabel> {
        if !self.svg().contains("<text ") {
            return Vec::new();
        }
        let doc = roxmltree::Document::parse(self.svg()).expect("valid internal artwork");
        doc.descendants()
            .filter(|n| n.has_tag_name("text"))
            .filter_map(|node| {
                let mut x = node.attribute("x")?.parse::<f64>().ok()?;
                let mut y = node.attribute("y")?.parse::<f64>().ok()?;
                let mut opacity = 1.;
                let mut size = node.attribute("font-size")?.parse::<f64>().ok()?;
                for group in node.ancestors() {
                    if let Some(alpha) = group.attribute("opacity") {
                        opacity *= alpha.parse::<f64>().ok()?;
                    }
                    if opacity == 0. {
                        return None;
                    }
                    if let Some(shift) = group
                        .attribute("transform")
                        .and_then(|v| v.strip_prefix("translate("))
                    {
                        let (xy, rest) = shift.split_once(')')?;
                        let (dx, dy) = xy.split_once(' ')?;
                        let scale = rest
                            .trim()
                            .strip_prefix("scale(")
                            .and_then(|s| s.strip_suffix(')'))
                            .and_then(|s| s.parse::<f64>().ok())
                            .unwrap_or(1.);
                        x = x * scale + dx.parse::<f64>().ok()?;
                        y = y * scale + dy.parse::<f64>().ok()?;
                        size *= scale;
                    }
                }
                let rgb =
                    u32::from_str_radix(node.attribute("fill")?.strip_prefix('#')?, 16).ok()?;
                let [_, red, green, blue] = rgb.to_be_bytes();
                Some(ArtworkLabel {
                    text: node.text()?.to_owned(),
                    center: (x, y),
                    color: PreviewColor(red, green, blue),
                    size,
                    weight: node
                        .attribute("font-weight")
                        .and_then(|w| w.parse().ok())
                        .unwrap_or(600),
                    opacity,
                })
            })
            .collect()
    }
}
