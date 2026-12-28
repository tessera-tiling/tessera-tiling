// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::hud::HUD_CARD;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::preview::{
    CellKind, PreviewColor, PreviewPalette, PreviewRect, ThumbnailCell, build_scene,
    scene_plan_settled, spacing_plan, thumbnail_plan,
};
use tessera_ui::toolkit::component::{Level, PreviewSpacing};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::{ColorScheme, DefaultThemePalette};
use tessera_ui::toolkit::paint::*;

const PALETTE_DARK: PreviewPalette = DrawnValues::DEFAULT.dark.preview;

#[test]
fn topology_canvas_reserves_width_for_each_monitor() {
    use tessera_ui::toolkit::component::{MonitorRect, MonitorTopology};

    let monitor = MonitorRect {
        id: 1,
        name: "One".into(),
        connector: None,
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        active: false,
        focused: false,
    };
    let empty = MonitorTopology::default();
    let two = MonitorTopology {
        monitors: vec![monitor.clone(), monitor],
    };
    assert_eq!(empty.canvas_size().0, 72.0);
    assert_eq!(two.canvas_size().0, 144.0);
    assert_eq!(two.canvas_size().1, 144.0 * two.aspect());
}

#[derive(Debug, Default)]
struct RecordingPainter {
    ops: Vec<String>,
    fills: Vec<RectF>,
    save_depth: usize,
}

impl VectorPainter for RecordingPainter {
    fn save(&mut self) {
        self.save_depth += 1;
        self.ops.push("save".to_string());
    }

    fn restore(&mut self) {
        self.save_depth = self.save_depth.saturating_sub(1);
        self.ops.push("restore".to_string());
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        self.ops.push(format!("translate({dx:.1},{dy:.1})"));
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.ops.push(format!("scale({sx:.2},{sy:.2})"));
    }

    fn fill_rounded_rect(&mut self, rect: RectF, _radius: f64, _color: Rgba) {
        self.fills.push(rect);
        self.ops.push("fill_rounded_rect".to_string());
    }

    fn stroke_rounded_rect(
        &mut self,
        _rect: RectF,
        _radius: f64,
        _color: Rgba,
        _width: f64,
        _dash: Option<(f64, f64)>,
    ) {
        self.ops.push("stroke_rounded_rect".to_string());
    }

    fn stroke_polyline(
        &mut self,
        _points: &[PointF],
        _color: Rgba,
        _width: f64,
        _round_caps: bool,
    ) {
        self.ops.push("stroke_polyline".to_string());
    }

    fn fill_polygon(&mut self, _points: &[PointF], _color: Rgba) {
        self.ops.push("fill_polygon".to_string());
    }

    fn draw_centered_text(
        &mut self,
        _rect: RectF,
        text: &str,
        _size: f64,
        _weight: Weight,
        _color: Rgba,
    ) {
        self.ops.push(format!("text({text})"));
    }
}

fn plan_with(kinds: &[CellKind]) -> tessera_ui::preview::PicturePlan {
    let cells: Vec<ThumbnailCell> = kinds
        .iter()
        .enumerate()
        .map(|(i, kind)| ThumbnailCell {
            window: None,
            rect: PreviewRect {
                x: 10.0 * i as f64,
                y: 5.0 * i as f64,
                width: 40.0,
                height: 30.0,
            },
            letter: "A".to_string(),
            kind: *kind,
        })
        .collect();
    thumbnail_plan(&cells, 0, &DrawnValues::DEFAULT, 80.0, 60.0, None).expect("thumb plan")
}

#[test]
fn area_miniature_paints_the_canvas_before_a_floating_only_card() {
    let plan = plan_with(&[CellKind::Floating]);
    let canvas = plan.canvas.expect("miniature plans carry the canvas");
    let mut painter = RecordingPainter::default();
    paint_area_miniature(&mut painter, &plan, &PALETTE_DARK);
    assert_eq!(painter.save_depth, 0);
    let first_paint = painter
        .ops
        .iter()
        .position(|op| op.starts_with("fill_") || op.starts_with("stroke_"))
        .expect("something is painted");
    assert_eq!(painter.ops[first_paint], "fill_rounded_rect");
    assert_eq!(painter.fills[0], canvas.shape.rect.into());
}

#[test]
fn area_miniature_paints_cells_after_the_canvas() {
    let plan = plan_with(&[CellKind::Main, CellKind::Tiled]);
    let canvas = plan.canvas.expect("canvas");
    let mut painter = RecordingPainter::default();
    paint_area_miniature(&mut painter, &plan, &PALETTE_DARK);
    assert_eq!(painter.fills[0], canvas.shape.rect.into());
    assert!(painter.fills.len() > 1, "cells follow the canvas");
}

#[test]
fn painters_emit_expected_operations_and_balance_save_restore() {
    let drawn = DrawnValues::DEFAULT;
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("scene");
    let plan = scene_plan_settled(&scene, &drawn, 120.0, 80.0).expect("picture plan");

    let mut painter = RecordingPainter::default();
    paint_layout_preview(&mut painter, &plan, &PALETTE_DARK);
    assert_eq!(painter.save_depth, 0);
    assert!(painter.ops.iter().any(|op| op == "fill_rounded_rect"));
    assert!(painter.ops.iter().any(|op| op == "stroke_rounded_rect"));

    let cells = [ThumbnailCell {
        window: None,
        rect: PreviewRect {
            x: 0.0,
            y: 0.0,
            width: 40.0,
            height: 30.0,
        },
        letter: "A".to_string(),
        kind: CellKind::Main,
    }];
    let thumb = thumbnail_plan(&cells, 0, &drawn, 80.0, 60.0, None).expect("thumb plan");
    let mut thumb_painter = RecordingPainter::default();
    paint_area_miniature(&mut thumb_painter, &thumb, &PALETTE_DARK);
    assert_eq!(thumb_painter.save_depth, 0);
    assert!(thumb_painter.ops.iter().any(|op| op.starts_with("text(")));

    let spacing =
        spacing_plan(&PreviewSpacing::default(), &drawn, 200.0, 120.0).expect("spacing plan");
    let mut spacing_painter = RecordingPainter::default();
    paint_spacing_preview(
        &mut spacing_painter,
        &spacing,
        &PALETTE_DARK,
        &DefaultThemePalette,
        ColorScheme::Dark,
    );
    assert_eq!(spacing_painter.save_depth, 0);
    assert!(!spacing_painter.ops.is_empty());

    let mut diagram_painter = RecordingPainter::default();
    paint_mouse_diagram(
        &mut diagram_painter,
        &RowDiagram::FocusFollowsPointer.geometry(),
        72.0,
        48.0,
        PreviewColor(20, 130, 120),
    );
    assert!(diagram_painter.ops.iter().any(|op| op == "fill_polygon"));
    assert!(
        diagram_painter
            .ops
            .iter()
            .any(|op| op == "stroke_rounded_rect")
    );

    let mut hud_painter = RecordingPainter::default();
    paint_hud_card(
        &mut hud_painter,
        &HUD_CARD,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 240.0,
            height: 80.0,
        },
        &DefaultThemePalette,
        ColorScheme::Dark,
    );
    assert!(hud_painter.ops.iter().any(|op| op == "fill_rounded_rect"));
}

#[test]
fn monitor_topology_paints_monitors_and_hit_tests_active_monitor() {
    use tessera_ui::toolkit::component::{MonitorRect, MonitorTopology};

    let topo = MonitorTopology {
        monitors: vec![
            MonitorRect {
                id: 7,
                name: "Left".into(),
                connector: None,
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                active: true,
                focused: true,
            },
            MonitorRect {
                id: 9,
                name: "Right".into(),
                connector: None,
                x: 2040,
                y: 0,
                width: 2560,
                height: 1440,
                active: false,
                focused: false,
            },
        ],
    };
    let mut painter = RecordingPainter::default();
    paint_monitor_topology(
        &mut painter,
        &topo,
        320.0,
        100.0,
        &DefaultThemePalette,
        ColorScheme::Dark,
    );
    assert!(painter.ops.iter().any(|op| op == "text(Left)"));
    assert!(painter.ops.iter().any(|op| op == "text(Right)"));
    assert_eq!(topo.monitor_at(40.0, 50.0, 320.0, 100.0), Some(7));
    assert_eq!(topo.monitor_at(260.0, 50.0, 320.0, 100.0), Some(9));
}

#[test]
fn mouse_diagrams_highlight_drop_zone_and_resize_handle() {
    let mut swap_painter = RecordingPainter::default();
    paint_mouse_diagram(
        &mut swap_painter,
        &RowDiagram::SwapOnDrag.geometry(),
        72.0,
        48.0,
        PreviewColor(20, 130, 120),
    );
    assert!(
        swap_painter.ops.iter().any(|op| op == "fill_rounded_rect"),
        "swap drop zone should be filled with accent tint"
    );

    let mut resize_painter = RecordingPainter::default();
    paint_mouse_diagram(
        &mut resize_painter,
        &RowDiagram::ResizeOnDrag.geometry(),
        72.0,
        48.0,
        PreviewColor(20, 130, 120),
    );
    assert!(
        resize_painter
            .ops
            .iter()
            .any(|op| op == "fill_rounded_rect"),
        "resize divider handle should be filled with accent"
    );
}

#[test]
fn display_list_painter_records_gradient_and_replays_cleanly() {
    let mut list = DisplayListPainter::new();
    let rect = RectF {
        x: 0.0,
        y: 0.0,
        width: 40.0,
        height: 20.0,
    };
    let start = Rgba {
        red: 255,
        green: 0,
        blue: 0,
        alpha: 1.0,
    };
    let end = Rgba {
        red: 0,
        green: 0,
        blue: 255,
        alpha: 0.5,
    };
    list.save();
    list.fill_rounded_rect_gradient(rect, 4.0, start, end);
    list.restore();
    assert_eq!(list.save_depth(), 0);
    assert_eq!(list.ops().len(), 3);
    assert!(matches!(
        list.ops()[1],
        DrawOp::FillRoundedRectGradient { .. }
    ));

    let mut replay_target = DisplayListPainter::new();
    list.replay(&mut replay_target);
    assert_eq!(list.ops(), replay_target.ops());
}

#[test]
fn paint_menu_thumbnail_emits_tile_and_window_shapes() {
    let drawn = DrawnValues::DEFAULT;
    let mut painter = DisplayListPainter::new();
    assert!(paint_menu_thumbnail(&mut painter, LayoutId::Tall, &drawn));
    assert!(
        painter
            .ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::FillRoundedRect { .. }))
            .count()
            >= 2,
        "tile background + main window should both be filled"
    );
    assert!(
        painter
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::StrokeRoundedRect { .. })),
        "secondary windows should be stroked"
    );
}

#[test]
fn diagram_strokes_every_line_in_the_given_colour() {
    let stroke = PreviewColor(20, 130, 120);
    let mut p = DisplayListPainter::default();
    paint_mouse_diagram(
        &mut p,
        &RowDiagram::FocusFollowsPointer.geometry(),
        72.0,
        48.0,
        stroke,
    );
    let mut seen = 0;
    for op in p.ops() {
        let c = match op {
            DrawOp::StrokeRoundedRect { color, .. } | DrawOp::StrokePolyline { color, .. } => color,
            _ => continue,
        };
        seen += 1;
        assert_eq!((c.red, c.green, c.blue), (20, 130, 120));
    }
    assert!(seen > 0);
}

#[test]
fn screen_gradient_ends_on_the_plan_end_colour() {
    let drawn = DrawnValues::DEFAULT;
    let plan = spacing_plan(&PreviewSpacing::default(), &drawn, 200.0, 120.0).expect("plan");
    let mut p = DisplayListPainter::default();
    paint_spacing_preview(
        &mut p,
        &plan,
        &PALETTE_DARK,
        &DefaultThemePalette,
        ColorScheme::Dark,
    );
    let want = PALETTE_DARK.color(plan.screen.as_ref().expect("screen").gradient.end);
    let end = p
        .ops()
        .iter()
        .find_map(|op| match op {
            DrawOp::FillRoundedRectGradient { end, .. } => Some(end),
            _ => None,
        })
        .expect("gradient painted");
    assert_eq!((end.red, end.green, end.blue), (want.0, want.1, want.2));
}

/// The sign tells a warning from a failure by its shape, not by its colour alone, and stays in its
/// square; good news has none.
#[test]
fn a_warning_and_a_failure_have_signs_of_their_own_shape() {
    let place = RectF {
        x: 40.0,
        y: 10.0,
        width: 19.0,
        height: 19.0,
    };
    let painted = |level| {
        let mut p = DisplayListPainter::default();
        paint_level_sign(&mut p, &HUD_CARD, level, place, &|spec| spec.resolve(true));
        p.ops().to_vec()
    };
    let color = |spec: tessera_ui::toolkit::names::ColorSpec| Rgba::from_hud(spec.resolve(true));
    let warning = painted(Level::Warning);
    let DrawOp::FillPolygon { points, color: ink } = &warning[0] else {
        panic!("a triangle first: {warning:?}");
    };
    assert_eq!((points.len(), *ink), (3, color(HUD_CARD.warning)));
    assert!(points.iter().all(|point| {
        (place.x..=place.x + place.width).contains(&point.x)
            && (place.y..=place.y + place.height).contains(&point.y)
    }));
    let failure = painted(Level::Failure);
    let DrawOp::FillRoundedRect {
        rect,
        radius,
        color: ink,
    } = &failure[0]
    else {
        panic!("a circle first: {failure:?}");
    };
    assert_eq!(*ink, color(HUD_CARD.failure));
    assert!((radius * 2.0 - rect.width).abs() < 0.01 && rect.width <= place.width);
    assert!(painted(Level::Info).is_empty() && painted(Level::Success).is_empty());
}
