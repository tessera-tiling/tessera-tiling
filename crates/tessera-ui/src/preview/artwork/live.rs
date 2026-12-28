// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::{PaletteRole, PicturePlan};
use super::{Artwork, Frame, PreviewColor, PreviewPalette, PreviewRect};
use crate::accent::{legible_accent, legible_text};
use crate::toolkit::appearance::classify_color_scheme;
use std::fmt::Write;

fn rgb(PreviewColor(r, g, b): PreviewColor) -> [u8; 3] {
    [r, g, b]
}
fn mix(a: [u8; 3], b: [u8; 3], ratio: f64) -> [u8; 3] {
    std::array::from_fn(|i| {
        (f64::from(a[i]) * ratio + f64::from(b[i]) * (1. - ratio)).round() as u8
    })
}

pub(super) fn tint(svg: &str, dark: bool, p: &PreviewPalette) -> String {
    let paper = rgb(p.canvas);
    let scheme = classify_color_scheme(None, Some(paper.map(|c| f32::from(c) / 255.)));
    let accent = rgb(p.accent.fill);
    let primary = legible_text(accent, &[paper], scheme);
    let rim = legible_accent(
        mix(
            rgb(p.ink),
            mix(accent, paper, 0.43),
            if dark { 0.46 } else { 0.5 },
        ),
        &[paper],
        scheme,
    );
    let colors = if dark {
        [
            "#96c0f1", "#6fa1db", "#334050", "#435974", "#95a3b3", "#78aeed",
        ]
    } else {
        [
            "#3f82d9", "#1757aa", "#e4edfa", "#bdd4f2", "#667a91", "#1d6cd2",
        ]
    };
    let replacements = [
        mix([255; 3], primary, if dark { 0.22 } else { 0.15 }),
        mix([0; 3], primary, if dark { 0.075 } else { 0.19 }),
        mix(accent, paper, if dark { 0.22 } else { 0.12 }),
        mix(accent, paper, if dark { 0.4 } else { 0.29 }),
        rim,
        primary,
    ]
    .map(crate::accent::to_hex);
    let mut result = String::with_capacity(svg.len());
    let mut from = 0;
    for (i, _) in svg.match_indices('#') {
        if let Some(index) = colors.iter().position(|c| svg[i..].starts_with(c)) {
            result.push_str(&svg[from..i]);
            result.push_str(&replacements[index]);
            from = i + 7;
        }
    }
    result.push_str(&svg[from..]);
    result
}

fn layers(source: &'static str) -> (&'static str, &'static str) {
    let gradients = source
        .split_once("<defs>")
        .unwrap()
        .1
        .split_once("<clipPath")
        .unwrap()
        .0;
    let wave = source
        .split_once("<g transform=\"scale(")
        .unwrap()
        .1
        .split_once('>')
        .unwrap()
        .1
        .split_once("</g>")
        .unwrap()
        .0;
    (gradients, wave)
}

impl PicturePlan {
    /// A sampled live picture, including the geometry supplied by custom layouts.
    pub fn artwork(&self, palette: &PreviewPalette) -> Frame {
        let dark =
            classify_color_scheme(None, Some(rgb(palette.canvas).map(|c| f32::from(c) / 255.)))
                .is_dark();
        let (gradients, wave) = layers(
            Artwork::Diagram(super::Diagram::Monitors)
                .source(dark)
                .unwrap(),
        );
        let (width, height) = self.scene_size;
        let scale = self.fit.scale;
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><defs>{gradients}</defs>"#
        );
        if let Some(canvas) = self.canvas {
            let ink = palette.color(canvas.fill).hex();
            write!(svg,r#"<style>.canvas{{fill:{ink}}}</style><rect class="canvas" width="{width}" height="{height}" rx="{}" opacity="{}"/>"#,canvas.shape.radius,canvas.opacity).unwrap();
        }
        let paper = palette.canvas.hex();
        let ink = crate::accent::to_hex(legible_text(
            rgb(palette.ink),
            &[rgb(palette.canvas)],
            classify_color_scheme(None, Some(rgb(palette.canvas).map(|c| f32::from(c) / 255.))),
        ));
        let label = |svg: &mut String, text: &str, x: f64, y: f64, size: f64| {
            if text.is_empty() {
                return;
            }
            let w = size * (text.chars().count() as f64 * 0.7 + 0.7);
            let h = size * 1.3;
            let text = text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            write!(svg,r#"<rect x="{}" y="{}" width="{w}" height="{h}" rx="{}" fill="{paper}"/><text x="{x}" y="{y}" dy=".35em" text-anchor="middle" font-size="{size}" fill="{ink}">{text}</text>"#,x-w/2.,y-h/2.,h/2.).unwrap();
        };
        let mut pane = |rect: PreviewRect, fill: PaletteRole, opacity: f64, index: usize| {
            let PreviewRect {
                x,
                y,
                width: w,
                height: h,
            } = rect;
            if w <= 0. || h <= 0. || opacity <= 0. {
                return;
            }
            let main = fill == PaletteRole::AccentFill;
            let gradient = if main { "sea" } else { "ice" };
            let rim = if dark { "#95a3b3" } else { "#667a91" };
            let border = if width * scale < 60. {
                0.6
            } else if width * scale >= 320. {
                1.
            } else {
                0.75
            };
            let cap = w.min(h) / 2.;
            let r = (width * 0.07).min(16. / scale).min(cap);
            let inner = (width * 0.022).min(6. / scale).min(cap);
            let corner = |outer: bool| if outer { r } else { inner };
            let left = x <= 4. / scale;
            let right = x + w >= width - 4. / scale;
            let top = y <= 4. / scale;
            let bottom = y + h >= height - 4. / scale;
            let (a, b, c, d) = (
                corner(left && top),
                corner(right && top),
                corner(right && bottom),
                corner(left && bottom),
            );
            let class = if main { "accent" } else { "window" };
            write!(svg,r##"<g class="{class}" opacity="{opacity}" transform="translate({x} {y})"><defs><path id="p{index}" d="M{a} 0H{}A{b} {b} 0 0 1 {w} {b}V{}A{c} {c} 0 0 1 {} {h}H{d}A{d} {d} 0 0 1 0 {}V{a}A{a} {a} 0 0 1 {a} 0Z"/><clipPath id="c{index}"><use href="#p{index}"/></clipPath></defs><g clip-path="url(#c{index})"><rect width="{w}" height="{h}" fill="url(#{gradient})"/>"##,w-b,h-c,w-c,h-d).unwrap();
            if main {
                write!(svg, r#"<g transform="scale({w} {h})">{wave}</g>"#).unwrap();
            }
            if w * scale >= 28. && h * scale >= 16. {
                let ink = if main {
                    palette.accent.dots
                } else {
                    palette.window.dots
                }
                .hex();
                for x in [4., 7., 10.] {
                    write!(
                        svg,
                        r#"<circle cx="{}" cy="{}" r="{}" fill="{ink}"/>"#,
                        x / scale,
                        4. / scale,
                        1. / scale
                    )
                    .unwrap();
                }
            }
            if let Some(cell) = index
                .checked_sub(self.windows.len())
                .and_then(|i| self.cells.get(i))
            {
                label(
                    &mut svg,
                    &cell.letter,
                    w / 2.,
                    h / 2.,
                    cell.letter_size.min(w / 1.5).min(h / 1.5),
                );
            }
            if !main {
                write!(
                    svg,
                    r##"<use href="#p{index}" fill="none" stroke="{rim}" stroke-width="{}"/>"##,
                    2. * border / scale
                )
                .unwrap();
            }
            svg.push_str("</g></g>");
        };
        for (i, window) in self.windows.iter().enumerate() {
            pane(window.body.rect, window.fill, window.opacity, i);
        }
        for (i, cell) in self.cells.iter().enumerate() {
            pane(cell.body.rect, cell.fill, 1., self.windows.len() + i);
        }
        if let Some(badge) = &self.badge {
            let x = badge.corner.0 - badge.width() / 2.;
            let y = badge.corner.1 - badge.height / 2.;
            if width * scale < 60. {
                let count = badge
                    .label
                    .trim_start_matches('+')
                    .parse::<usize>()
                    .unwrap()
                    .min(4);
                let w = (count * 2 + 1) as f64 / scale;
                let x = (width - w) / 2.;
                let y = height / 2. - 2. / scale;
                write!(
                    svg,
                    r#"<rect x="{x}" y="{y}" width="{w}" height="{}" fill="{paper}"/>"#,
                    4. / scale
                )
                .unwrap();
                for i in 0..count {
                    write!(
                        svg,
                        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{ink}"/>"#,
                        x + (2 * i + 1) as f64 / scale,
                        y + 1. / scale,
                        1. / scale,
                        2. / scale
                    )
                    .unwrap();
                }
            } else {
                label(&mut svg, &badge.label, x, y, badge.text_size);
            }
        }
        svg.push_str("</svg>");
        Frame(tint(&svg, dark, palette).into())
    }
}
