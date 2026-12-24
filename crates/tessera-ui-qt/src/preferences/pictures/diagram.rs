// SPDX-License-Identifier: GPL-3.0-or-later
//! The picture beside a Mouse switch, the picture of a layout on its card and the sign on a HUD
//! card, handed to QML as text.
//!
//! The core paints the picture (`paint_mouse_diagram`: the strokes, the tint of the drop zone,
//! the solid pointer and the resize handle) onto a [`VectorPainter`]; here that painter records
//! what it is asked to draw, in pixels of the picture, and `Ui.replay` (`qml/Ui.qml`) replays the
//! records on a canvas. The model is one JSON object, so the QML holds no copy of the drawing:
//! `{"width":64,"height":48,"light":[op,...],"dark":[op,...]}`, an op being
//! `{"o":"fill","x":..,"y":..,"w":..,"h":..,"r":..,"c":"rgba(..)"}` (rounded rectangle),
//! `{"o":"stroke",..,"lw":..,"dash":[d,g]|null}`, `{"o":"line","p":[[x,y],..],"c":..,"lw":..,"round":bool}`
//! `{"o":"poly","p":[[x,y],..],"c":..}` or `{"o":"text","x":..,"y":..,"text":..,"size":..,"bold":bool,"c":..}`
//! (centred on its point).

use serde::Serialize;
use tessera_ui::hud::HudCard;
use tessera_ui::preferences::diagram::{DiagramGeometry, stroke_color};
use tessera_ui::preview::{miniature_cells, thumbnail_plan};
use tessera_ui::toolkit::component::{Level, Miniature};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::paint::{
    PointF, RectF, Rgba, VectorPainter, paint_area_miniature, paint_level_sign, paint_mouse_diagram,
};

/// The picture of a Mouse option as the JSON object `RowDiagram.qml` parses: the size of the
/// picture and what the core paints in it on each scheme.
pub fn shapes_json(drawn: &DrawnValues, geometry: &DiagramGeometry) -> String {
    let values = drawn.diagram;
    let (width, height) = (DiagramGeometry::ROW_COLUMN_WIDTH, values.height);
    let geometry = DiagramGeometry {
        width: values.width,
        height,
        frame_radius: values.frame_radius,
        stroke: values.stroke,
        dash: values.dash,
        line_ends: values.line_ends,
        shapes: geometry.shapes,
    };
    let record = |dark| {
        let mut painter = Recorder::default();
        paint_mouse_diagram(
            &mut painter,
            &geometry,
            f64::from(width),
            f64::from(height),
            stroke_color(drawn, dark),
        );
        painter.ops
    };
    serde_json::to_string(&DiagramJson {
        width,
        height,
        light: record(false),
        dark: record(true),
    })
    .unwrap_or_default()
}

/// The calls that paint the picture of a layout on its card in the shortcuts panel.
pub(crate) fn card_ops(picture: &tessera_ui::panel::Picture) -> serde_json::Value {
    let mut painter = Recorder::default();
    picture.paint(&mut painter);
    serde_json::to_value(painter.ops).unwrap_or_default()
}

/// The picture of named windows as `PaintedPicture.qml` draws it in each scheme, in the size of the
/// area the core draws layouts in; the QML scales it to the width it has.
pub(crate) fn miniature_ops(miniature: &Miniature, drawn: &DrawnValues) -> serde_json::Value {
    let area = drawn.preview.area;
    let (width, height) = (f64::from(area.width()), f64::from(area.height()));
    let plan = thumbnail_plan(
        &miniature_cells(miniature),
        miniature.hidden,
        drawn,
        width,
        height,
        miniature.picture_aspect,
    );
    let record = |palette| {
        let mut painter = Recorder::default();
        if let Some(plan) = &plan {
            paint_area_miniature(&mut painter, plan, palette);
        }
        painter.ops
    };
    serde_json::json!({
        "width": width,
        "height": height,
        "light": record(&drawn.light.preview),
        "dark": record(&drawn.dark.preview),
    })
}

/// The sign of `level` on a HUD card, in a square of the side the core declares: the calls of the
/// core as a JSON array.
pub(crate) fn sign_json(card: &HudCard, level: Level) -> String {
    let side = f64::from(card.sign);
    let mut painter = Recorder::default();
    paint_level_sign(
        &mut painter,
        card,
        level,
        RectF {
            x: 0.0,
            y: 0.0,
            width: side,
            height: side,
        },
        &|spec| crate::palette::resolve(spec, true),
    );
    serde_json::to_string(&painter.ops).unwrap_or_default()
}

/// The picture as the QML reads it.
#[derive(Serialize)]
struct DiagramJson {
    width: i16,
    height: i16,
    light: Vec<Op>,
    dark: Vec<Op>,
}

/// One drawing call of the core, in pixels of the picture.
#[derive(Serialize)]
#[serde(tag = "o", rename_all = "lowercase")]
enum Op {
    Fill {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        c: String,
    },
    Stroke {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        c: String,
        lw: f64,
        dash: Option<[f64; 2]>,
    },
    Line {
        p: Vec<[f64; 2]>,
        c: String,
        lw: f64,
        round: bool,
    },
    Poly {
        p: Vec<[f64; 2]>,
        c: String,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        size: f64,
        bold: bool,
        c: String,
    },
}

/// Where the units of the painter land in the picture.
#[derive(Clone, Copy)]
struct Place {
    x: f64,
    y: f64,
    scale: f64,
}

impl Place {
    fn point(self, point: PointF) -> [f64; 2] {
        [self.x + self.scale * point.x, self.y + self.scale * point.y]
    }
}

/// A [`VectorPainter`] that keeps the calls, in pixels of the picture, instead of drawing them.
struct Recorder {
    ops: Vec<Op>,
    place: Place,
    saved: Vec<Place>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self {
            ops: Vec::new(),
            place: Place {
                x: 0.0,
                y: 0.0,
                scale: 1.0,
            },
            saved: Vec::new(),
        }
    }
}

fn css(color: Rgba) -> String {
    format!(
        "rgba({},{},{},{})",
        color.red, color.green, color.blue, color.alpha
    )
}

impl VectorPainter for Recorder {
    fn save(&mut self) {
        self.saved.push(self.place);
    }
    fn restore(&mut self) {
        if let Some(place) = self.saved.pop() {
            self.place = place;
        }
    }
    fn translate(&mut self, dx: f64, dy: f64) {
        let [x, y] = self.place.point(PointF { x: dx, y: dy });
        (self.place.x, self.place.y) = (x, y);
    }
    /// The core scales a picture the same in both directions.
    fn scale(&mut self, sx: f64, _sy: f64) {
        self.place.scale *= sx;
    }

    fn fill_rounded_rect(&mut self, rect: RectF, radius: f64, color: Rgba) {
        let [x, y] = self.place.point(PointF {
            x: rect.x,
            y: rect.y,
        });
        let scale = self.place.scale;
        self.ops.push(Op::Fill {
            x,
            y,
            w: rect.width * scale,
            h: rect.height * scale,
            r: radius * scale,
            c: css(color),
        });
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: RectF,
        radius: f64,
        color: Rgba,
        width: f64,
        dash: Option<(f64, f64)>,
    ) {
        let [x, y] = self.place.point(PointF {
            x: rect.x,
            y: rect.y,
        });
        let scale = self.place.scale;
        self.ops.push(Op::Stroke {
            x,
            y,
            w: rect.width * scale,
            h: rect.height * scale,
            r: radius * scale,
            c: css(color),
            lw: width * scale,
            dash: dash.map(|(dash, gap)| [dash * scale, gap * scale]),
        });
    }

    fn stroke_polyline(&mut self, line: &[PointF], color: Rgba, width: f64, round_caps: bool) {
        self.ops.push(Op::Line {
            p: line.iter().map(|point| self.place.point(*point)).collect(),
            c: css(color),
            lw: width * self.place.scale,
            round: round_caps,
        });
    }

    fn fill_polygon(&mut self, polygon: &[PointF], color: Rgba) {
        self.ops.push(Op::Poly {
            p: polygon
                .iter()
                .map(|point| self.place.point(*point))
                .collect(),
            c: css(color),
        });
    }

    fn draw_centered_text(
        &mut self,
        rect: RectF,
        text: &str,
        size: f64,
        weight: Weight,
        color: Rgba,
    ) {
        let [x, y] = self.place.point(PointF {
            x: rect.x + rect.width / 2.0,
            y: rect.y + rect.height / 2.0,
        });
        self.ops.push(Op::Text {
            x,
            y,
            text: text.to_owned(),
            size: size * self.place.scale,
            bold: !matches!(weight, Weight::Regular),
            c: css(color),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::preferences::diagram::RowDiagram;

    fn model(diagram: RowDiagram) -> serde_json::Value {
        let json = shapes_json(&DrawnValues::DEFAULT, &diagram.geometry());
        serde_json::from_str(&json).expect("the picture is JSON")
    }

    /// The core's tint of the drop zone and its solid pointer reach the QML, on both schemes,
    /// in the colour of the strokes: a canvas that only strokes drew them as outlines.
    #[test]
    fn the_target_zone_tint_and_the_solid_pointer_are_recorded_on_both_schemes() {
        let all = DrawnValues::DEFAULT;
        let picture = model(RowDiagram::FocusFollowsPointer);
        for (scheme, dark) in [("light", false), ("dark", true)] {
            let stroke = stroke_color(&all, dark);
            let rgb = format!("rgba({},{},{},", stroke.0, stroke.1, stroke.2);
            let ops = picture[scheme].as_array().expect("the ops are a list");
            let tint = ops
                .iter()
                .find(|op| op["o"] == "fill")
                .unwrap_or_else(|| panic!("{scheme}: the drop zone is tinted"));
            let colour = tint["c"].as_str().unwrap_or_default();
            assert!(colour.starts_with(&rgb), "{scheme}: {colour}");
            assert!(colour.ends_with(",0.14)"), "{scheme}: {colour}");
            let pointer = ops
                .iter()
                .find(|op| op["o"] == "poly")
                .unwrap_or_else(|| panic!("{scheme}: the pointer is filled"));
            assert_eq!(pointer["c"], format!("{rgb}1)"), "{scheme}: solid pointer");
        }
    }

    #[test]
    fn every_mouse_diagram_records_strokes() {
        for diagram in [
            RowDiagram::PointerFollowsFocus,
            RowDiagram::FocusFollowsPointer,
            RowDiagram::SwapOnDrag,
            RowDiagram::ResizeOnDrag,
        ] {
            let picture = model(diagram);
            assert_eq!(picture["width"], DiagramGeometry::ROW_COLUMN_WIDTH);
            assert!(
                picture["light"]
                    .as_array()
                    .is_some_and(|ops| ops.iter().any(|op| op["o"] == "stroke")),
                "{diagram:?}"
            );
        }
    }
}
