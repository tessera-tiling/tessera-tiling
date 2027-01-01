// SPDX-License-Identifier: GPL-3.0-or-later
//! The window frame: sizes, rects, pads, the viewport and the window spec.

use super::*;

/// The native value of each name, in logical pixels. Every name is required: a library
/// that forgets one does not compile.
pub trait TranslationTable {
    /// The space a [`Spacing`] name stands for.
    fn spacing(&self, name: Spacing) -> u32;
    /// The extent of a control of this size class along the flow it sits in.
    fn control_size(&self, name: ControlSize) -> u32;
    /// The line height of a role in the text scale.
    fn text(&self, name: Text) -> u32;
    /// The value of a role of measure.
    fn metric(&self, name: Measure) -> u32;
    /// The vertical step of a rule row, including its divider.
    fn rule_row_step(&self) -> u32;
    /// Whether the library realizes a group drawn with `look` as one native control (a
    /// segmented control): the group is a leaf it measures (E3), and its children are parts of
    /// that control, never placed.
    fn one_control(&self, look: Look) -> bool;
    /// Whether the library draws each [`Look::FormRow`] of a group as a card of its own: the
    /// rows stand a [`Spacing::Tight`] apart and no line separates them. Otherwise one card
    /// holds the rows and a line spans it.
    fn row_cards(&self) -> bool;
    /// Whether the page head stands in the list of its page. A library that draws the head in
    /// the shell, outside the list (above it), says `false`: the solver then gives the head no
    /// frame and the first block of the page starts at the top of the list.
    fn page_head_in_list(&self) -> bool;
    /// The space of a [`ShellFrame`] role (0 for the selector height means its natural height).
    fn shell_frame(&self, role: ShellFrame) -> u32;
}

/// A frame of the preferences shell a library may draw differently from its spacing scale.
#[derive(Clone, Copy, Debug, Eq, PartialEq, strum::EnumIter)]
pub enum ShellFrame {
    /// The padding above and below the page content.
    PageBlock,
    /// The space between the search and the first row of the sidebar tree.
    TreeGap,
    /// The margin around the compact selector.
    SelectorMargin,
    /// The height of the compact selector; 0 is its natural height.
    SelectorHeight,
}

/// A width and a height.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// A frame's place and size, from the start of the viewport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub(super) const fn right(self) -> u32 {
        self.x + self.width
    }

    pub(super) const fn bottom(self) -> u32 {
        self.y + self.height
    }

    /// The rect `by` inside every edge, never past its middle.
    pub(super) fn inset(self, by: u32) -> Self {
        self.inset_by(Pads {
            start: by,
            end: by,
            block: by,
            top: 0,
            foot: None,
        })
    }

    /// The rect `pads` inside its edges: `start` inside the left one, `end` inside the right
    /// one (`solve` mirrors them for right-to-left), `block` inside the top and bottom ones,
    /// `top` more inside the top one; a `foot` stands for `block` at the bottom one. Sides that overlap
    /// share the room in proportion to what they ask.
    pub(super) fn inset_by(self, pads: Pads) -> Self {
        let inline = pads.start + pads.end;
        let start = if inline <= self.width {
            pads.start
        } else {
            self.width * pads.start / inline
        };
        let end = pads.end.min(self.width - start);
        let down = pads.block.min(self.height / 2);
        let up = (down + pads.top).min(self.height - down);
        let foot = pads.foot.map_or(down, |foot| foot.min(self.height - up));
        Self {
            x: self.x + start,
            y: self.y + up,
            width: self.width - start - end,
            height: self.height - up - foot,
        }
    }
}

/// The padding inside a node, in logical pixels.
#[derive(Clone, Copy)]
pub(super) struct Pads {
    pub(super) start: u32,
    pub(super) end: u32,
    pub(super) block: u32,
    /// Inside the top edge only, past `block`.
    pub(super) top: u32,
    /// Inside the bottom edge only, past `block`.
    pub(super) foot: Option<u32>,
}

impl Pads {
    pub(super) fn of(pad: Option<Inset>, table: &impl TranslationTable) -> Self {
        let (start, end, block, top) = match pad {
            None => (0, 0, 0, 0),
            Some(Inset::Space(name)) => {
                let by = table.spacing(name);
                (by, by, by, 0)
            }
            Some(Inset::Metric(name)) => {
                let by = table.metric(name);
                (by, by, by, 0)
            }
            Some(Inset::Start(name)) => (table.spacing(name), 0, 0, 0),
            Some(Inset::Drawn { inline, block, top }) => (inline, inline, block, top),
        };
        Self {
            start,
            end,
            block,
            top,
            foot: None,
        }
    }

    pub(super) const fn inline(self) -> u32 {
        self.start + self.end
    }
}

/// Where one node goes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame {
    pub id: NodeId,
    pub rect: Rect,
}

/// The room a surface is laid out in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Viewport {
    pub size: Size,
    /// At or under the compact breakpoint of the window ([`WindowSpec::viewport`]).
    pub compact: bool,
}

/// The way text and controls run: [`solve`] mirrors every frame for right-to-left.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    Ltr,
    Rtl,
}

/// The direction the negotiated locale lays out in. The locale's own catalog declares it, so a
/// new right-to-left catalog needs no change here; a library mirrors natively what this says.
pub fn direction_of(localizer: &tessera_i18n::Localizer) -> Direction {
    match localizer.text_direction() {
        tessera_i18n::TextDirection::Ltr => Direction::Ltr,
        tessera_i18n::TextDirection::Rtl => Direction::Rtl,
    }
}

/// The structure of a window's size: the only reader of the preferences window sizes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowSpec {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) min_height: u32,
    pub(super) compact_width: u32,
    pub(super) tight_width: u32,
    pub(super) narrow_width: u32,
    pub(super) resize: Resize,
    pub(super) opens_on: Output,
    pub(super) maximizable: bool,
    pub(super) fullscreenable: bool,
}

/// The axes along which the reader may resize a window.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Resize {
    /// None: the window keeps the size it opens with.
    Fixed,
    Horizontal,
    /// The height only: the width stays what the window opens with.
    Vertical,
    Both,
}

/// The output a window opens on.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Output {
    /// The one the reader is working on.
    Focused,
    /// The primary one.
    Primary,
}

impl WindowSpec {
    pub const PREFERENCES: Self = Self {
        width: crate::preferences::WINDOW_WIDTH,
        height: crate::preferences::WINDOW_HEIGHT,
        min_height: crate::preferences::WINDOW_MIN_HEIGHT,
        compact_width: crate::preferences::COMPACT_WIDTH,
        tight_width: crate::preferences::TIGHT_WIDTH,
        narrow_width: crate::preferences::NARROW_WIDTH,
        resize: Resize::Vertical,
        opens_on: Output::Focused,
        maximizable: false,
        fullscreenable: false,
    };

    /// Whether the user or window manager may maximize the window.
    pub const fn maximizable(self) -> bool {
        self.maximizable
    }

    /// Whether the user or window manager may fullscreen the window.
    pub const fn fullscreenable(self) -> bool {
        self.fullscreenable
    }

    /// The axes along which the reader may resize the window.
    pub const fn resize(self) -> Resize {
        self.resize
    }

    /// The output the window opens on.
    pub const fn opens_on(self) -> Output {
        self.opens_on
    }

    /// The width a window opens with.
    pub const fn width(self) -> u32 {
        self.width
    }

    /// The height a window opens with.
    pub const fn height(self) -> u32 {
        self.height
    }

    /// The least height a window takes.
    pub const fn min_height(self) -> u32 {
        self.min_height
    }

    /// The width at or under which the compact form applies.
    pub const fn compact_width(self) -> u32 {
        self.compact_width
    }

    /// The width at or under which a window is tighter than compact: the second breakpoint,
    /// where the chrome gives up what the compact form kept.
    pub const fn tight_width(self) -> u32 {
        self.tight_width
    }

    /// The narrowest width the window must fit in, in every locale.
    pub const fn narrow_width(self) -> u32 {
        self.narrow_width
    }

    /// Whether a window `width` wide is in the compact form: at or under the compact width.
    pub const fn is_compact(self, width: u32) -> bool {
        is_compact_at(width, self.compact_width)
    }

    /// The viewport of a window `size` big.
    pub const fn viewport(self, size: Size) -> Viewport {
        Viewport {
            size,
            compact: self.is_compact(size.width),
        }
    }

    /// The size the window takes on a screen with `available` room: the size it opens with,
    /// capped to the room, so a library only applies it.
    pub fn fit(self, available: Size) -> Size {
        Size {
            width: self.width.min(available.width),
            height: self.height.min(available.height),
        }
    }

    /// The least height the window takes on a screen with `available` room: the minimum,
    /// capped to the room like [`fit`](Self::fit), so it never exceeds the height it opens at.
    pub fn fit_min_height(self, available: Size) -> u32 {
        self.min_height.min(available.height)
    }

    /// The height a window `height` tall keeps on a screen with `available` room: its own, also
    /// above the height it opened with, between the least one and the room.
    pub fn keep_height(self, height: u32, available: Size) -> u32 {
        height.clamp(self.fit_min_height(available), available.height)
    }
}
