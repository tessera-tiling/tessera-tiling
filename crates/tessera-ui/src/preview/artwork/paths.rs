// SPDX-License-Identifier: GPL-3.0-or-later
//! Pre-clipped paths for SVG readers without clipPath support.
use super::{Artwork, Diagram, PreviewPalette};
use crate::preview::ScreenPlan;
use std::{fmt::Write, sync::LazyLock};

pub(super) fn screen(out: &mut String, plan: &ScreenPlan, p: &PreviewPalette) {
    let shape = plan.frame;
    let r = shape.rect;
    let g = plan.gradient;
    let ink = p.ink.hex();
    write!(out,r#"<defs><linearGradient id="screen" x2="100%" y2="100%"><stop stop-color="{}" stop-opacity="{}"/><stop offset="1" stop-color="{}" stop-opacity="{}"/></linearGradient></defs><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="url(#screen)" stroke="{ink}" stroke-width="{}" stroke-opacity="{}"/>"#,p.accent.fill.hex(),g.start_opacity,p.color(g.end).hex(),g.end_opacity,r.x,r.y,r.width,r.height,shape.radius,plan.ring_width,plan.ring_opacity).unwrap();
    if let Some(strip) = plan.strip {
        let r = strip.shape.rect;
        write!(out,r#"<rect class="bar" x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{ink}" opacity="{}"/>"#,r.x,r.y,r.width,r.height,strip.shape.radius,strip.opacity).unwrap();
    }
}

pub(super) fn rounded(out: &mut String, w: f64, h: f64, radii: [f64; 4], inset: f64) {
    let [a, b, c, d] = radii.map(|v| (v - inset).max(0.));
    let (x, y) = (w - inset, h - inset);
    write!(out,"M{} {inset}H{}A{b} {b} 0 0 1 {x} {}V{}A{c} {c} 0 0 1 {} {y}H{}A{d} {d} 0 0 1 {inset} {}V{}A{a} {a} 0 0 1 {} {inset}Z",inset+a,x-b,inset+b,y-c,x-c,inset+d,y-d,inset+a,inset+a).unwrap();
}

struct Wave {
    points: [f64; 8],
    paint: String,
}
static WAVES: LazyLock<Vec<Wave>> = LazyLock::new(|| {
    let svg = Artwork::Diagram(Diagram::Monitors).source(false).unwrap();
    let doc = roxmltree::Document::parse(svg).unwrap();
    let group = doc
        .descendants()
        .find(|n| {
            n.attribute("transform")
                .is_some_and(|s| s.starts_with("scale("))
        })
        .unwrap();
    group
        .children()
        .filter(|n| n.has_tag_name("path"))
        .map(|node| {
            let curve = node
                .attribute("d")
                .unwrap()
                .strip_prefix('M')
                .unwrap()
                .split_once('V')
                .unwrap()
                .0;
            let mut values = curve.split([' ', 'C']).map(|s| s.parse().unwrap());
            Wave {
                points: std::array::from_fn(|_| values.next().unwrap()),
                paint: format!(
                    r#"fill="{}" opacity="{}""#,
                    node.attribute("fill").unwrap(),
                    node.attribute("opacity").unwrap()
                ),
            }
        })
        .collect()
});

// Intersect the approved cubic with each circular corner. Keep the actual subcurve,
// so the rim and the waves share one edge even on very short panes.
pub(super) fn waves(out: &mut String, w: f64, h: f64, [a, b, c, d]: [f64; 4]) {
    for wave in WAVES.iter() {
        let [x0, y0, x1, y1, x2, y2, x3, y3] = wave.points;
        let curve = |t: f64| {
            let u = 1. - t;
            let at = |p: f64, q: f64, r: f64, s: f64| {
                u * u * u * p + 3. * t * u * u * q + 3. * t * t * u * r + t * t * t * s
            };
            (w * at(x0, x1, x2, x3), h * at(y0, y1, y2, y3))
        };
        let slope = |t: f64| {
            let u = 1. - t;
            let at = |p: f64, q: f64, r: f64, s: f64| {
                u * u * (q - p) + 2. * t * u * (r - q) + t * t * (s - r)
            };
            (w * at(x0, x1, x2, x3), h * at(y0, y1, y2, y3))
        };
        let cut = |start: f64, top: f64, bottom: f64| {
            let y = curve(start).1;
            if y >= top && y <= h - bottom {
                return start;
            }
            let (r, cy) = if y < top {
                (top, top)
            } else {
                (bottom, h - bottom)
            };
            let cx = if start == 0. { r } else { w - r };
            let (mut outside, mut inside) = (start, 0.5);
            for _ in 0..20 {
                let t = (outside + inside) / 2.;
                let (x, y) = curve(t);
                if (x - cx).powi(2) + (y - cy).powi(2) > r * r
                    && (y < top || y > h - bottom)
                    && x.min(w - x) < r
                {
                    outside = t;
                } else {
                    inside = t;
                }
            }
            inside
        };
        let l = cut(0., a, d);
        let r = cut(1., b, c);
        let (x, y) = curve(l);
        let (xx, yy) = curve(r);
        let (dx, dy) = slope(l);
        let (ex, ey) = slope(r);
        let dt = r - l;
        write!(
            out,
            r#"<path {} d="M{x} {y}C{} {} {} {} {xx} {yy}"#,
            wave.paint,
            x + dt * dx,
            y + dt * dy,
            xx - dt * ex,
            yy - dt * ey
        )
        .unwrap();
        if yy < b {
            write!(out, "A{b} {b} 0 0 1 {w} {b}").unwrap();
        }
        if yy < h - c {
            write!(out, "V{}", h - c).unwrap();
        }
        write!(out, "A{c} {c} 0 0 1 {} {h}H{d}", w - c).unwrap();
        if y > h - d {
            write!(out, "A{d} {d} 0 0 1 {x} {y}").unwrap();
        } else {
            write!(out, "A{d} {d} 0 0 1 0 {}", h - d).unwrap();
            if y < a {
                write!(out, "V{a}A{a} {a} 0 0 1 {x} {y}").unwrap();
            }
        }
        out.push_str("Z\"/>");
    }
}
