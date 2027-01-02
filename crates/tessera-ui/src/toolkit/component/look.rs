// SPDX-License-Identifier: GPL-3.0-or-later
//! How a node looks: heading level, symbol, tag tone, look and group frame.

use super::*;

/// The level of a heading an assistive technology announces: the title of the page is the
/// first level, the title of a group the second, a line inside a group that heads what follows it the third. The core
/// declares it; a library only hands it to its technology.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum HeadingLevel {
    /// The title of the page.
    One,
    /// The title of a group.
    Two,
    /// A heading inside a group.
    Three,
}

/// The symbol a node shows beside its text: a neutral name the library maps to its own
/// glyph. A status symbol is a shape per state, so the colour of its [`Level`] is not the only
/// cue.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Symbol {
    /// The symbol of "copy".
    Copy,
    /// A status that has not been read yet.
    StatusUnknown,
    /// A status that is in order.
    StatusGranted,
    /// A status that was never in order.
    StatusDenied,
    /// A status that was in order and no longer is.
    StatusRevoked,
    /// A benefit that arranges windows.
    BenefitArrange,
    /// A benefit that records nothing.
    BenefitNoRecording,
    /// A benefit that keeps the data on this machine.
    BenefitLocal,
    /// The mark of the application.
    BrandMark,
    /// The glyph of the navigation item of a section.
    Section(SectionId),
    /// The glyph of the permission row of the sidebar.
    Permission,
    /// The glyph of a warning.
    Warning,
    /// The chevron of a fold: it points at the body that opens, and the one after the words of a
    /// link points at the page it opens.
    Disclosure,
    /// The bin of the button that removes.
    Remove,
    /// A monitor: the head of a column that is one monitor's.
    Monitor,
    /// The plus of the button that adds something.
    Plus,
    /// The pencil of the button that edits.
    Edit,
    /// The cross-hairs of the button that picks a window, and of the verdict.
    Target,
    /// The handle a rule is dragged by.
    Grip,
    /// A regular expression.
    Regex,
    /// The arrow up: the rule goes earlier.
    MoveEarlier,
    /// The arrow down: the rule goes later.
    MoveLater,
    /// The magnifier at the start of a search field.
    Search,
    /// The bell of the button that shows a test notice.
    Notice,
    /// The mark that clears what a field holds.
    Clear,
    /// The glyph a banner of this level leads with: a shape per level, so the colour is not the
    /// only cue.
    Level(Level),
    /// The glyph of an application whose own icon the system does not give: one per kind of
    /// application, as the `sym` of the window.
    Application(AppGlyph),
    /// The installed icon of Tessera itself.
    OwnApplication,
}

impl Symbol {
    /// The symbol a library without icons of its own draws in place of this one: the design
    /// marks a regular expression with the icon of an editor.
    #[must_use]
    pub const fn without_native_icons(self) -> Self {
        match self {
            Self::Regex => Self::Application(AppGlyph::Editor),
            _ => self,
        }
    }
}

/// The colour of a [`Look::Tag`]: brand, muted, or failure.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum TagTone {
    /// The brand colour on its outline and its text (`.tag.brand`).
    #[default]
    Brand,
    /// The muted ink (`.tag`).
    Muted,
    /// Danger ink on a tint of the danger colour (`.tag.err`).
    Failure,
}

impl TagTone {
    /// The fill of a failure tag: the danger colour at 16 %, over the surface under the tag.
    pub const FAILURE_FILL: super::super::names::ColorSpec =
        super::super::names::ColorSpec::role(Color::Danger).alpha(16);

    /// The ink of a failure tag on the surfaces a row lies on: a card, the window and an inset.
    #[must_use]
    pub fn failure_ink(
        palette: &dyn super::super::names::ThemePalette,
        scheme: super::super::names::ColorScheme,
    ) -> crate::hud::HudColor {
        let rgb = |role| {
            let color = palette.color(role, scheme);
            [color.red, color.green, color.blue]
        };
        let grounds = [Color::Card, Color::WindowBackground, Color::Inset].map(rgb);
        let [red, green, blue] = Self::failure_ink_on(rgb(Color::Danger), grounds);
        crate::hud::HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }

    /// `danger`, moved toward black or white only as far as it needs to read on
    /// [`Self::FAILURE_FILL`] over each of `surfaces`.
    #[must_use]
    pub fn failure_ink_on(danger: [u8; 3], surfaces: [[u8; 3]; 3]) -> [u8; 3] {
        let share = f64::from(Self::FAILURE_FILL.alpha) / 100.0;
        let grounds = surfaces.map(|under| crate::wcag::composite(danger, under, share));
        crate::wcag::readable(Color::Danger, danger, &grounds, false)
    }
}

/// How a node is drawn beyond what its kind says: the class of the part. The core
/// declares it and keeps the lengths in [`DrawnValues::areas`]; a library only paints it.
///
/// [`DrawnValues::areas`]: super::super::drawn::DrawnValues::areas
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, strum::EnumIter)]
pub enum Look {
    /// What the kind draws, unchanged.
    #[default]
    Plain,
    /// A centred decorative symbol on a square accent ground.
    IconTile,
    /// A switch drawn as a check box (`input[type=checkbox]`).
    Checkbox,
    /// A switch drawn as a check box with its text beside it (`label > input[type=checkbox]`).
    CaptionedCheckbox,
    /// A text drawn in a pill that states a fact (`.tag`).
    Tag(TagTone),
    /// A count or a flag at the end of a sidebar row, in a pill filled with the colour of its
    /// level and its text in that colour, with no outline (`.nav-badge`), in the drawn values
    /// of `DrawnValues::nav_badge`.
    NavBadge(Level),
    /// A text drawn as the key cap of a key it names, not one to press (`kbd, .key`), in the
    /// drawn key cap values (`DrawnValues::keycap`).
    Keycap,
    /// The card that holds the monitors of the Areas page and the line that names their scope
    /// (`.mon-scope`).
    MonitorScope,
    /// The line under the monitors: the scope on the left, its resolution on the right
    /// (`.mon-scope-head`).
    MonitorScopeHead,
    /// The pill that marks the card the user is on (`.here`).
    Here,
    /// A card of the board of areas (`.area-card`).
    AreaCard,
    /// A row of the list of windows (`.win-row`).
    WindowRow,
    /// The filter over the list of windows (`.list-head input`).
    ListFilter,
    /// A text field drawn as the platform's own search field, whose clear mark empties the text:
    /// the field reports the empty text as it reports any edit, and the page takes it as such.
    SearchField,
    /// The block a list shows in place of its rows (`.empty`).
    EmptyList,
    /// A list of rows drawn as one card (`.list`): the rows hold the card edge to edge, and a
    /// row that declares a divider is set apart from the one above by a line across the card.
    RowList,
    /// The bar of the selection, floating over the page (`.bulk`).
    SelectionBar,
    /// A button drawn as a line of text in the accent colour, led by its symbol: the row that
    /// adds an item to a list (`.add-row`).
    AddRow,
    /// The card that holds the test of the rules on a window (`.tester`).
    Tester,
    /// The title line of that card (`.tester label`).
    TesterTitle,
    /// The box that states what the rules do to the tested window (`.verdict`).
    Verdict,
    /// The column of lines inside that box (`.verdict .lines`).
    VerdictLines,
    /// One line of that column: the bold words and their reason (`.verdict li`).
    VerdictLine,
    /// A row of a list of rules (`.rule-row`); `.rule-row.off .copy` is the node's dimming.
    RuleRow,
    /// The pill that names what a rule does (`.fx`).
    Effect,
    /// An expression set in fixed-width text on a field background (`.rule-row code`).
    Code,
    /// A selectable, read-only multiline report on a field background.
    Report,
    /// The box that states which open windows a rule reaches (`.reach`).
    Reach,
    /// A window in that box, set in from its start after a mark (`.reach li`).
    ReachItem,
    /// The title of a group of the rule form: small, semibold and in the muted ink
    /// (`.editor h4`).
    FormHeading,
    /// A group of chips drawn as one segmented control: one segment per chip, in order, the
    /// chip that is on the segment chosen; at most one is on (`.segc`).
    Segmented,
    /// A segmented choice with the selected level in the accent.
    Levels,
    /// A line under the title of a banner, in the muted ink (`.banner p`).
    BannerDetail,
    /// The title of a banner: semibold, in the normal text colour (`.banner strong`).
    BannerTitle,
    /// A status banner with the banner insets.
    StatusBanner,
    /// An unboxed state with an icon and optional navigation.
    StatusLine,
    /// A list or a fold that stands in a card of its own, rows or header and body inside it
    /// (`.list`, `.fold` in a `.card`): the card is this node, not a parent the page declares.
    Carded,
    /// A row of a card of settings (`.row`): it keeps the card's row padding itself, so the
    /// card holds its rows edge to edge and the line between two rows spans the card.
    FormRow,
    /// A block of text with the fixed block padding of `.pad` (14px) and the inline padding of
    /// the rows under it, as the hint over the base combinations has.
    Pad,
    /// A row of the list of shortcuts (`.sc-row`): tighter than a row of settings, with a padding
    /// and a least height of its own.
    ShortcutRow,
    /// A row of a short list that is read and never set (`.welcome-body .list .row`): the least
    /// padding of a row, and no higher than a key cap asks for.
    ReadRow,
    /// The card of the identity of the app on the About page (`.about`): a padding of its own,
    /// wider than a card of rows.
    Identity,
    /// The line that explains the row or the option it stands under, in the muted ink
    /// (`.copy > p`, `.check small`).
    Help,
    /// A list or a table drawn as one card: the surface, the outline and the rounded corners of
    /// `.list`, with the rows it holds set apart by their dividers.
    Boxed,
    /// A row of the cycle of layouts (`.cycle-row`).
    CycleRow,
    /// A row of the table "Where to use" (`.matrix .mrow`).
    MatrixRow,
    /// The head of the table "Where to use" (`.matrix .mhead`).
    MatrixHead,
    /// A card of the catalog of the sheet that adds a layout (`.catalog button`).
    CatalogCard,
    /// The grid of the cards of that catalog (`.catalog`): it spaces them by its own gap.
    Catalog,
    /// The command that connects an agent, set in fixed-width text on a field background
    /// (`.codeline code`).
    Command,
    /// A line over a card that ends where the drawn edge of the card does: the node stands in
    /// from both sides by the card margin (the button over a list).
    CardEdge,
    /// A button drawn with no bezel: its symbol and text alone (`.btn.ghost`).
    Borderless,
    /// A node whose text is set in the muted ink and drawn as its kind otherwise (`.prev-bar`).
    Muted,
    /// A number drawn as its title with the value and unit read at the end of that line and the
    /// knob alone on the line below, across the width (`.knob-row`).
    KnobLine,
    /// The card of the layout shown: its own padding on its four sides and its own gap between
    /// its parts (`.detail`).
    Detail,
    /// The main pane of the card of the layout shown: its parts stand its own gap apart
    /// (`.knobs`).
    Knobs,
    /// A control of the main pane on one line with its title, never shorter than the least
    /// height of a knob (`.knob`).
    Knob,
    /// The line of buttons of the card of the layout shown, under a line that sets it apart
    /// from the main pane (`.detail .actions`).
    Actions,
    /// A titled group that only heads the list it holds, which frames itself (`.cycle`: the
    /// heading over the boxed list): the group draws no frame of its own.
    Headed,
}

impl Look {
    /// Whether the user presses a card of this look as a whole. Every other card only holds
    /// what it shows, however it is named.
    #[must_use]
    pub const fn pressable_card(self) -> bool {
        matches!(self, Self::AreaCard | Self::CatalogCard)
    }
}

impl Look {
    /// Whether a chip, a note or an info line with this look is drawn as a tag or a badge:
    /// words, not a control.
    pub const fn is_tag(self) -> bool {
        matches!(
            self,
            Self::Tag(_) | Self::Here | Self::Effect | Self::NavBadge(_)
        )
    }

    /// Whether the library tints the surface of this look, so a text over it takes that tint
    /// and paints no ground of its own.
    pub const fn tints(self) -> bool {
        matches!(
            self,
            Self::Tag(_)
                | Self::Here
                | Self::Effect
                | Self::Code
                | Self::AddRow
                | Self::Verdict
                | Self::VerdictLines
                | Self::VerdictLine
        )
    }

    /// The colour role the text of a node in this look takes, or `None` for the ink its kind
    /// and level give it. A library maps the role through its table and decides no colour.
    pub const fn ink(self) -> Option<Color> {
        match self {
            Self::BannerDetail | Self::Help | Self::FormHeading | Self::Muted => {
                Some(Color::SecondaryText)
            }
            _ => None,
        }
    }
}

/// How a [`NodeKind::Group`] is framed: a titled list the heading names, or a
/// bare arrangement of its children. [`Tree::new`] declares it on every group, once, with
/// [`GroupFrame::of`]; a library realizes it and never works it out again.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum GroupFrame {
    /// A framed list of rows, named by its title.
    Framed,
    /// Only arranges its children: no frame, no list.
    #[default]
    Bare,
}

impl GroupFrame {
    /// The frame of the group `node`, under a parent of kind `parent` (`None` for a root).
    ///
    /// A group is framed when it has a title of its own and the page, not a list, holds it.
    /// It is bare when its children wrap onto lines (a flow: the title is the heading over
    /// it), when it has no title (a framed list is named by the heading over it), on the HUD
    /// surface, under a list, at the root and when it is [`Look::Headed`].
    pub fn of(node: &TreeNode, parent: Option<NodeKind>) -> Self {
        let titled = node.text.as_ref().is_some_and(|text| !text.is_blank());
        if node.layout.wrap
            || !titled
            || matches!(node.look, Look::Headed | Look::FormHeading)
            || node.id.surface() == Surface::Hud
            || parent.is_none_or(|kind| kind == NodeKind::List)
        {
            Self::Bare
        } else {
            Self::Framed
        }
    }
}

/// The drawn color role of a symbol, independent of the system accent.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SymbolInk {
    Brand,
}
