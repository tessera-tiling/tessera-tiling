// SPDX-License-Identifier: GPL-3.0-or-later
//! What a library draws for a picture of a layout, decided here: where the picture sits in its
//! rectangle, the canvas, each window with its roles and lengths, and the "+N" badge. Every
//! length is in logical units of the scene (a pixel of the picture is `1 / scale` of them), so a
//! library converts the unit and calls its native drawing; it picks no look, no role and no
//! length of its own. Colours are named by [`PaletteRole`]; the library asks the palette of its
//! scheme for the colour.

use super::{PreviewColor, PreviewPalette, PreviewRect, PreviewScene};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::layout::Weight;

/// A colour of a [`PreviewPalette`], by name.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PaletteRole {
    /// The screen behind the windows.
    Canvas,
    /// The outline of the screen.
    CanvasStroke,
    /// The ink of the theme, the tint of the screen.
    Ink,
    /// The body of a plain window.
    WindowFill,
    /// The outline of a plain window.
    WindowStroke,
    /// The title bar of a plain window.
    WindowDots,
    /// The body of the window the layout puts first.
    AccentFill,
    /// The outline of the window the layout puts first.
    AccentStroke,
    /// The title bar of the window the layout puts first.
    AccentDots,
}

impl PreviewPalette {
    /// The colour the palette gives `role`.
    #[must_use]
    pub const fn color(&self, role: PaletteRole) -> PreviewColor {
        match role {
            PaletteRole::Canvas => self.canvas,
            PaletteRole::Ink => self.ink,
            PaletteRole::CanvasStroke => self.canvas_stroke,
            PaletteRole::WindowFill => self.window.fill,
            PaletteRole::WindowStroke => self.window.stroke,
            PaletteRole::WindowDots => self.window.dots,
            PaletteRole::AccentFill => self.accent.fill,
            PaletteRole::AccentStroke => self.accent.stroke,
            PaletteRole::AccentDots => self.accent.dots,
        }
    }
}

/// Where the scene sits in a `width` × `height` rectangle: centred and scaled the same on both
/// axes. A scene point `(x, y)` lands at `(left + x * scale, top + y * scale)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureFit {
    /// Distance from the rectangle's left edge to the scene.
    pub left: f64,
    /// Distance from the rectangle's top edge to the scene.
    pub top: f64,
    /// Device units per logical unit.
    pub scale: f64,
}

impl PictureFit {
    /// The fit of the scene area of `drawn` in `width` × `height`; `None` when the rectangle is
    /// empty.
    #[must_use]
    pub fn of(width: f64, height: f64, drawn: &DrawnValues) -> Option<Self> {
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let area = drawn.preview.area;
        let (scene_width, scene_height) = (f64::from(area.width()), f64::from(area.height()));
        let scale = (width / scene_width).min(height / scene_height);
        Some(Self {
            left: (width - scene_width * scale) / 2.0,
            top: (height - scene_height * scale) / 2.0,
            scale,
        })
    }

    /// The length of one device unit, in logical units.
    pub(super) fn unit(self) -> f64 {
        1.0 / self.scale
    }
}

/// A rectangle with rounded corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundRect {
    /// The rectangle.
    pub rect: PreviewRect,
    /// The corner radius.
    pub radius: f64,
}

/// The screen behind the windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    /// The whole scene area.
    pub shape: RoundRect,
    /// The palette colour a library paints the screen with when it has no ink of the theme to
    /// take a share of.
    pub fill: PaletteRole,
    /// The share of the theme's ink the screen takes, from 0 to 1 (the `.lv`
    /// background is the ink at 7 %), laid over what is behind the picture.
    pub opacity: f64,
}

/// The line under the title bar of a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleLine {
    /// Where the line is.
    pub rect: PreviewRect,
    /// What colours it.
    pub role: PaletteRole,
    /// Its opacity, from 0 to 1.
    pub opacity: f64,
}

/// One window of a picture: a body, an outline that lies inside the body's box and, when the
/// look and the size allow it, the line under the title bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowPlan {
    /// The body, filled with `fill`.
    pub body: RoundRect,
    /// What fills the body.
    pub fill: PaletteRole,
    /// Opacity of the whole window, from 0 to 1.
    pub opacity: f64,
    /// The path the outline strokes: the body inset by half the outline's width.
    pub outline: RoundRect,
    /// Width of the outline.
    pub outline_width: f64,
    /// What colours the outline.
    pub stroke: PaletteRole,
    /// Dash and gap of the outline; `None` for a solid outline.
    pub dash: Option<(f64, f64)>,
    /// The line under the title bar, when the window shows one.
    pub title_line: Option<TitleLine>,
}

/// The "+N" badge at the lower right of a picture: how many windows lie hidden behind another.
/// The library measures the text and places the pill `right` and `bottom` from the corner of the
/// scene area.
#[derive(Clone, Debug, PartialEq)]
pub struct Badge {
    /// The text: a plus and the count.
    pub label: String,
    /// Size of the text.
    pub text_size: f64,
    /// Weight of the text.
    pub weight: Weight,
    /// Room before and after the text.
    pub padding: f64,
    /// Height of the pill.
    pub height: f64,
    /// Corner radius of the pill.
    pub radius: f64,
    /// Distance from the right edge of the scene area.
    pub right: f64,
    /// Distance from the bottom edge of the scene area.
    pub bottom: f64,
    /// Where the lower right corner of the pill sits, in the units of the plan: the scene's own
    /// corner less `right` and `bottom`. The library measures the text and places the pill by
    /// its width and `height` back from this point.
    pub corner: (f64, f64),
    /// What fills the pill.
    pub fill: PaletteRole,
    /// What colours the text.
    pub ink: PaletteRole,
}

impl Badge {
    /// Width of the pill: the label at an average glyph width and the padding, no narrower than
    /// the pill is high.
    #[must_use]
    pub fn width(&self) -> f64 {
        let text = self.label.chars().count() as f64 * self.text_size * 0.6;
        (text + self.padding * 2.0).max(self.height)
    }
}

/// One cell of a thumbnail: where it sits, how it looks and the letter it carries.
#[derive(Clone, Debug, PartialEq)]
pub struct CellPlan {
    /// The body, filled with `fill`.
    pub body: RoundRect,
    /// What fills the body.
    pub fill: PaletteRole,
    /// The path the outline strokes: the body inset by half the outline's width.
    pub outline: RoundRect,
    /// Width of the outline.
    pub outline_width: f64,
    /// What colours the outline.
    pub stroke: PaletteRole,
    /// Dash and gap of the outline; `None` for a solid one.
    pub dash: Option<(f64, f64)>,
    /// The layers of the shadow, from the first drawn to the last; empty for a cell with none.
    pub shadow: Vec<RoundRect>,
    /// Colour of every shadow layer.
    pub shadow_color: PreviewColor,
    /// Opacity of every shadow layer.
    pub shadow_alpha: f64,
    /// The letter of the cell.
    pub letter: String,
    /// Size of the letter.
    pub letter_size: f64,
    /// Weight of the letter.
    pub letter_weight: Weight,
    /// What colours the letter.
    pub ink: PaletteRole,
}

/// How an animated picture runs: a library reads it instead of building the scene to know when
/// to tick and which moment to show when it does not animate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PictureClock {
    /// Length of one loop, in milliseconds; 0 for a picture that never moves.
    pub loop_ms: u32,
    /// The moment every window has arrived and settled, in milliseconds: what a picture that
    /// does not animate shows.
    pub settled_ms: u32,
    /// The time between two pictures while the picture animates, in milliseconds.
    pub frame_ms: u32,
}

/// The time between two pictures of an animated picture, in milliseconds: about 30 a second.
pub(super) const FRAME_MS: u32 = 33;

impl PictureClock {
    pub(crate) fn of(scene: &PreviewScene) -> Self {
        Self {
            loop_ms: scene.loop_ms(),
            settled_ms: scene.settled_ms(),
            frame_ms: FRAME_MS,
        }
    }

    /// Whether the picture moves: it has a loop and the person did not ask for reduced motion.
    /// A library reads its own setting and asks here.
    #[must_use]
    pub const fn animates(self, reduced_motion: bool) -> bool {
        !reduced_motion && self.loop_ms > 0
    }

    pub fn frame_interval(self) -> std::time::Duration {
        std::time::Duration::from_millis(u64::from(self.frame_ms.max(1)))
    }

    /// The moment to draw: `elapsed_ms` since the picture started, wrapped into the loop, while
    /// the picture animates; the settled one otherwise.
    #[must_use]
    pub const fn time_ms(self, reduced_motion: bool, elapsed_ms: u64) -> u32 {
        if self.animates(reduced_motion) {
            // The remainder is below `loop_ms`, a `u32`, so it fits.
            (elapsed_ms % self.loop_ms as u64) as u32
        } else {
            self.settled_ms
        }
    }
}

/// The gradient of the frame of the spacing, from the top left corner to the bottom right one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenGradient {
    /// Opacity at the start, where the colour is the system accent when the toolkit has one and
    /// the colour of `end` otherwise.
    pub start_opacity: f64,
    /// Opacity at the end.
    pub end_opacity: f64,
    /// What colours the end.
    pub end: PaletteRole,
}

/// The strip of the desktop panel at the top of the frame, filled with the theme's ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    /// Where it is, in pixels of the frame.
    pub shape: RoundRect,
    /// The share of the theme's ink it takes, from 0 to 1.
    pub opacity: f64,
}

/// The frame around the picture of the spacing. Every length is in pixels of the frame, not in
/// units of the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenPlan {
    /// The path the ring strokes: the frame inset by half the ring's width. The gradient fills
    /// it.
    pub frame: RoundRect,
    /// Width of the ring.
    pub ring_width: f64,
    /// The share of the theme's ink the ring takes, from 0 to 1.
    pub ring_opacity: f64,
    /// What fills the frame.
    pub gradient: ScreenGradient,
    /// The panel strip, when the menu bar keeps one and the frame has room for it.
    pub strip: Option<Strip>,
}

/// A picture, ready to draw: scene units, roles and lengths.
#[derive(Clone, Debug, PartialEq)]
pub struct PicturePlan {
    /// Where the scene sits in the rectangle.
    pub fit: PictureFit,
    /// The screen behind the windows; `None` for a picture that has no screen.
    pub canvas: Option<Canvas>,
    /// The windows of a layout or spacing picture, back to front.
    pub windows: Vec<WindowPlan>,
    /// The cells of a thumbnail, back to front.
    pub cells: Vec<CellPlan>,
    /// The "+N" badge; `None` when no window is hidden.
    pub badge: Option<Badge>,
    /// The size of the scene, in the units of the plan: where the badge anchors its corner.
    pub scene_size: (f64, f64),
    /// How the picture moves; `None` for a picture that is always the same.
    pub clock: Option<PictureClock>,
    /// The frame of the spacing picture; `None` for any other picture.
    pub screen: Option<ScreenPlan>,
}

pub(super) fn round(rect: PreviewRect, radius: f64) -> RoundRect {
    RoundRect { rect, radius }
}

/// The rectangle inset by `half` on every side: the path of an outline `2 * half` wide that
/// lies inside the box, as a CSS border does.
pub(super) fn inset(rect: PreviewRect, half: f64) -> PreviewRect {
    PreviewRect {
        x: rect.x + half,
        y: rect.y + half,
        width: rect.width - 2.0 * half,
        height: rect.height - 2.0 * half,
    }
}

/// `tiles` moved apart so that two tiles that do not overlap stand at least `floor` from each
/// other and every tile stands at least `floor` from the edge of a `width` × `height` picture.
/// A side that stands too close gives up the missing distance: all of it at the edge, half of it
/// towards a neighbour (which gives up the other half). Tiles that overlap keep their places.
pub(crate) fn keep_apart(
    tiles: &[PreviewRect],
    width: f64,
    height: f64,
    floor: f64,
) -> Vec<PreviewRect> {
    const EPSILON: f64 = 1e-9;
    let right = |r: &PreviewRect| r.x + r.width;
    let bottom = |r: &PreviewRect| r.y + r.height;
    let overlaps = |a0: f64, a1: f64, b0: f64, b1: f64| a0 < b1 - EPSILON && b0 < a1 - EPSILON;
    // How far one side must give: `edge` when no tile faces it, else half the shortfall to the
    // nearest tile that does.
    let give = |edge: f64, neighbours: Option<f64>| match neighbours {
        Some(distance) => ((floor - distance) / 2.0).max(0.0),
        None => (floor - edge).max(0.0),
    };
    tiles
        .iter()
        .map(|tile| {
            let (tile_right, tile_bottom) = (right(tile), bottom(tile));
            // The distance to the nearest tile `facing` says stands beyond one side.
            let nearest = |facing: &dyn Fn(&PreviewRect) -> Option<f64>| {
                tiles.iter().filter_map(facing).reduce(f64::min)
            };
            let across = |o: &PreviewRect| overlaps(tile.y, tile_bottom, o.y, bottom(o));
            let down = |o: &PreviewRect| overlaps(tile.x, tile_right, o.x, right(o));
            let left = nearest(&|o| {
                (across(o) && right(o) <= tile.x + EPSILON).then_some(tile.x - right(o))
            });
            let to_right = nearest(&|o| {
                (across(o) && o.x >= tile_right - EPSILON).then_some(o.x - tile_right)
            });
            let top = nearest(&|o| {
                (down(o) && bottom(o) <= tile.y + EPSILON).then_some(tile.y - bottom(o))
            });
            let to_bottom = nearest(&|o| {
                (down(o) && o.y >= tile_bottom - EPSILON).then_some(o.y - tile_bottom)
            });
            let (l, r) = (give(tile.x, left), give(width - tile_right, to_right));
            let (t, b) = (give(tile.y, top), give(height - tile_bottom, to_bottom));
            PreviewRect {
                x: tile.x + l,
                y: tile.y + t,
                width: tile.width - l - r,
                height: tile.height - t - b,
            }
        })
        .collect()
}
