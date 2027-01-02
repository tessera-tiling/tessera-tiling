// SPDX-License-Identifier: GPL-3.0-or-later
//! The generic rows of a Preferences page: one [`NodeKind::Group`] per run of
//! controls that share a [`ControlGroup`], then one [`NodeKind::ListRow`] per control, with
//! the control node its [`ControlKind`] asks for, in the order of the page. A note has no row.
//!
//! A [`ControlKind::Radio`] is a column of radios up to [`Profile::FEW_OPTIONS`] options and
//! one [`NodeKind::Choice`] past them: the library names the threshold, the rule lives here. A
//! [`ControlKind::Choice`] with options is always one pop-up, however few. The pop-up
//! carries the help line of the option the control shows.
//!
//! The tree holds structure, catalog ids and the model's state: whether each control is
//! enabled and its value (switch on or off, number with its range and step, entry text, option
//! chosen, radio checked), so a new value is an update of that one node. The spacing between
//! the radios of one control is [`Spacing::OptionColumn`], and a radio and its help
//! line read as one ([`Spacing::Caption`], the help inset under the label); no size, colour or
//! text style is declared here. The title of a radio column is the first line of its group, as
//! the legend is the first line of its fieldset: the gap of the group separates the
//! title from the first option, and the row carries the title no more.

use crate::preferences::edit::{ControlId, RowBody, row_body};
use crate::preferences::shortcuts::KEY_JOIN;
use crate::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, NumberState, TextArg, TextRef, TreeNode,
};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Weight};
use crate::toolkit::names::{Color, Measure, Spacing, Text};
use crate::toolkit::profile::Profile;

mod editor;
mod stacking;
use crate::view_model::{
    ControlKind, PreferencesPage, SectionControlDescriptor, drawn_by_page, is_header_control,
};
use editor::{control_node, radios_column};
pub use stacking::stack_form_rows;

/// Why a page has no rows. `Display` is the catalog id; the window shows [`RowsError::text`].
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum RowsError {
    /// The control has no catalog title and no text of its own to title it with.
    #[error("error-ui-page-control-untitled")]
    Untitled { id: String },
    /// A contributed section whose extension handed the window no page for it.
    #[error("error-command-unavailable")]
    Uncontributed { section: &'static str },
}

impl RowsError {
    /// The error in the localizer's locale.
    #[must_use]
    pub fn text(&self, localizer: &tessera_i18n::Localizer) -> String {
        match self {
            Self::Untitled { id } => localizer.text_with_pairs(
                tessera_i18n::ids::ERROR_UI_PAGE_CONTROL_UNTITLED.as_str(),
                &[("control", id.clone())],
            ),
            Self::Uncontributed { .. } => {
                localizer.text(tessera_i18n::ids::ERROR_COMMAND_UNAVAILABLE.as_str())
            }
        }
    }
}

pub fn rows<P: Profile>(
    parent: &NodeId,
    page: &PreferencesPage,
) -> Result<Vec<TreeNode>, RowsError> {
    rows_within(parent, page, P::FEW_OPTIONS)
}

/// The rows of `page` under `parent`, a radio control of up to `few` options drawn as a column
/// of radios: what [`rows`] builds for a profile, for a page opened without one.
///
/// # Errors
///
/// [`RowsError::Untitled`] when a control has no catalog title and a blank label.
pub fn rows_within(
    parent: &NodeId,
    page: &PreferencesPage,
    few: usize,
) -> Result<Vec<TreeNode>, RowsError> {
    let controls: Vec<&SectionControlDescriptor> = page
        .controls
        .iter()
        .filter(|control| !drawn_by_page(&control.id) && !is_header_control(&control.id))
        .collect();
    let mut nodes = Vec::new();
    for run in
        controls.chunk_by(|a, b| a.group.as_ref().map(|g| g.id) == b.group.as_ref().map(|g| g.id))
    {
        let entries = run
            .iter()
            .map(|control| entry(parent, control, few))
            .collect::<Result<Vec<_>, _>>()?;
        match run[0].group.as_ref() {
            Some(group) => {
                let id = holder(parent, run[0]);
                nodes.push(
                    TreeNode::new(id.clone(), NodeKind::Group)
                        .with_text(TextRef::new(group.id))
                        .with_heading(HeadingLevel::Two)
                        .with_child(card(id, entries)),
                );
            }
            None => nodes.extend(entries),
        }
    }
    Ok(nodes)
}

/// The card that holds the rows of a group: the drawn card every library shows around them
///, with the tokens of [`DrawnValues`](crate::toolkit::drawn::DrawnValues).
fn card(group: NodeId, rows: Vec<TreeNode>) -> TreeNode {
    card_at(group.child("card"), rows)
}

/// The card `id` of `rows`: the card keeps no padding and no gap, and each row pads itself
/// ([`Look::FormRow`]), so the line between two rows spans the card (`.row + .row`).
pub fn card_at(id: NodeId, rows: Vec<TreeNode>) -> TreeNode {
    TreeNode::new(id, NodeKind::Card)
        .with_layout(LayoutSpec {
            pad: None,
            gap: None,
            flush: true,
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_children(set_apart(rows))
}

/// A group of settings a page builds itself (`group(title, rows)`): the group `id`, headed by
/// `title` when it has one, holding the card of `rows` (`id/card`).
pub fn group_card(id: NodeId, title: Option<TextRef>, rows: Vec<TreeNode>) -> TreeNode {
    let card = card_at(id.child("card"), rows);
    let group = TreeNode::new(id, NodeKind::Group);
    match title {
        Some(title) => group.with_text(title).with_heading(HeadingLevel::Two),
        None => group,
    }
    .with_child(card)
}

/// Whether `card` is a form (`.list.form`): a card of settings rows ([`card_at`]) that each open
/// with their words. A design with form columns lines the words and the controls up in them. A
/// list on a card ([`Look::RowList`], [`Look::Boxed`]) is none, nor are rows that open with a
/// picture.
#[must_use]
pub fn is_form_list(card: &TreeNode) -> bool {
    is_settings_card(card)
        && !card.children.is_empty()
        && card.children.iter().all(|row| {
            row.children
                .first()
                .is_none_or(|first| first.kind != NodeKind::Diagram)
        })
}

/// Whether `card` is a plain card of settings rows ([`card_at`]).
fn is_settings_card(card: &TreeNode) -> bool {
    card.kind == NodeKind::Card
        && card.look == Look::Plain
        && card.children.iter().all(|row| row.look == Look::FormRow)
}

/// The layout of a row of settings (`.row`): in the narrow window its controls stay at its end
/// and its text wraps beside them. Only a row that holds a pop-up or a slider stacks, since it
/// asks for the whole line (`.row:has(.sel)`, `.row:has(input[type=range])`).
pub const LINE_ROW: LayoutSpec = LayoutSpec {
    compact: Compact::Keep,
    ..LayoutSpec::of(NodeKind::ListRow)
};

/// A row of a card a page builds itself (`.row`): the column of `copy` that fills the row,
/// then the `controls` at its end. The nodes of `copy` are children of `id/copy`.
pub fn form_row(
    id: NodeId,
    copy: impl IntoIterator<Item = TreeNode>,
    controls: impl IntoIterator<Item = TreeNode>,
) -> TreeNode {
    let column = TreeNode::new(id.child("copy"), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::RowDescription),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(copy);
    TreeNode::new(id, NodeKind::ListRow)
        .with_look(Look::FormRow)
        .with_layout(LINE_ROW)
        .with_child(column)
        .with_children(one_cluster(controls))
}

/// A row that asks for one entry (`.pro-activation`), the same at every width: its `title`, the
/// line `id/copy/controls` with the `field` as wide as the `button` beside it allows, and the
/// `lines` that say more. The button goes under the field where the two do not fit.
pub fn entry_row(
    id: NodeId,
    mut title: TreeNode,
    mut field: TreeNode,
    button: TreeNode,
    lines: impl IntoIterator<Item = TreeNode>,
) -> TreeNode {
    title.layout.weight = Weight::Heading;
    field.layout.size = SizeRule::Fill;
    field.layout.min_width = Some(Measure::EntryMinWidth);
    let line = TreeNode::new(id.child("copy").child("controls"), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::OptionColumn),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children([field, button]);
    let mut row = form_row(id, [title, line].into_iter().chain(lines), []);
    // A row across takes the columns of a form.
    row.layout.axis = Axis::Vertical;
    row.layout.align = Align::Stretch;
    row.children[0].layout.gap = Some(Spacing::OptionColumn);
    row
}

/// The layout of a line of key caps (`.keys`): the keys stand the key cap gap apart.
pub const KEY_CAPS: LayoutSpec = LayoutSpec {
    axis: Axis::Horizontal,
    align: Align::Center,
    gap: Some(Spacing::Keycap),
    ..LayoutSpec::of(NodeKind::Group)
};

/// The keys of a combination under `id`, each as its key cap, joined by the sign of a
/// combination, as the shortcuts write them. They stand in a group of [`KEY_CAPS`].
pub fn key_caps(id: &NodeId, keys: impl IntoIterator<Item = TextRef>) -> Vec<TreeNode> {
    let part = |name, index: usize, text| {
        TreeNode::new(id.keyed(name, index.to_string()), NodeKind::Info).with_text(text)
    };
    let mut caps = Vec::new();
    for (index, key) in keys.into_iter().enumerate() {
        if index > 0 {
            caps.push(part("join", index, TextRef::verbatim(KEY_JOIN)));
        }
        caps.push(part("key", index, key).with_look(Look::Keycap));
    }
    caps
}

/// The controls of a row as one cluster (`.ctl { gap: 8px }`): the row gap parts the text from
/// the first, the gap of a column of options, as wide, parts each from the one before it.
pub(super) fn one_cluster(
    controls: impl IntoIterator<Item = TreeNode>,
) -> impl Iterator<Item = TreeNode> {
    controls
        .into_iter()
        .enumerate()
        .map(|(index, mut control)| {
            if index > 0 && control.layout.lead.is_none() {
                control.layout.lead = Some(Spacing::OptionColumn);
            }
            control
        })
}

/// The help line of a row (`.row .help`), `id` under the copy of the row.
pub fn row_help(id: NodeId, text: TextRef) -> TreeNode {
    TreeNode::new(id, NodeKind::Note)
        .with_text(text)
        .with_look(Look::Help)
        .with_layout(LayoutSpec {
            wrap_at: Some(Measure::RowDescriptionChars),
            ..LayoutSpec::of(NodeKind::Note)
        })
}

/// The line `id` that says why a button that steps `number` is off: the limit the number is at.
/// `None` between the limits.
pub(super) fn limit_line(id: NodeId, number: &NumberState) -> Option<TreeNode> {
    let (message, limit) = if number.value <= number.low {
        (tessera_i18n::ids::UI_LIMIT_MINIMUM, number.low)
    } else if number.value >= number.high {
        (tessera_i18n::ids::UI_LIMIT_MAXIMUM, number.high)
    } else {
        return None;
    };
    let text = TextRef::new(message).arg("value", TextArg::Count(i64::from(limit)));
    Some(row_help(id, text))
}

/// `rows` as the rows of a card of settings: each pads itself and has a line above it when
/// it is not the first.
pub(super) fn set_apart(rows: Vec<TreeNode>) -> Vec<TreeNode> {
    rows.into_iter()
        .enumerate()
        .map(|(index, mut row)| {
            // A boxed row keeps its card (see [`row_look`]), a row to read its own padding.
            if !matches!(row.look, Look::Boxed | Look::ReadRow) {
                row.look = Look::FormRow;
            }
            row.layout.divider = index > 0;
            row
        })
        .collect()
}

/// The node of [`rows`] under `parent` that holds the row of `control`: its group, or
/// `parent` itself.
fn holder(parent: &NodeId, control: &SectionControlDescriptor) -> NodeId {
    control.group.as_ref().map_or_else(
        || parent.clone(),
        |group| parent.keyed("group", group.id.as_str()),
    )
}

/// The node of [`rows`] under `parent` that the entry of `control` (a row or a note) is a
/// child of: the card of its group, or `parent` itself.
fn container(parent: &NodeId, control: &SectionControlDescriptor) -> NodeId {
    match &control.group {
        Some(group) => parent.keyed("group", group.id.as_str()).child("card"),
        None => parent.clone(),
    }
}

/// The look the row anchored at `anchor` declares: a row whose body is boxed
/// ([`row_body`]) is drawn as one card; `None` leaves the look to the row's place.
pub fn row_look(anchor: &str) -> Option<Look> {
    (row_body(anchor) == RowBody::Boxed).then_some(Look::Boxed)
}

/// The id of the row of `control` in the [`rows`] declared under `parent`: the row of a group
/// sits in the card of the group.
pub fn row_id(parent: &NodeId, control: &SectionControlDescriptor) -> NodeId {
    container(parent, control).keyed("row", &control.id)
}

/// The id of the node that edits `control` in the [`rows`] declared under `parent`.
pub fn control_id(parent: &NodeId, control: &SectionControlDescriptor) -> NodeId {
    row_id(parent, control).child("control")
}

/// The id of the pop-up of `control` when [`rows`] under `parent` declares one with help.
pub fn popup_id(parent: &NodeId, control: &SectionControlDescriptor) -> NodeId {
    control_id(parent, control).child("popup")
}

/// Whether `id` is a pop-up [`popup_id`] names: the choice a row's control group holds beside
/// its help line, which a library draws as the row itself.
pub fn is_popup_id(id: &NodeId) -> bool {
    id.name() == Some("popup") && id.key("row").is_some()
}

/// The id of the help line under the pop-up of `control` in the [`rows`] under `parent`;
/// the node is there only while the option the pop-up shows has help.
pub fn popup_help_id(parent: &NodeId, control: &SectionControlDescriptor) -> NodeId {
    control_id(parent, control).child("help")
}

/// The refusal line under the row `row`: why the last input of its control was refused, a
/// [`Level::Failure`] whose text is the catalog id of the reason. It exists only while the
/// refusal stands. A library draws it under its row, or shows it in its window's footer
/// instead; never both.
pub fn refusal(row: &NodeId, reason: TextRef) -> TreeNode {
    TreeNode::new(row.child("error"), NodeKind::Feedback)
        .with_level(Level::Failure)
        .with_live(Live::Assertive)
        .with_text(reason)
}

/// The title of `control`: its catalog entry, or else its own text (a workspace name, a
/// command name; a note's text names what happened), which is already in the session's
/// language and is shown as it is.
fn title(control: &SectionControlDescriptor) -> Result<TextRef, RowsError> {
    match control.label_text() {
        Some(title) => Ok(title),
        None if control.label.trim().is_empty() => Err(RowsError::Untitled {
            id: control.id.clone(),
        }),
        None => Ok(TextRef::verbatim(control.label.clone())),
    }
}

fn entry(
    parent: &NodeId,
    control: &SectionControlDescriptor,
    few: usize,
) -> Result<TreeNode, RowsError> {
    if control.kind == ControlKind::Note {
        let title = title(control)?;
        let note = container(parent, control).keyed("note", &control.id);
        let detail = control
            .description_text()
            .map(|text| TreeNode::new(note.child("description"), NodeKind::Note).with_text(text));
        return Ok(TreeNode::new(note, NodeKind::Note)
            .with_text(title)
            .with_children(detail));
    }
    row_within(&row_id(parent, control), control, few)
}

/// The row of `control` at `row`: a page that sets some rows apart (the four sides of the
/// screen edges, two to a line) declares them under a group of its own and names where.
/// A note has no row.
///
/// # Errors
///
/// [`RowsError::Untitled`] when `control` has no catalog title and a blank label.
pub fn row_at<P: Profile>(
    row: &NodeId,
    control: &SectionControlDescriptor,
) -> Result<TreeNode, RowsError> {
    row_within(row, control, P::FEW_OPTIONS)
}

fn row_within(
    row: &NodeId,
    control: &SectionControlDescriptor,
    few: usize,
) -> Result<TreeNode, RowsError> {
    let title = title(control)?;
    // While the control is off the line says why, in place of what the control does when it is on.
    let reason = control.disabled_reason.clone().filter(|_| !control.enabled);
    let mut description = reason.or_else(|| control.description_text()).map(|text| {
        let parent = if radios_column(control, few) {
            row.child("control")
        } else {
            row.clone()
        };
        row_help(parent.child("description"), text)
    });
    let described = description.as_ref().map(|note| note.id.clone());
    let diagram = control.diagram.map(|diagram| {
        // The picture is the wide form's: the compact form leaves it out.
        TreeNode::new(row.child("diagram"), NodeKind::Diagram)
            .with_text(TextRef::new(diagram.description_id()))
            .with_diagram(diagram.geometry())
            .with_layout(LayoutSpec {
                compact: Compact::Hide,
                before_title: true,
                ..LayoutSpec::of(NodeKind::Diagram)
            })
    });
    let unit = control.unit_message.map(|id| {
        TreeNode::new(row.child("unit"), NodeKind::Info)
            .with_text(TextRef::new(id))
            .with_layout(LayoutSpec {
                keeps_with_previous: true,
                // `.unit`: the unit is a caption, in the muted ink.
                text: Some(Text::Caption),
                ink: Some(Color::SecondaryText),
                ..LayoutSpec::of(NodeKind::Info)
            })
    });
    // A text entry shows its unit on the title's line, as the note under the title: the
    // entry is described by exactly that note, the one a reader meets beside the title.
    let described = if control.kind == ControlKind::TextEntry && unit.is_some() {
        unit.as_ref().map(|unit| unit.id.clone())
    } else {
        described
    };
    let layout = if stacked(control) {
        // The channel row stacks its radios and its sample: the help of a radio has the
        // whole width of the page and wraps nowhere.
        LayoutSpec {
            axis: Axis::Vertical,
            align: Align::Stretch,
            gap: Some(Spacing::Stacked),
            ..LayoutSpec::of(NodeKind::ListRow)
        }
    } else if control.kind == ControlKind::Slider {
        // The knob and the box ask more than the room beside the title in a narrow wide
        // window: they go on the next line, under the title.
        LayoutSpec {
            wrap: true,
            ..LayoutSpec::of(NodeKind::ListRow)
        }
    } else if matches!(
        control.kind,
        ControlKind::Toggle | ControlKind::Action | ControlKind::Color | ControlKind::TextEntry
    ) {
        LINE_ROW
    } else {
        LayoutSpec::of(NodeKind::ListRow)
    };
    let mut editor = control_node(row, control, title.clone(), few)
        .with_anchor(control.id.clone())
        .with_described_by(described);
    if radios_column(control, few)
        && let Some(description) = description.take()
    {
        editor.children.insert(1, description);
    }
    let mut row = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_layout(layout)
        .with_children(description)
        .with_children(diagram)
        .with_children(one_cluster(std::iter::once(editor).chain(unit)));
    if let Some(look) = row_look(&control.id) {
        row.look = look;
    }
    // The column of radios carries the title inside its group, as the fieldset
    // carries its legend; every other row shows the title itself.
    Ok(if radios_column(control, few) {
        row
    } else {
        row.with_text(title)
    })
}

/// The rows that stack their content: the channel row of the notices, whose radios and
/// sample sit under its title, and the rows of the AI agents page whose radios and tools sit
/// under theirs. The row declares it; no pass over the tree rewrites it.
fn stacked(control: &SectionControlDescriptor) -> bool {
    [
        ControlId::NotificationStyle,
        ControlId::McpMode,
        ControlId::McpToolsScope,
    ]
    .iter()
    .any(|stacking| control.id == stacking.id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_i18n::Localizer;

    #[test]
    fn an_untitled_control_is_named_by_its_message_id_and_shown_in_the_window_language() {
        let error = RowsError::Untitled {
            id: "layouts.min-width".to_owned(),
        };

        assert_eq!(error.to_string(), "error-ui-page-control-untitled");
        let english = error.text(&Localizer::with_locale("en"));
        let german = error.text(&Localizer::with_locale("de"));
        assert!(english.contains("layouts.min-width"), "{english}");
        assert_ne!(english, error.to_string());
        assert_ne!(english, german, "the text follows the locale");
    }

    /// `.copy>p { margin-top: 2px }`: the help line does not touch its title.
    #[test]
    fn the_help_line_of_a_form_row_stands_apart_from_its_title() {
        let id = NodeId::root(crate::toolkit::id::Surface::Preferences).child("row");
        let row = form_row(id, [], []);
        assert_eq!(row.children[0].layout.gap, Some(Spacing::RowDescription));
    }
    #[test]
    fn ordinary_form_row_keeps_default_copy_layout_hints() {
        let id = NodeId::root(crate::toolkit::id::Surface::Preferences).child("row");
        let row = form_row(id, [], []);
        let copy = &row.children[0].layout;
        assert_eq!(copy.give_way, crate::toolkit::layout::GiveWay::Late);
        assert_eq!(copy.size, SizeRule::Fill);
        assert_eq!(copy.gap, Some(Spacing::RowDescription));
    }

    /// A list on a card and rows that open with a picture have no form columns.
    #[test]
    fn only_a_plain_card_of_settings_rows_is_a_form() {
        let id = NodeId::root(crate::toolkit::id::Surface::Preferences).child("card");
        let row = || form_row(id.child("row"), [], []);
        let card = |row| card_at(id.clone(), vec![row]);
        assert!(is_form_list(&card(row())));
        for look in [Look::RowList, Look::Boxed] {
            assert!(!is_form_list(&card(row()).with_look(look)), "{look:?}");
        }
        let mut pictured = row();
        let picture = TreeNode::new(id.child("glyph"), NodeKind::Diagram);
        pictured.children.insert(0, picture);
        assert!(!is_form_list(&card(pictured)));
        assert!(!is_form_list(&card_at(id.clone(), Vec::new())));
    }

    /// `.ctl { gap: 8px }` on every system, where the related gap is wider on some.
    #[test]
    fn the_controls_of_a_row_stand_the_control_gap_apart() {
        let id = NodeId::root(crate::toolkit::id::Surface::Preferences).child("row");
        let button = |name| TreeNode::new(id.child(name), NodeKind::Button);
        let leads: Vec<_> = one_cluster([button("one"), button("two")])
            .map(|control| control.layout.lead)
            .collect();
        assert_eq!(leads, [None, Some(Spacing::OptionColumn)]);
    }
}
