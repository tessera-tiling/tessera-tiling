// SPDX-License-Identifier: GPL-3.0-or-later
//! LayoutSpec: the declared layout of a node, with its insets and container hints.

use super::*;

/// The structure of one node. The order of its children is the order of the tree.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LayoutSpec {
    pub region: Region,
    pub axis: Axis,
    /// How this node aligns its children across its axis.
    pub align: Align,
    pub span: Span,
    /// Between children, unless a child names its own `lead`.
    pub gap: Option<Spacing>,
    /// The space before this node, when it is not the first child of its parent: it replaces
    /// the parent's `gap` there. The library only translates the name; nothing reads it back.
    pub lead: Option<Spacing>,
    /// Like `lead`, a shell frame role the library translates; it wins over `lead`.
    pub lead_frame: Option<ShellFrame>,
    /// Around the children.
    pub pad: Option<Spacing>,
    pub size: SizeRule,
    /// The least height of the node, whatever its content takes.
    pub min_height: Option<Measure>,
    /// The widest the node grows, whatever its flow gives it: a longer text wraps. The width
    /// is that of what the padding holds, so the padding adds to it.
    pub max_width: Option<Measure>,
    pub compact: Compact,
    /// The role of the node's own text; its line height is the least height of the node.
    pub text: Option<Text>,
    /// Maximum children per line when a native layout wraps.
    pub max_children_per_line: Option<u32>,
    /// Children that do not fit on a line go on the next one. It only has a meaning along
    /// the horizontal axis: a stack turned vertical by the compact form has no lines.
    pub wrap: bool,
    /// Between the lines a wrapped flow makes (`row-gap`); the gap between its children when
    /// unset.
    pub line_gap: Option<Spacing>,
    /// Equal-width wrapping columns: their minimum width and maximum number.
    pub grid: Option<(Measure, u32)>,
    /// Where the node sits over its owner window, when it is an overlay that floats.
    pub anchor: Option<Anchor>,
    /// The buttons among the children share one line, placed at this end of it (the buttons
    /// of a question). They keep the order of the tree.
    pub buttons: Option<Align>,
    /// The buttons stand beside the text, on its line and centred on it, at the `buttons` end,
    /// instead of on a line of their own under it (the button of a banner).
    pub buttons_beside: bool,
    /// The width of the bar this node draws at its start, in the colour of its level; `None`
    /// when it draws none.
    pub bar: Option<Measure>,
    /// A text of this node wraps after this many characters of body text. The measure is a
    /// character count, not a width.
    pub wrap_at: Option<Measure>,
    /// Where the text the node draws sits on its line (a label, a title, the chosen option of
    /// a choice), in the wide form. `Start` and `End` are those of the reading direction, as
    /// for `align`: the library mirrors none of it.
    pub text_align: Align,
    /// [`text_align`](Self::text_align) in the compact form.
    pub text_align_compact: Align,
    /// The least width the text of this node is squeezed to by the controls beside it: it gives
    /// way to them, never to a sliver.
    pub min_width: Option<Measure>,
    /// The columns this row shares with the other rows of its table, in the wide form. `None`:
    /// a titled row gives its title way to its parts, down to `MinTextWidth`.
    pub columns: Option<Columns>,
    /// How far the title of this group stands in from the cards under it.
    pub title_inset: Option<Spacing>,
    /// How far the line under the title of this node stands in, past the control that leads it
    /// (the round control of a radio).
    pub note_inset: Option<Measure>,
    /// This child is the first text beside its stacked parent's leading symbol.
    pub beside_symbol: bool,
    /// The width of the sidebar column of this window.
    pub sidebar_width: Option<Measure>,
    /// How far the sidebar column may grow past its width, in percent of it; read by
    /// [`sidebar_width`].
    pub sidebar_max_percent: Option<Measure>,
    /// Where the node hangs from the node it belongs to, when it floats there.
    pub hang: Option<Hang>,
    /// The gap between the header band of this node and what is under it (the columns under
    /// the title bar of a window). `None`: the node's [`gap`](Self::gap), as between children.
    pub header_gap: Option<Measure>,
    /// What this node is filled with while it is on, in place of its off fill.
    pub selected_fill: Option<Tint>,
    /// [`span`](Self::span) in the compact form: a stacked row gives a control (a number, a
    /// choice, a preview) the whole width; the wide form leaves it its own.
    pub span_compact: Span,
    /// The weight of the text of this node.
    pub weight: Weight,
    /// The colour role of the text of this node; `None` is the ink its kind and level give it.
    pub ink: Option<Color>,
    /// The most lines the text of this node takes: what does not fit ends in an ellipsis at
    /// the end of the last line (a row title, the chosen option of a choice). `None` wraps.
    pub lines: Option<NonZeroU8>,
    /// The node keeps the width of its widest option whichever one it shows, so it does not
    /// resize when the choice changes. Its [`size`](Self::size) caps that width.
    pub keeps_widest: bool,
    /// How the header of this fold is laid out; the body is the children of the node.
    pub header: Option<FoldHeader>,
    /// Between the own text of this node (the title of a question or a sheet) and its first child.
    pub title_gap: Option<Spacing>,
    /// A line is drawn across the node's parent, above this node, when a part of the parent
    /// stands above it: a child before it, or the header of a fold (`.fold>.row`, whose first
    /// row is set apart from the header). The line that sets one part of a card apart.
    pub divider: bool,
    /// The space between that line and the node (`padding-top` under a `border-top`): none
    /// when unset, the line then touches the node.
    pub divider_pad: Option<Spacing>,
    /// The card, or the list or group that stands in a card of its own ([`Look::Carded`]),
    /// stands flush in its column, with no margin outside its frame (the `.list`
    /// has none), though a card of the tree keeps the margin of [`CardValues::margin`]
    /// otherwise. Under the title of a group it stands [`Spacing::Heading`] away. A button of
    /// [`Look::Borderless`] keeps no native padding, so its text lines up with its siblings.
    pub flush: bool,
    /// The node scrolls as a whole when its content exceeds its room: vertically for a page or
    /// list, and horizontally for a table whose columns are wider than its room. The core says
    /// it; a library never decides what scrolls.
    pub scrolls: bool,
    /// The tallest the node grows in the compact form, in points; what it holds past that
    /// scrolls inside it (see [`scrolls`](Self::scrolls)). `None` grows with the content.
    pub compact_max_height: Option<u32>,
    /// The tallest the node grows in any form, in points; what it holds past that scrolls
    /// inside it (a list of a sheet). `None` grows with the content.
    pub max_height: Option<u32>,
    /// The node keeps to the end of its scrolling parent while its siblings scroll past: the
    /// row that adds an item to the list it ends.
    pub sticky: bool,
    /// When `max_width` leaves the node narrower than its room across a vertical flow, it sits
    /// in the middle of it (a page column) rather than at the start.
    pub centered: bool,
    /// The node stands before the own title of its row, at the start of the line (the picture
    /// of a Mouse option); the title and the other children follow it.
    pub before_title: bool,
    /// The node stays on the line of the sibling before it (a unit of a number, which stays with
    /// its knob and box). A kept run stays together unless `can_break_before` permits a break in
    /// a run wider than a full line.
    pub keeps_with_previous: bool,
    /// This child may start a line when its kept group is wider than a full line.
    pub can_break_before: bool,
    /// In a group that wraps, the node runs on in the last line of the wrapping text before
    /// it when it fits there, as an inline phrase of that text (a keycap in a sentence); else
    /// it flows as any other child. The library reports the last line ([`solve_with_last_lines`]).
    pub inline_run: bool,
    /// The parts of this node stand at the end of its line, after its own title, which keeps
    /// the lead and takes the room they leave (a row). A node with no title has none to keep,
    /// and the layout reads this only with a title.
    pub trail: bool,
    /// The node is the head of a page ([`TranslationTable::page_head_in_list`]).
    pub page_head: bool,
    /// How the node gives way when its row is narrower than its content.
    pub give_way: GiveWay,
    /// The extent the node shares with the nodes at its place in the siblings of its parent.
    pub shared_extent: Option<SharedExtent>,
}

impl LayoutSpec {
    pub(super) const DEFAULT: Self = Self {
        region: Region::Content,
        axis: Axis::Vertical,
        align: Align::Start,
        span: Span::Content,
        gap: None,
        lead: None,
        lead_frame: None,
        pad: None,
        size: SizeRule::Intrinsic,
        min_height: None,
        max_width: None,
        compact: Compact::Keep,
        text: None,
        max_children_per_line: None,
        wrap: false,
        line_gap: None,
        grid: None,
        anchor: None,
        buttons: None,
        buttons_beside: false,
        bar: None,
        wrap_at: None,
        text_align: Align::Start,
        text_align_compact: Align::Start,
        min_width: None,
        columns: None,
        title_inset: None,
        note_inset: None,
        beside_symbol: false,
        sidebar_width: None,
        sidebar_max_percent: None,
        hang: None,
        header_gap: None,
        selected_fill: None,
        span_compact: Span::Content,
        weight: Weight::Regular,
        ink: None,
        lines: None,
        keeps_widest: false,
        header: None,
        title_gap: None,
        divider: false,
        divider_pad: None,
        flush: false,
        scrolls: false,
        compact_max_height: None,
        max_height: None,
        sticky: false,
        centered: false,
        before_title: false,
        keeps_with_previous: false,
        can_break_before: false,
        inline_run: false,
        page_head: false,
        trail: false,
        give_way: GiveWay::Late,
        shared_extent: None,
    };

    /// The structure a node of this kind has unless its builder sets another.
    pub const fn of(kind: NodeKind) -> Self {
        let base = Self::DEFAULT;
        match kind {
            // The window of the shell: its sidebar is as wide as the table says, and the
            // columns start a header gap under the header.
            NodeKind::Window => Self {
                align: Align::Stretch,
                sidebar_width: Some(Measure::SidebarWidth),
                sidebar_max_percent: Some(Measure::SidebarMaxPercent),
                header_gap: Some(Measure::HeaderGap),
                ..base
            },
            NodeKind::SecondarySurface | NodeKind::Search => Self {
                align: Align::Stretch,
                ..base
            },
            NodeKind::Header => Self {
                region: Region::Header,
                axis: Axis::Horizontal,
                align: Align::Center,
                text: Some(Text::Title),
                weight: Weight::Medium,
                ..base
            },
            NodeKind::Footer => Self {
                region: Region::Footer,
                axis: Axis::Horizontal,
                align: Align::Center,
                size: SizeRule::Metric(Measure::FooterHeight),
                text: Some(Text::Caption),
                ..base
            },
            NodeKind::Sidebar => Self {
                region: Region::Sidebar,
                align: Align::Stretch,
                gap: Some(Spacing::Tight),
                pad: Some(Spacing::Related),
                size: SizeRule::Metric(Measure::SidebarWidth),
                compact: Compact::Hide,
                ..base
            },
            NodeKind::NavItem | NodeKind::MenuItem => Self {
                axis: Axis::Horizontal,
                align: Align::Center,
                text: Some(Text::Body),
                ..base
            },
            NodeKind::SearchPopup => Self {
                region: Region::Overlay,
                align: Align::Stretch,
                size: SizeRule::AtMost(Measure::PopupMaxWidth),
                hang: Some(Hang::Below {
                    gap: Spacing::Tight,
                    wider: Measure::SearchPopupExtra,
                }),
                ..base
            },
            NodeKind::Page => Self {
                align: Align::Stretch,
                gap: Some(Spacing::Section),
                pad: Some(Spacing::Page),
                size: SizeRule::Fill,
                compact: Compact::Inset,
                ..base
            },
            NodeKind::Group => Self {
                align: Align::Stretch,
                gap: Some(Spacing::ListRowGap),
                min_width: Some(Measure::MinTextWidth),
                title_inset: Some(Spacing::HeadingIndent),
                ..base
            },
            // The header is the peer's, and a closed fold is no more than it: a row high.
            NodeKind::Fold => Self {
                align: Align::Stretch,
                gap: Some(Spacing::Related),
                size: SizeRule::AtLeast(Measure::MinRowHeight),
                header: Some(FoldHeader::STANDARD),
                ..base
            },
            NodeKind::Card => Self {
                align: Align::Stretch,
                gap: Some(Spacing::Related),
                pad: Some(Spacing::Related),
                ..base
            },
            NodeKind::List | NodeKind::TrayMenu => Self {
                align: Align::Stretch,
                gap: Some(Spacing::Tight),
                ..base
            },
            NodeKind::ListRow => Self {
                axis: Axis::Horizontal,
                align: Align::Center,
                gap: Some(Spacing::Row),
                size: SizeRule::AtLeast(Measure::MinRowHeight),
                min_width: Some(Measure::MinTextWidth),
                compact: Compact::Stack,
                text: Some(Text::Body),
                weight: Weight::Medium,
                trail: true,
                ..base
            },
            NodeKind::Chip => Self {
                axis: Axis::Horizontal,
                align: Align::Center,
                gap: Some(Spacing::Related),
                text: Some(Text::Hint),
                selected_fill: Some(Tint::CHIP_ON_FILL),
                ..base
            },
            NodeKind::Note => Self {
                min_width: Some(Measure::MinTextWidth),
                text: Some(Text::Caption),
                ink: Some(Color::SecondaryText),
                ..base
            },
            NodeKind::Feedback => Self {
                text: Some(Text::Caption),
                ..base
            },
            NodeKind::Banner => Self {
                min_width: Some(Measure::MinTextWidth),
                text: Some(Text::Body),
                buttons: Some(Align::End),
                buttons_beside: true,
                ..base
            },
            NodeKind::Info | NodeKind::Hud | NodeKind::Notification => Self {
                text: Some(Text::Body),
                ..base
            },
            NodeKind::Dialog | NodeKind::Sheet => Self {
                region: Region::Overlay,
                align: Align::Stretch,
                gap: Some(Spacing::Related),
                pad: Some(Spacing::Related),
                size: SizeRule::AtMost(Measure::PopupMaxWidth),
                anchor: Some(Anchor::Center),
                // `.sheet-head h3 { font-size: 1.2em; font-weight: 650 }`
                text: Some(Text::SheetTitle),
                weight: Weight::Heading,
                ..base
            },
            NodeKind::Toast => Self {
                region: Region::Overlay,
                axis: Axis::Horizontal,
                align: Align::Center,
                pad: Some(Spacing::Related),
                size: SizeRule::AtMost(Measure::ToastMaxWidth),
                min_width: Some(Measure::MinTextWidth),
                text: Some(Text::Body),
                anchor: Some(Anchor::BottomCenter(EdgeGap::Toast)),
                ..base
            },
            // The chosen option is the value of its row: at the end beside the title, at the
            // start under it once the row stacks.
            NodeKind::Choice => Self {
                size: SizeRule::AtMost(Measure::PopupMaxWidth),
                span_compact: Span::Full,
                text_align: Align::End,
                text_align_compact: Align::Start,
                lines: Some(NonZeroU8::MIN),
                keeps_widest: true,
                ..base
            },
            // The line under a radio stands in past its round control, under its title.
            NodeKind::Radio => Self {
                note_inset: Some(Measure::RadioTitleInset),
                ..base
            },
            // A control and its caption, side by side.
            NodeKind::Switch | NodeKind::ShortcutRecorder => Self {
                gap: Some(Spacing::Related),
                ..base
            },
            // The number in its box reads from the end, like a figure in a column; the box is
            // the whole width of a stacked row.
            NodeKind::Number => Self {
                gap: Some(Spacing::Related),
                span_compact: Span::Full,
                text_align: Align::End,
                text_align_compact: Align::End,
                ..base
            },
            // A picture keeps its measured size; the text beside it gives way.
            NodeKind::Preview => Self {
                span_compact: Span::Full,
                give_way: GiveWay::Never,
                ..base
            },
            NodeKind::Diagram => Self {
                give_way: GiveWay::Never,
                ..base
            },
            // The title of a question stands a heading gap over its body, the children keep a
            // related gap, the buttons end the line, and the content is a page pad in from the
            // edge. The overlay (region, size, anchor) is the dialog's, which a question takes
            // on top of this.
            NodeKind::Question => Self {
                title_gap: Some(Spacing::Heading),
                gap: Some(Spacing::Related),
                pad: Some(Spacing::Page),
                buttons: Some(Align::End),
                ..base
            },
            NodeKind::Entry
            | NodeKind::Color
            | NodeKind::Button
            | NodeKind::Link
            | NodeKind::FieldButton
            | NodeKind::Table
            | NodeKind::AreaBoard
            | NodeKind::TextField => base,
            // The thinnest line across the list, set apart from the rows around it by the list's
            // own gap.
            NodeKind::Separator => Self {
                align: Align::Stretch,
                size: SizeRule::Metric(Measure::Hairline),
                ..base
            },
            // A selector field, not a pill: the width is the prototype «Mais…».
            NodeKind::MenuButton => Self {
                size: SizeRule::Metric(Measure::SelectorWidth),
                ..base
            },
        }
    }

    /// A paragraph that describes the page it sits under (the line under a page title): a note
    /// that wraps after [`Measure::IntroChars`] characters of body text. It is set in the body
    /// size, as the `.page-head p` inherits it from the window.
    pub const fn description() -> Self {
        Self {
            text: Some(Text::Body),
            wrap_at: Some(Measure::IntroChars),
            ..Self::of(NodeKind::Note)
        }
    }

    /// How much of the cross extent the node takes in the form (`compact` or wide): the
    /// stacked row hands it the whole width, the wide row leaves it its own.
    pub const fn span_in(self, compact: bool) -> Span {
        if compact {
            self.span_compact
        } else {
            self.span
        }
    }

    /// Where the text of the node sits on its line in the form (`compact` or wide). A library
    /// gives the text this alignment and chooses none; `Stretch` is read as `Start`.
    pub const fn text_align_in(self, compact: bool) -> Align {
        if compact {
            self.text_align_compact
        } else {
            self.text_align
        }
    }
}

/// The space around a container's children: a spacing name, the compact inset, the box of a
/// drawn look, already in logical pixels ([`DrawnValues::look_box`]), or a spacing name at the
/// start edge only (the end, top and bottom edges have none).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Inset {
    Space(Spacing),
    Metric(Measure),
    /// `top` is room inside the top edge only, past `block`.
    Drawn {
        inline: u32,
        block: u32,
        top: u32,
    },
    Start(Spacing),
}

/// A native spacing name or a drawn-content gap already in logical pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gap {
    Space(Spacing),
    Drawn(u32),
}

impl Gap {
    pub fn resolve(self, table: &impl TranslationTable) -> u32 {
        match self {
            Self::Space(name) => table.spacing(name),
            Self::Drawn(value) => value,
        }
    }
}

/// What a toolkit with a native container needs to build one for a node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContainerHint {
    pub axis: Axis,
    pub align: Align,
    /// The name of the space between children; the library's table gives its value. A child
    /// with its own `lead` is spaced by that name instead, read from the child node.
    pub gap: Option<Spacing>,
    /// The space between children in logical pixels, which a drawn look gives in place of
    /// `gap` ([`DrawnValues::look_box`]).
    pub drawn_gap: Option<u32>,
    /// The space around the children; the library's table gives a named one its value.
    pub pad: Option<Inset>,
    /// The least height in logical pixels a drawn look gives, in place of the layout's.
    pub min_height: Option<u32>,
    /// The children go on the next line when they do not fit on this one.
    pub wrap: bool,
    /// Maximum children per line, as declared by the core.
    pub max_children_per_line: Option<u32>,
    /// Between wrapped lines: an explicit name or the drawn look's value.
    pub line_gap: Option<Gap>,
    /// The children that take a part ([`SizeRule::Fill`], [`SizeRule::Fraction`]) share the
    /// main extent of the container ([`shares_extent`]).
    pub shares: bool,
    /// The table a titled row lays its title and its parts in ([`LayoutSpec::columns`]).
    pub columns: Option<Columns>,
    /// The parts trail and the title keeps the lead ([`LayoutSpec::trail`]).
    pub trail: bool,
    /// The end of the line the buttons among the children share ([`LayoutSpec::buttons`]).
    pub buttons: Option<Align>,
    /// Equal-width wrapping columns: their minimum width and maximum number
    /// ([`LayoutSpec::grid`]).
    pub grid: Option<(Measure, u32)>,
    /// Between the own text of the node and its first child ([`LayoutSpec::title_gap`]).
    pub title_gap: Option<Spacing>,
    /// The node stands flush in its column ([`LayoutSpec::flush`]).
    pub flush: bool,
    /// The name of the space around the children as the node declares it
    /// ([`LayoutSpec::pad`]), before a look or the form gives `pad`.
    pub pad_name: Option<Spacing>,
}

impl ContainerHint {
    /// The gap between children, with the look's value before the layout's name.
    pub fn resolved_gap(&self, table: &impl TranslationTable) -> u32 {
        gap_value(self.gap, self.drawn_gap, table)
    }

    /// The declared line gap, or the main gap when the flow declares none.
    pub fn resolved_line_gap(&self, table: &impl TranslationTable) -> u32 {
        self.line_gap
            .map_or_else(|| self.resolved_gap(table), |gap| gap.resolve(table))
    }
}

pub(super) fn gap_value(
    gap: Option<Spacing>,
    drawn_gap: Option<u32>,
    table: &impl TranslationTable,
) -> u32 {
    drawn_gap.unwrap_or_else(|| gap.map_or(0, |name| table.spacing(name)))
}
