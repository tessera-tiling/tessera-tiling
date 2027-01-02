// SPDX-License-Identifier: GPL-3.0-or-later
//! The spacing and control size names.

/// Space between nodes, or the inset one leaves around them.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Spacing {
    /// Around a whole page.
    Page,
    /// Between sections.
    Section,
    /// Between related controls.
    Related,
    /// Between controls that read as one.
    Tight,
    /// Between the head of a page and what follows it.
    Head,
    /// Between a banner and what follows it.
    Banner,
    /// Between the groups of a page.
    Group,
    /// Between a heading and the block it heads.
    Heading,
    /// Between the text of a row and the control beside it (`.row { gap: 16px }`).
    Row,
    /// Between a title and the help line under it.
    Help,
    /// Between the edge of a card and the heading inside it.
    HeadingIndent,
    /// At the sides of a row.
    RowPadH,
    /// Above and below a row.
    RowPadV,
    /// At the sides of a rule row.
    RuleRowPadH,
    /// Between the edge of a row and the second line of it in the compact form.
    CompactIndent,
    /// Above and below the label of a control that has a box around it (a field, a button).
    ControlPadV,
    /// At the sides of the label of a control that has a box around it.
    ControlPadH,
    /// Between a symbol and the text beside it.
    Symbol,
    /// Between the edge of a side panel or a pill (the sidebar, the toast) and what it holds.
    PanelInset,
    /// Between the edge of a field or a pill and the text in it.
    TextInset,
    /// From the edge a bar that floats over a scrolling page sticks to.
    Float,
    /// Below the picture at the top of a page (Appearance), before the first group.
    BelowPagePicture,
    /// Between the label of the compact navigation band and the selector under it.
    NavBand,
    /// Between the rows of a boxed list. The native list puts none between its rows
    /// (GtkListBox, NSTableView, a Kirigami list), so a library maps it to what its own list has.
    ListRowGap,
    /// Between the parts of a row that stacks them under its title (a column of radios and
    /// what follows it).
    Stacked,
    /// Between the options of a choice laid out on one line (`.radios.inline`).
    InlineOption,
    /// Between the lines of a wrapped `.radios.inline` choice (its row gap).
    InlineOptionLine,
    /// Between the edge of a sheet and what it holds (`.sheet`).
    Sheet,
    /// Between the head of a sheet (its title and close button) and its body (`.sheet-head`).
    SheetHead,
    /// Between the filter row of a page — its search field and its tabs — and what follows it
    ///. The field and the tabs keep
    /// [`Self::OptionColumn`] between them (its `gap`).
    FilterRow,
    /// Between a label and the caption under it, which follows it flush (`.check small`).
    Caption,
    /// Between the options of a column of radios (`.radios { gap: 8px }`) and between the controls
    /// of one row (`.ctl { gap: 8px }`).
    OptionColumn,
    /// Between the title line of a row and its description under it (`.copy>p { margin-top: 2px }`).
    RowDescription,
    /// Between the key caps of a combination and the sign that joins them (`.keys`): the gap
    /// of the drawn key cap.
    Keycap,
    /// [`Self::Row`] in the compact form (`.row { gap: 10px }`), which the form gives, and the
    /// space between the lines of the foot of a page (its row gap).
    RowCompact,
    /// Between the leading icon tile and the text, also in a narrow row.
    IconTileGap,
    /// Between the help and the button at the foot of a page, in both forms (its column gap).
    PageFoot,
}

impl Spacing {
    /// Every name, in declaration order.
    /// The gap from a page description to its failure banner.
    pub const BAND_LEAD: Self = Self::Head;

    pub const ALL: &'static [Self] = &[
        Self::Page,
        Self::Section,
        Self::Related,
        Self::Tight,
        Self::Head,
        Self::Banner,
        Self::Group,
        Self::Heading,
        Self::Row,
        Self::Help,
        Self::HeadingIndent,
        Self::RowPadH,
        Self::RowPadV,
        Self::RuleRowPadH,
        Self::CompactIndent,
        Self::ControlPadV,
        Self::ControlPadH,
        Self::Symbol,
        Self::PanelInset,
        Self::TextInset,
        Self::Float,
        Self::BelowPagePicture,
        Self::NavBand,
        Self::ListRowGap,
        Self::Stacked,
        Self::InlineOption,
        Self::InlineOptionLine,
        Self::Sheet,
        Self::SheetHead,
        Self::FilterRow,
        Self::Caption,
        Self::OptionColumn,
        Self::RowDescription,
        Self::Keycap,
        Self::RowCompact,
        Self::IconTileGap,
        Self::PageFoot,
    ];
}

/// The intrinsic size class of a control.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ControlSize {
    /// The regular size.
    Regular,
    /// The dense size.
    Compact,
}

impl ControlSize {
    /// Every name, in declaration order.
    pub const ALL: &'static [Self] = &[Self::Regular, Self::Compact];
}
