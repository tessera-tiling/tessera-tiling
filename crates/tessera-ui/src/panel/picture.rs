// SPDX-License-Identifier: GPL-3.0-or-later
//! The picture of a layout on its card: the plan of the layout list in Preferences, in the
//! colours of the panel.
use crate::accent::on_accent;
use crate::preferences::pages::previews::{picture_plan_settled, thumbnail_preview};
use crate::preview::{PicturePlan, PreviewColor, PreviewPalette, WindowColors};
use crate::toolkit::drawn::{DrawnValues, PREVIEW_AREA};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::paint::{VectorPainter, paint_layout_preview};
use tessera_core::layout::LayoutId;

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub plan: PicturePlan,
    pub palette: PreviewPalette,
}

impl Picture {
    /// The width of the picture of `layout` that is `height` high, and the picture.
    pub(super) fn of(
        layout: LayoutId,
        height: i32,
        palette: PreviewPalette,
    ) -> Option<(i32, Self)> {
        let drawn = &DrawnValues::DEFAULT;
        let height = f64::from(height);
        let width =
            (height * f64::from(PREVIEW_AREA.width()) / f64::from(PREVIEW_AREA.height())).round();
        let root = NodeId::root(Surface::Secondary);
        let frame = thumbnail_preview(&root, layout.key(), layout, drawn, width).preview?;
        let plan = picture_plan_settled(&frame, drawn, width, height)?;
        Some((width as i32, Self { plan, palette }))
    }

    /// Paints the picture from the upper left corner of its cell.
    pub fn paint(&self, painter: &mut dyn VectorPainter) {
        paint_layout_preview(painter, &self.plan, &self.palette);
    }
}

/// The colours of Preferences in dark with `accent`. The outlines and "+N" take `mark`, the tone
/// of the accent that is read as text. The main window keeps `accent` as it is: the panel already
/// made it legible on its cards, and a shade for its ink takes that away.
pub(super) fn palette(accent: [u8; 3], mark: [u8; 3]) -> PreviewPalette {
    let color = |[r, g, b]: [u8; 3]| PreviewColor(r, g, b);
    let dark = DrawnValues::DEFAULT.dark.preview;
    let mut palette = dark.with_accent(color(accent));
    palette.accent.fill = color(accent);
    palette.accent.dots = color(on_accent(accent));
    palette.window.stroke = color(mark);
    palette
}

/// The colours while the system asks for more contrast: its own and no tint.
pub(super) fn strong(ground: [u8; 3], text: [u8; 3], accent: [u8; 3]) -> PreviewPalette {
    let [ground, text, accent] = [ground, text, accent].map(|[r, g, b]| PreviewColor(r, g, b));
    let window = |fill| WindowColors {
        fill,
        stroke: text,
        dots: text,
    };
    PreviewPalette {
        canvas: ground,
        ink: ground,
        canvas_stroke: text,
        window: window(ground),
        accent: window(accent),
    }
}

/// `palette` with each colour changed by `tone`.
pub(super) fn toned(palette: PreviewPalette, tone: impl Fn([u8; 3]) -> [u8; 3]) -> PreviewPalette {
    let color = |PreviewColor(r, g, b)| {
        let [r, g, b] = tone([r, g, b]);
        PreviewColor(r, g, b)
    };
    let window = |colors: WindowColors| WindowColors {
        fill: color(colors.fill),
        stroke: color(colors.stroke),
        dots: color(colors.dots),
    };
    PreviewPalette {
        canvas: color(palette.canvas),
        ink: color(palette.ink),
        canvas_stroke: color(palette.canvas_stroke),
        window: window(palette.window),
        accent: window(palette.accent),
    }
}
