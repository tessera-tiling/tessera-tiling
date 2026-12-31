// SPDX-License-Identifier: GPL-3.0-or-later
//! The text style names, declared and drawn.

/// A role in the text scale.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Text {
    /// The title of a page or window.
    Title,
    /// The name of the application where it stands as its mark (the About card).
    Brand,
    /// The heading of a section.
    Heading,
    /// Running text.
    Body,
    /// Small supporting text.
    Caption,
    /// The smallest running text: a hint beside a title or under a name (`small`).
    Hint,
    /// Running text a little under the body: the description of a card, a notice (`.detail p`).
    Note,
    /// The status line under the name of a row (`.cycle-pick small`).
    Status,
    /// The title of a small group inside a card (`.knobs h4`, `.fx`).
    Subhead,
    /// Fixed-width text.
    Mono,
    /// The title of a detail card (`.detail h3`, 1.15em).
    CardTitle,
    /// The title of a sheet or a dialog (`.sheet-head h3`, 1.2em).
    SheetTitle,
}

impl Text {
    /// Every name, in declaration order.
    pub const ALL: &'static [Self] = &[
        Self::Title,
        Self::Brand,
        Self::Heading,
        Self::Body,
        Self::Caption,
        Self::Hint,
        Self::Note,
        Self::Status,
        Self::Subhead,
        Self::Mono,
        Self::CardTitle,
        Self::SheetTitle,
    ];

    /// The share of the body size the title of a page or window takes, in thousandths (1.75em).
    pub const TITLE_EM: u32 = 1750;
    /// The share the mark of the application takes where it stands as its mark, in
    /// thousandths.
    pub const BRAND_EM: u32 = 1300;
    /// The body size itself, in thousandths: a section heading and running text (1em).
    pub const BODY_EM: u32 = 1000;
    /// The share the title of a detail card takes, in thousandths.
    pub const CARD_TITLE_EM: u32 = 1150;
    /// The share the title of a sheet or a dialog takes, in thousandths.
    pub const SHEET_TITLE_EM: u32 = 1200;
    /// The share small supporting text takes, in thousandths, and the fixed-width text set
    /// beside it.
    pub const CAPTION_EM: u32 = 900;
    /// The share the smallest running text takes, in thousandths.
    pub const HINT_EM: u32 = 833;
    /// The share running text a little under the body takes, in thousandths.
    pub const NOTE_EM: u32 = 930;
    /// The share the status line under the name of a row takes, in thousandths.
    pub const STATUS_EM: u32 = 850;
    /// DPI at which text counts as large for contrast requirements.
    pub const LARGE_TEXT_THRESHOLD_DPI: u32 = 144;
    /// The share the title of a small group inside a card takes, in thousandths.
    pub const SUBHEAD_EM: u32 = 880;

    /// The size of the role in thousandths of the system's body size (E2 gives the body size).
    pub const fn em_permille(self) -> u32 {
        match self {
            Self::Title => Self::TITLE_EM,
            Self::Brand => Self::BRAND_EM,
            Self::Heading | Self::Body => Self::BODY_EM,
            Self::CardTitle => Self::CARD_TITLE_EM,
            Self::SheetTitle => Self::SHEET_TITLE_EM,
            Self::Caption | Self::Mono => Self::CAPTION_EM,
            Self::Hint => Self::HINT_EM,
            Self::Note => Self::NOTE_EM,
            Self::Status => Self::STATUS_EM,
            Self::Subhead => Self::SUBHEAD_EM,
        }
    }

    /// The height of one line of the title in thousandths of its size.
    pub const TITLE_LINE: u32 = 1200;
    /// The height of one line of every other role in thousandths of its size (`line-height` 1.45, for the text it holds).
    pub const BODY_LINE: u32 = 1450;

    /// The height of one line of the role in thousandths of its size. A library draws every line of the role this tall and measures it with
    /// the same factor.
    pub const fn line_height_permille(self) -> u32 {
        match self {
            Self::Title => Self::TITLE_LINE,
            Self::Brand
            | Self::Heading
            | Self::CardTitle
            | Self::SheetTitle
            | Self::Body
            | Self::Caption
            | Self::Hint
            | Self::Note
            | Self::Status
            | Self::Subhead
            | Self::Mono => Self::BODY_LINE,
        }
    }
}

/// A text style whose size, weight and colour are drawn values, not a role of the text scale: a
/// provider reads them from [`DrawnValues::text`](super::super::drawn::DrawnValues::text).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DrawnText {
    /// The first line of the HUD card: the name of the layout, or the whole notice.
    HudTitle,
    /// The second line of the HUD card, and the captions and the arrow of a swap comparison.
    HudDetail,
    /// The name of a layout under its picture in a swap comparison.
    HudName,
}

impl DrawnText {
    /// Every name, in declaration order.
    pub const ALL: &'static [Self] = &[Self::HudTitle, Self::HudDetail, Self::HudName];
}
