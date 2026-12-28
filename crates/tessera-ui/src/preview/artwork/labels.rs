// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Frame, PreviewColor};

/// Native text layer in SVG view-box units. The raster contains its backing.
#[derive(Clone, Debug, PartialEq)]
pub struct ArtworkLabel {
    pub text: String,
    pub center: (f64, f64),
    pub size: f64,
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
                        let (dx, dy) = shift.strip_suffix(')')?.split_once(' ')?;
                        x += dx.parse::<f64>().ok()?;
                        y += dy.parse::<f64>().ok()?;
                    }
                }
                let rgb =
                    u32::from_str_radix(node.attribute("fill")?.strip_prefix('#')?, 16).ok()?;
                let [_, red, green, blue] = rgb.to_be_bytes();
                Some(ArtworkLabel {
                    text: node.text()?.to_owned(),
                    center: (x, y),
                    color: PreviewColor(red, green, blue),
                    size: node.attribute("font-size")?.parse().ok()?,
                    opacity,
                })
            })
            .collect()
    }
}
