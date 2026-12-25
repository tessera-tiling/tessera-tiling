// SPDX-License-Identifier: GPL-3.0-or-later
//! What a node is: its kind, role, level, live region, text arguments and card position.

use super::*;

/// What a node is. A provider library picks the native component of each kind
/// (`Profile`); it never decides which kinds a surface has.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, strum::EnumIter)]
pub enum NodeKind {
    Window,
    Header,
    Footer,
    Sidebar,
    NavItem,
    Search,
    Page,
    Group,
    /// A header (title, [`TreeNode::summary`] and a disclosure arrow) over a body that shows
    /// or hides: the children are the body. [`NodeState::Checked`] says whether it is open;
    /// the core owns that value ([`FoldState`](super::super::fold::FoldState)), a press on the
    /// header is the one event it sends, and the realizer gives no peer to the body while it is closed.
    Fold,
    Card,
    List,
    ListRow,
    Chip,
    Diagram,
    Preview,
    Switch,
    /// A pick among options. A choice is a leaf: [`TreeNode::options`] lists its options and
    /// [`TreeNode::selected`] names the one chosen, so a peer needs no child to know them.
    Choice,
    /// One option of a few, all shown at once.
    Radio,
    Entry,
    Number,
    /// A colour: a native picker button that shows the chosen colour. Its [`NodeState::Text`] is
    /// the colour as `#rrggbb`; choosing one sends that text back.
    Color,
    Button,
    /// A button that shows its own fixed text and opens a menu of actions: no option is
    /// chosen, [`TreeNode::options`] lists the actions, and it is as wide as its own text.
    MenuButton,
    Link,
    Note,
    FieldButton,
    Feedback,
    /// A read-only fact: its text names the value shown with it.
    Info,
    Banner,
    Table,
    Dialog,
    Question,
    Sheet,
    Toast,
    SecondarySurface,
    Hud,
    TrayMenu,
    MenuItem,
    Notification,
    /// Controls with a transient state of their own, which lives in the peer.
    ShortcutRecorder,
    AreaBoard,
    SearchPopup,
    TextField,
    /// A decorative line between rows: no text, never focused, never announced as a control.
    Separator,
}

/// The accessibility role of a node; AT-SPI, AX and UIA all read it from the same node.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Role {
    Window,
    Region,
    Navigation,
    NavigationItem,
    Search,
    Group,
    List,
    ListItem,
    Switch,
    ComboBox,
    RadioButton,
    TextField,
    SpinButton,
    Button,
    Link,
    Label,
    Image,
    Status,
    Alert,
    Table,
    Dialog,
    Menu,
    MenuItem,
    Separator,
}

/// What a node reports. A provider reads it to draw a failure apart from information, and a
/// success or a warning apart from both; it is not an accessibility [`Role`], which says what
/// the node is, not how it looks. The order is from good news to bad.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Level {
    #[default]
    Info,
    /// What was asked is in place.
    Success,
    /// Something that was in place no longer is.
    Warning,
    Failure,
}

/// How a screen reader is told that the text of a live node changed: a polite status waits
/// until the reader is done speaking, an assertive alert interrupts it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Live {
    /// A status: told when the reader is free.
    Polite,
    /// An alert: told at once.
    Assertive,
}

impl NodeKind {
    /// The role a node of this kind has unless its builder sets another.
    pub const fn role(self) -> Role {
        match self {
            Self::Window | Self::SecondarySurface => Role::Window,
            Self::Header | Self::Footer | Self::Page => Role::Region,
            Self::Sidebar => Role::Navigation,
            Self::NavItem => Role::NavigationItem,
            Self::Search => Role::Search,
            Self::Group | Self::Card | Self::AreaBoard | Self::Fold => Role::Group,
            Self::List | Self::SearchPopup => Role::List,
            Self::ListRow => Role::ListItem,
            Self::Chip
            | Self::Button
            | Self::FieldButton
            | Self::MenuButton
            | Self::ShortcutRecorder => Role::Button,
            Self::Diagram | Self::Preview => Role::Image,
            Self::Switch => Role::Switch,
            Self::Choice => Role::ComboBox,
            Self::Radio => Role::RadioButton,
            Self::Entry | Self::TextField => Role::TextField,
            Self::Number => Role::SpinButton,
            Self::Color => Role::Button,
            Self::Link => Role::Link,
            Self::Note | Self::Info => Role::Label,
            Self::Feedback | Self::Toast | Self::Hud => Role::Status,
            Self::Banner | Self::Notification => Role::Alert,
            Self::Table => Role::Table,
            Self::Dialog | Self::Question | Self::Sheet => Role::Dialog,
            Self::TrayMenu => Role::Menu,
            Self::MenuItem => Role::MenuItem,
            Self::Separator => Role::Separator,
        }
    }

    /// Whether a node of this kind shows its text as a label on one line: the label of a
    /// button or a tab is never wrapped, so a library that realizes it narrower than its text
    /// truncates or wraps it. A field shows a value, not its text, and scrolls it; prose,
    /// titles and containers take as many lines as their room asks.
    pub const fn single_line(self) -> bool {
        match self {
            Self::NavItem
            | Self::Chip
            | Self::Button
            | Self::FieldButton
            | Self::MenuButton
            | Self::MenuItem => true,
            Self::Search
            | Self::ShortcutRecorder
            | Self::Choice
            | Self::Entry
            | Self::TextField
            | Self::Number
            | Self::Window
            | Self::SecondarySurface
            | Self::Header
            | Self::Footer
            | Self::Page
            | Self::Sidebar
            | Self::Group
            | Self::Card
            | Self::AreaBoard
            | Self::Fold
            | Self::List
            | Self::SearchPopup
            | Self::ListRow
            | Self::Diagram
            | Self::Preview
            | Self::Switch
            | Self::Radio
            | Self::Color
            | Self::Link
            | Self::Note
            | Self::Info
            | Self::Feedback
            | Self::Toast
            | Self::Hud
            | Self::Banner
            | Self::Notification
            | Self::Table
            | Self::Dialog
            | Self::Question
            | Self::Sheet
            | Self::TrayMenu
            | Self::Separator => false,
        }
    }

    /// Whether a control of this kind takes keyboard focus directly. A container passes the focus
    /// to its first control that does; a disabled first control ends the search
    /// ([`TreeNode::focus_target`](super::TreeNode::focus_target)).
    pub(super) const fn takes_focus(self) -> bool {
        match self {
            Self::Search
            | Self::NavItem
            | Self::Switch
            | Self::Choice
            | Self::Radio
            | Self::Entry
            | Self::TextField
            | Self::Number
            | Self::Color
            | Self::Button
            | Self::Chip
            | Self::FieldButton
            | Self::MenuButton
            | Self::Link
            | Self::ShortcutRecorder
            | Self::Fold
            | Self::MenuItem => true,
            Self::Window
            | Self::Header
            | Self::Footer
            | Self::Sidebar
            | Self::Page
            | Self::Group
            | Self::Card
            | Self::List
            | Self::ListRow
            | Self::Diagram
            | Self::Preview
            | Self::Note
            | Self::Feedback
            | Self::Info
            | Self::Notification
            | Self::Banner
            | Self::Table
            | Self::Dialog
            | Self::Question
            | Self::Sheet
            | Self::Toast
            | Self::SecondarySurface
            | Self::Hud
            | Self::TrayMenu
            | Self::AreaBoard
            | Self::SearchPopup
            | Self::Separator => false,
        }
    }
}

/// An argument of a catalog message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TextArg {
    Count(i64),
    /// Another catalog message, resolved before it fills the argument.
    Text(TextRef),
    /// A value of the user's own data (an application name, a rule's title), not copy.
    Data(String),
    /// An accelerator the text names as a person reads it (`Ctrl+Alt+T`), whatever the
    /// platform spells the modifiers. A peer that draws key caps uses `ResolvedNode::accelerator`
    /// instead and never this.
    Shortcut(String),
    /// Composed lines of a container's own text: one catalog message per line, joined
    /// with a newline. The container publishes them where one accessible name covers
    /// several drawn children.
    Lines(Vec<TextRef>),
}

/// Where a row sits in the card that holds it, the rule every provider draws a card by.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CardPosition {
    /// The card's only row.
    Only,
    /// The first of several rows.
    First,
    /// Between two others.
    Middle,
    /// The last of several rows.
    Last,
}

impl CardPosition {
    /// Where `row` sits among `children`, the children of the card that holds it; `None` when
    /// `row` is not one of them, so a row no card holds draws no card part.
    pub fn of(children: &[NodeId], row: &NodeId) -> Option<Self> {
        let place = children.iter().position(|child| child == row)?;
        Some(match (place, children.len()) {
            (0, 1) => Self::Only,
            (0, _) => Self::First,
            (place, len) if place + 1 == len => Self::Last,
            _ => Self::Middle,
        })
    }

    /// The name of the position, what a provider's view reads.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Only => "only",
            Self::First => "first",
            Self::Middle => "middle",
            Self::Last => "last",
        }
    }
}
