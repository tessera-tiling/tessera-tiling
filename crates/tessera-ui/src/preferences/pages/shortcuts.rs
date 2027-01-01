// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts page of the Preferences window: the filter chips, the search entry,
//! one row per command with a recorder, a "More…" menu, the combination that collides and why
//! a combination was refused, the banner about shortcuts not registered and the group of base combinations.
//! Every text is a catalog id with its arguments.
//!
//! The recording itself (the keys in flight) stays in the peer of the [`ShortcutRecorder`]
//! node; the page only says which command it records.
//!
//! [`ShortcutRecorder`]: NodeKind::ShortcutRecorder

use crate::view_model::ShortcutsState;
use tessera_core::actions::{CustomCommand, layout_selection_layout, parse_indexed};

use super::notices::toast;
use crate::preferences::navigation::SectionId;
use crate::preferences::sections::{
    CommandShortcutRow, ShortcutFilter, collision_holder, filter_command_shortcuts,
    shortcut_filter_choices, shown_collisions,
};
use crate::preferences::{
    BASE_GROUP_COUNT, PreferencesModel, ShortcutRegistration, command_message_id, layout_message,
};
use crate::toolkit::component::{
    ChoiceOption, HeadingLevel, Level, Live, Look, NodeKind, NodeState, Symbol, TextArg, TextRef,
    TreeNode,
};
use crate::toolkit::fold::Fold;
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Span, Weight};
use crate::toolkit::names::{Measure, Spacing, Text, Tint};
use tessera_i18n::BASE_KEYS;

mod anchors;
mod state;

pub(crate) use crate::preferences::shortcuts::base_key_text;
pub use crate::preferences::shortcuts::{keycap_titles, keycap_titles_on};
pub use anchors::{
    BASES_ANCHOR, SEARCH_ANCHOR, SHORTCUT_PREFIX, anchor_command, base_key_anchor,
    base_key_anchors, base_key_id, bases_toggle_id, chip_anchor, chip_id, command_anchor,
    filter_key, filter_row_id, is_shortcut_anchor, recorder_id, row_id, search_id,
};
pub use state::ShortcutsPageState;

mod bases;
mod rows;
pub use bases::*;
use rows::*;

/// The Shortcuts page under `content`.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SectionId::Shortcuts.id())
}

pub const HEADER_ACTIONS: [&str; 2] = ["cheat-sheet", "copy-markdown"];

/// The "Cheat sheet" header button under `page`.
pub fn cheat_sheet_id(page: &NodeId) -> NodeId {
    super::shell::page_head_line(page).child(HEADER_ACTIONS[0])
}

/// The inline 1-click "Swap" button beside an internal collision note on `command`.
pub fn swap_button_id(page: &NodeId, command: &str) -> NodeId {
    page.child("list")
        .keyed("row", command)
        .child("internal-collision")
        .child("swap")
}

/// What the list says when no command is left: a card, its title over its hint, both
/// centred.
fn empty(page: &NodeId) -> TreeNode {
    let id = page.child("empty");
    let note = |name: &'static str, text: tessera_i18n::Message, weight: Weight| {
        TreeNode::new(id.child(name), NodeKind::Note)
            .with_text(TextRef::new(text))
            .with_layout(LayoutSpec {
                text: Some(Text::Body),
                text_align: Align::Center,
                text_align_compact: Align::Center,
                weight,
                ..LayoutSpec::of(NodeKind::Note)
            })
    };
    TreeNode::new(id.clone(), NodeKind::Card)
        .with_look(Look::EmptyList)
        .with_layout(LayoutSpec {
            align: Align::Center,
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(note(
            "title",
            tessera_i18n::ids::UI_SHORTCUTS_EMPTY_TITLE,
            Weight::Bold,
        ))
        .with_child(note(
            "hint",
            tessera_i18n::ids::UI_SHORTCUTS_EMPTY_HINT,
            Weight::Regular,
        ))
}

/// The Shortcuts page under `content`. `rows` are the commands the page offers
/// ([`describe_command_shortcuts`]; the tree carries their ids, not their labels). A group
/// the page does not offer (the areas, where the session has none) shows the main commands.
/// The session terms of `model` name the modifier keys on the base combinations.
///
/// [`describe_command_shortcuts`]: crate::preferences::sections::describe_command_shortcuts
pub fn page(
    content: &NodeId,
    model: &PreferencesModel,
    rows: &[CommandShortcutRow],
    state: &ShortcutsState,
) -> TreeNode {
    bound_page(content, model, rows, state, &mut Bindings::default())
}

#[derive(Clone)]
enum Message {
    Sheet,
    Register,
    Copy,
    Filter(ShortcutFilter),
    Search,
    Clear,
    Bases,
    Key(u8, usize),
    Change(String),
    Cancel(String),
    Record(String),
    More(String),
    Swap(String),
}

type Bindings = super::state::Bindings<Message>;

fn bound_page(
    content: &NodeId,
    model: &PreferencesModel,
    rows: &[CommandShortcutRow],
    state: &ShortcutsState,
    bindings: &mut Bindings,
) -> TreeNode {
    let id = page_id(content);
    let filter = if shortcut_filter_choices(rows).contains(&state.filter) {
        state.filter
    } else {
        ShortcutFilter::Primary
    };
    let kept = filter_command_shortcuts(rows, filter, &state.query);
    let searching = !state.query.trim().is_empty();
    let conflicts = shown_collisions(model).len();

    let count = TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_COUNT).arg(
        "count",
        TextArg::Count(i64::try_from(kept.len()).unwrap_or(i64::MAX)),
    );
    let commands = if kept.is_empty() {
        empty(&id)
    } else {
        let list = id.child("list");
        // The rows are one card and touch, a line between them (`.list`, `.sc-row` border-top).
        TreeNode::new(list.clone(), NodeKind::List)
            .with_look(Look::RowList)
            .with_layout(LayoutSpec {
                gap: None,
                flush: true,
                ..LayoutSpec::of(NodeKind::List)
            })
            .with_children(
                kept.into_iter()
                    .map(|index| command_row(bindings, &list, model, &rows[index], rows, state)),
            )
    };
    let unregistered = not_registered(model);
    let facts = shortcut_page_facts();
    let page = TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        // The prototype stacks the banner under the head and over the filter row.
        .with_children(unregistered.then(|| {
            use tessera_i18n::ids::*;
            let (key, lines) = if model.shortcuts.registration == ShortcutRegistration::Disconnected
            {
                (
                    "integration-disconnected",
                    vec![UI_SHORTCUTS_INTEGRATION_DISCONNECTED],
                )
            } else {
                (
                    "not-registered",
                    vec![
                        UI_SHORTCUTS_NOT_REGISTERED_TITLE,
                        UI_SHORTCUTS_NOT_REGISTERED,
                    ],
                )
            };
            let titled = lines.len() > 1;
            let mut band = super::notices::banner(
                &id,
                key,
                Level::Warning,
                lines.into_iter().map(TextRef::new),
                None,
            );
            super::notices::band_shape(&mut band, titled);
            band
        }))
        .with_children((conflicts > 0).then(|| {
            bindings
                .control(
                    id.child("register-again"),
                    NodeKind::Button,
                    Message::Register,
                )
                .with_text(crate::preferences::problems::label("ui-problem-register"))
                .with_read_only()
        }))
        .with_child(filter_row(
            bindings,
            &id,
            rows,
            conflicts,
            (!searching).then_some(filter),
            state,
            facts,
        ))
        .with_child({
            let mut commands = commands;
            commands.layout.lead = Some(Spacing::FilterRow);
            commands
        })
        .with_child(bases(bindings, &id, model, state))
        .with_child(
            TreeNode::new(id.child("count"), NodeKind::Note)
                .with_accessible_name(count)
                .with_layout(LayoutSpec {
                    text: None,
                    ..LayoutSpec::of(NodeKind::Note)
                })
                .with_live(Live::Polite),
        )
        .with_children(state.recording.is_some().then(|| {
            toast(
                &id,
                "recording",
                Level::Info,
                TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_RECORDING_STARTED),
                None,
            )
        }));
    let cheat_sheet = bindings
        .control(cheat_sheet_id(&id), NodeKind::Button, Message::Sheet)
        .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET))
        .with_read_only();
    let copy = bindings
        .control(copy_id(&id), NodeKind::Button, Message::Copy)
        .with_text(TextRef::new(
            tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET_COPY,
        ))
        .with_read_only();
    super::shell::headed(page, SectionId::Shortcuts, model, [cheat_sheet, copy])
}
pub fn copy_id(page: &NodeId) -> NodeId {
    super::shell::page_head_line(page).child(HEADER_ACTIONS[1])
}
