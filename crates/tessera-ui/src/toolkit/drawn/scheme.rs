// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-scheme colors and the sidebar selection.

use super::*;

/// A foreground over its background.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorPair {
    /// Text or glyph.
    pub foreground: ColorSpec,
    /// Fill behind it.
    pub background: ColorSpec,
}

/// The colours of a layout picture that change with the colour scheme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PictureColors {
    /// The face the picture sits on; `None` in the light scheme, where it is the system's
    /// button face (E1).
    pub face: Option<PreviewColor>,
    /// The menu bar strip.
    pub bar: PreviewColor,
    /// The top of the backdrop.
    pub backdrop_top: PreviewColor,
    /// The bottom of the backdrop.
    pub backdrop_bottom: PreviewColor,
    /// The outline of the backdrop (`--line` over the backdrop).
    pub outline: PreviewColor,
}

/// The colours that change with the colour scheme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SchemeValues {
    /// The fill behind a tag and a seal: the accent at a share of its strength. The brand teal
    /// never paints a surface.
    pub accent_soft: ColorSpec,
    /// The ink of a tag and a seal over [`accent_soft`](Self::accent_soft): the accent drawn
    /// toward the text colour until it reads 4.5:1 on that fill, whatever accent the system
    /// holds (a plain blue accent reads only 3.7:1 on its own soft fill).
    pub accent_soft_ink: ColorSpec,
    /// A failed or destructive state (`--danger`).
    pub danger: ColorSpec,
    /// The failure strip (`.banner.error`: `--danger` ink on `--card`, outlined in `--danger`).
    pub failure: ColorPair,
    /// The toast: the fill of its pill and the ink on it.
    pub toast: ToastColors,
    /// The layout preview.
    pub preview: PreviewPalette,
    /// The face, bar and backdrop of a layout picture.
    pub picture: PictureColors,
    /// The page the window sits on (`--win`); `None` leaves it to the system's window colour
    /// (E1).
    pub page: Option<ColorSpec>,
    /// The fill of an inset field or well, distinct from the page.
    pub inset_fill: ColorSpec,
    /// The fill of a field the reader reads code in (`--field`): over the card that holds it.
    pub field: ColorSpec,
    /// The face of a push button.
    pub button_face: ControlFace,
    /// The face of an unchecked check box.
    pub checkbox_face: ControlFace,
}

/// The face of a push button or of an unchecked check box: what a provider draws behind the
/// control when the system draws none that shows a border and a shadow. A button takes its
/// corner radius from [`DrawnValues::control_radius`], a check box from
/// [`DrawnValues::checkbox_radius`].
///
/// The button follows `.btn` (`--card`, `--line`, `0 .5px 1.5px #0003`). The check box has no
/// CSS of its own in the prototype: its fill and border are sampled from the prototype capture
/// (light: `#fff` over a `#767676` line; dark: `#3b3b3b` over `#858585`), not copied from a rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlFace {
    /// The fill.
    pub fill: ColorSpec,
    /// The outline.
    pub border: ColorSpec,
    /// Width of the outline, in logical pixels.
    pub border_width: f64,
    /// Opacity of the shadow, 0 to 1; 0 draws none.
    pub shadow_alpha: f64,
    /// Blur radius of the shadow, in logical pixels.
    pub shadow_blur: f64,
    /// How far the shadow falls below the control, in logical pixels.
    pub shadow_offset_y: f64,
}

impl SchemeValues {
    /// The fill behind the box of a verdict (`.verdict`): the accent-soft fill at every level,
    /// the active theme accent softened toward the window background. A provider reads it with
    /// the node's level and never picks a fill; the level stays on the node's text and badge.
    pub const fn verdict_fill(&self, level: Level) -> ColorSpec {
        let _ = level;
        self.accent_soft
    }

    /// The fill a toast of `level` takes in this scheme: the failure pill for a failure, the
    /// plain pill otherwise. The rule lives here, so a provider reads the fill of the node
    /// and never picks one.
    pub const fn toast_fill(&self, level: Level) -> ColorSpec {
        match level {
            Level::Failure => self.toast.error_background,
            _ => self.toast.background,
        }
    }
}

/// The selected row of a sidebar: a tinted fill with an accent bar at its start (`.side .on`).
///
/// Its colours are system colour roles (E1), not values: the Windows block draws the
/// fill as the text colour at a few percent (`--sel`), the bar in the accent (`--accent`) and
/// the row's text in `--ink`; a provider answers each role from its own table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SidebarSelectionValues {
    /// Space between the fill and the row's left and right edges, in logical pixels.
    pub fill_inset_inline: u32,
    /// Space between the fill and the row's top and bottom edges, in logical pixels.
    pub fill_inset_block: u32,
    /// Width of the accent bar, in logical pixels.
    pub bar_width: u32,
    /// Distance of the bar from the row's top and bottom edges on a row `bar_reference_row` high.
    /// A taller or shorter row keeps the ratio `bar_inset / bar_reference_row`.
    pub bar_inset: u32,
    /// Height of the row `bar_inset` is measured on, in logical pixels.
    pub bar_reference_row: u32,
    /// Corner radius of the fill and the bar, in logical pixels.
    pub radius: u32,
    /// The role the fill is made of: laid over the row's background at [`Self::fill_alpha`].
    pub fill: Color,
    /// How much of `fill` shows over the background in the light scheme, out of 255.
    pub fill_alpha_light: u8,
    /// How much of `fill` shows over the background in the dark scheme, out of 255.
    pub fill_alpha_dark: u8,
    /// The role of the bar.
    pub bar: Color,
    /// The role of the text over the selection.
    pub text: Color,
    /// The weight of the text over the selection.
    pub weight: Weight,
}

impl SidebarSelectionValues {
    /// How much of `fill` shows over the background in the scheme, out of 255.
    pub const fn fill_alpha(&self, dark: bool) -> u8 {
        if dark {
            self.fill_alpha_dark
        } else {
            self.fill_alpha_light
        }
    }
}
