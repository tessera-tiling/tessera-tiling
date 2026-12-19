// SPDX-License-Identifier: GPL-3.0-or-later
//! The small picture beside a Mouse option: what the option does, drawn as two windows and
//! one gesture.
//!
//! The picture is neutral data on a grid of [`DiagramValues::width`](crate::toolkit::drawn::DiagramValues::width)
//! x [`DiagramValues::height`](crate::toolkit::drawn::DiagramValues::height) units, stroked in
//! [`stroke_color`] with the [`LineEnds`] of the values. A provider draws the [`Shape`]s with its own
//! toolkit, so every provider shows same picture, and reads
//! [`RowDiagram::description_id`] for the text a screen reader speaks in its place.
//!
//! Plain data: it names no toolkit and holds no state.

use crate::preview::PreviewColor;
use crate::toolkit::drawn::{DIAGRAM_HEIGHT, DIAGRAM_WIDTH, DrawnValues};

/// Corner radius of a window frame, in grid units.
pub(crate) const FRAME_RADIUS: f64 = 3.0;
/// Stroke width, in grid units.
pub(crate) const STROKE: f64 = 1.6;
/// Dash and gap of the window that stays inactive, in grid units.
pub(crate) const DASH: f64 = 3.0;

/// The color a diagram is stroked in: the accent of the scheme, the theme's own. In the prototype
/// `.diagram { color: var(--brand) }` strokes every shape with `currentColor`; its later
/// `.diagram svg .accent { stroke: var(--accent) }` only reaches the shapes marked `accent`
/// (the second window and the arrows of swap and resize), which the neutral [`Shape`]s do not mark.
pub fn stroke_color(values: &DrawnValues, dark: bool) -> PreviewColor {
    if dark { values.dark } else { values.light }
        .preview
        .accent
        .fill
}

/// The ends and the corners of a stroke.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineEnds {
    /// Round caps and round joins (`stroke-linecap`/`stroke-linejoin: round`).
    Round,
    /// Flat caps and mitred joins, the SVG default.
    Sharp,
}

/// How the grid sits in a rectangle: scaled to fit and centred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiagramFit {
    /// Device units per grid unit.
    pub scale: f64,
    /// Left edge of the grid in the rectangle.
    pub left: f64,
    /// Top edge of the grid in the rectangle.
    pub top: f64,
}

impl DiagramFit {
    /// The fit of the grid in a `width` × `height` rectangle.
    pub fn of(width: f64, height: f64) -> Self {
        let (grid_w, grid_h) = (f64::from(DIAGRAM_WIDTH), f64::from(DIAGRAM_HEIGHT));
        let scale = (width / grid_w).min(height / grid_h);
        Self {
            scale,
            left: (width - scale * grid_w) / 2.0,
            top: (height - scale * grid_h) / 2.0,
        }
    }

    /// The point of the rectangle a grid point lands on.
    pub fn point(self, x: i16, y: i16) -> (f64, f64) {
        (
            self.left + f64::from(x) * self.scale,
            self.top + f64::from(y) * self.scale,
        )
    }

    /// A length in grid units, in the rectangle's units.
    pub fn length(self, grid: f64) -> f64 {
        grid * self.scale
    }

    /// The width of the picture of a row `height` pixels tall: the grid's aspect ratio.
    pub fn width_for(height: i32) -> i32 {
        (height * i32::from(DIAGRAM_WIDTH) + i32::from(DIAGRAM_HEIGHT) / 2)
            / i32::from(DIAGRAM_HEIGHT)
    }
}

/// The picture of a Mouse option as the node carries it: the grid it lives on, the strokes
/// that draw it and the shapes themselves. A library draws these and converts the unit alone.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagramGeometry {
    /// Width of the grid, in grid units.
    pub width: i16,
    /// Height of the grid, in grid units.
    pub height: i16,
    /// Corner radius of a window frame, in grid units.
    pub frame_radius: f64,
    /// Stroke width, in grid units.
    pub stroke: f64,
    /// Dash and gap of the inactive window, in grid units.
    pub dash: f64,
    /// The ends and the corners of every stroke.
    pub line_ends: LineEnds,
    /// The strokes of the picture, in grid units.
    pub shapes: &'static [Shape],
}

impl DiagramGeometry {
    /// Width, in pixels, of a diagram column beside a preference row.
    pub const ROW_COLUMN_WIDTH: i16 = 72;
}

/// One stroke of a diagram, in grid units.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shape {
    /// A window: a rounded rectangle (radius 3), dashed when it is the one that stays inactive.
    Frame {
        x: i16,
        y: i16,
        w: i16,
        h: i16,
        dashed: bool,
    },
    /// An open polyline: a gesture or an arrow.
    Line(&'static [(i16, i16)]),
    /// A closed polygon: the pointer.
    Closed(&'static [(i16, i16)]),
}

/// What a Mouse option does, one picture per option.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RowDiagram {
    /// The pointer jumps to the center of the activated window.
    PointerFollowsFocus,
    /// The window under the pointer becomes the active one.
    FocusFollowsPointer,
    /// Dropping a window on another swaps the two.
    SwapOnDrag,
    /// Dragging a border moves the division between windows.
    ResizeOnDrag,
}

const LEFT: Shape = Shape::Frame {
    x: 4,
    y: 6,
    w: 28,
    h: 36,
    dashed: false,
};
const LEFT_DASHED: Shape = Shape::Frame {
    x: 4,
    y: 6,
    w: 28,
    h: 36,
    dashed: true,
};
const RIGHT: Shape = Shape::Frame {
    x: 40,
    y: 6,
    w: 28,
    h: 36,
    dashed: false,
};

impl RowDiagram {
    /// The diagram of the page row whose control id is `id` (a `section_controls` id), `None`
    /// for a row that has no picture. Rows of each provider's native pages carry it, so all
    /// providers show the same picture for the same option.
    pub fn for_control(id: &str) -> Option<Self> {
        use crate::preferences::edit::ControlId as K;
        match K::parse(id)? {
            K::PointerWarp => Some(Self::PointerFollowsFocus),
            K::FocusFollowsMouse => Some(Self::FocusFollowsPointer),
            K::MouseSwapsWindows => Some(Self::SwapOnDrag),
            K::MouseResizesWindows => Some(Self::ResizeOnDrag),
            _ => None,
        }
    }
}

impl RowDiagram {
    /// The strokes of the picture.
    pub const fn shapes(self) -> &'static [Shape] {
        match self {
            Self::PointerFollowsFocus => &[
                LEFT,
                RIGHT,
                Shape::Line(&[(14, 24), (48, 24)]),
                Shape::Line(&[(43, 19), (48, 24), (43, 29)]),
            ],
            Self::FocusFollowsPointer => &[
                LEFT_DASHED,
                RIGHT,
                Shape::Closed(&[(50, 20), (59, 27), (54, 28), (52, 33)]),
            ],
            Self::SwapOnDrag => &[
                LEFT,
                RIGHT,
                Shape::Line(&[(26, 18), (46, 18)]),
                Shape::Line(&[(42, 14), (46, 18), (42, 22)]),
                Shape::Line(&[(46, 30), (26, 30)]),
                Shape::Line(&[(30, 26), (26, 30), (30, 34)]),
            ],
            Self::ResizeOnDrag => &[
                Shape::Frame {
                    x: 4,
                    y: 6,
                    w: 64,
                    h: 36,
                    dashed: false,
                },
                Shape::Line(&[(36, 6), (36, 42)]),
                Shape::Line(&[(28, 24), (44, 24)]),
                Shape::Line(&[(40, 20), (44, 24), (40, 28)]),
                Shape::Line(&[(32, 20), (28, 24), (32, 28)]),
            ],
        }
    }

    /// Catalog id of the sentence that says what the picture shows.
    pub const fn description_id(self) -> tessera_i18n::Message {
        match self {
            Self::PointerFollowsFocus => tessera_i18n::ids::UI_DIAGRAM_MOUSE_FOLLOWS_FOCUS,
            Self::FocusFollowsPointer => tessera_i18n::ids::UI_DIAGRAM_FOCUS_FOLLOWS_MOUSE,
            Self::SwapOnDrag => tessera_i18n::ids::UI_DIAGRAM_MOUSE_SWAPS_WINDOWS,
            Self::ResizeOnDrag => tessera_i18n::ids::UI_DIAGRAM_MOUSE_RESIZES_WINDOWS,
        }
    }

    /// The picture of this option: the grid it lives on, the strokes that draw it and the
    /// shapes themselves. The node carries it, so no library looks the diagram up again.
    pub fn geometry(self) -> DiagramGeometry {
        let values = DrawnValues::DEFAULT.diagram;
        DiagramGeometry {
            width: values.width,
            height: values.height,
            frame_radius: values.frame_radius,
            stroke: values.stroke,
            dash: values.dash,
            line_ends: values.line_ends,
            shapes: self.shapes(),
        }
    }
}

/// The three tiled windows of the Pro panel. A provider strokes them with [`stroke_color`],
/// the toolkit accent, so a live accent change recolors the drawing and nothing else.
#[must_use]
pub fn pro_tiles() -> DiagramGeometry {
    const TILES: &[Shape] = &[
        Shape::Frame {
            x: 1,
            y: 1,
            w: 40,
            h: 46,
            dashed: false,
        },
        Shape::Frame {
            x: 44,
            y: 1,
            w: 27,
            h: 27,
            dashed: false,
        },
        Shape::Frame {
            x: 44,
            y: 31,
            w: 27,
            h: 16,
            dashed: false,
        },
    ];
    let values = DrawnValues::DEFAULT.diagram;
    DiagramGeometry {
        width: values.width,
        height: values.height,
        frame_radius: values.frame_radius,
        stroke: values.stroke,
        dash: values.dash,
        line_ends: values.line_ends,
        shapes: TILES,
    }
}
