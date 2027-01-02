// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of rules and its empty state.

use super::*;

/// What one list of the page says besides its rows.
#[derive(Clone, Copy)]
pub(super) enum ListingKind {
    Areas,
    Exceptions,
}

impl ListingKind {
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Areas => "areas",
            Self::Exceptions => "exceptions",
        }
    }
}

/// One list page says besides rows.
pub(super) struct Listing {
    pub(super) kind: ListingKind,
    /// Search anchor list answers to.
    pub(super) anchor: &'static str,
    pub(super) title: tessera_i18n::Message,
    /// First sentence under title.
    pub(super) hint: tessera_i18n::Message,
    /// Sentence follows it on same paragraph.
    pub(super) more: TextRef,
    /// Title and hint list while no row.
    pub(super) empty: (tessera_i18n::Message, tessera_i18n::Message),
    /// Button empty list, one.
    pub(super) action: Option<tessera_i18n::Message>,
}

/// What an empty list says: a title and a hint, and the button that starts the first rule when
/// the list has one.
pub(super) fn empty_list(bindings: &mut Commands, id: NodeId, listing: &Listing) -> TreeNode {
    let action = listing.action.map(|text| {
        command(
            bindings,
            Message::New,
            id.child("action"),
            NodeKind::Button,
            text,
        )
        .with_layout(LayoutSpec {
            lead: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Button)
        })
    });
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_look(Look::EmptyList)
        .with_layout(LayoutSpec {
            align: Align::Center,
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            node(id.child("title"), NodeKind::Info, listing.empty.0).with_layout(LayoutSpec {
                weight: Weight::Bold,
                ..LayoutSpec::of(NodeKind::Info)
            }),
        )
        .with_child(node(id.child("hint"), NodeKind::Note, listing.empty.1))
        .with_children(action)
}

/// One list of the page: its title and hint, then its rows, or what an empty list says.
pub(super) fn list(
    bindings: &mut Commands,
    state: &RulesState,
    parent: &NodeId,
    listing: Listing,
    rows: &[RuleRow],
) -> TreeNode {
    let id = parent.child(listing.kind.key());
    let list = id.child("list");
    let hint = id.child("hint");
    let orderable = matches!(listing.kind, ListingKind::Areas);
    // The rows are the lines of one card: the list stands in a card of its own.
    // Several title conditions can share a source. Keep their distinct snapshot positions.
    let snapshot = state.rows();
    let positions = snapshot.iter().enumerate().filter_map(|(index, row)| {
        (matches!(row.source, RuleSource::Assignment { .. }) == orderable).then_some(index)
    });
    let body =
        TreeNode::new(list.clone(), NodeKind::List)
            .with_look(if rows.is_empty() {
                Look::Carded
            } else {
                Look::RowList
            })
            // The card is named by the heading over it (`.list` `aria-labelledby`).
            .with_accessible_name(TextRef::new(listing.title))
            .with_layout(LayoutSpec {
                flush: true,
                gap: Some(Spacing::ListRowGap),
                ..LayoutSpec::of(NodeKind::List)
            })
            .with_anchor(listing.anchor)
            .with_reorderable(orderable && !rows.is_empty())
            .with_children(positions.enumerate().map(|(place, index)| {
                rule_row(bindings, state, &list, rows, place, orderable, index)
            }))
            .with_children(
                rows.is_empty()
                    .then(|| empty_list(bindings, list.child("empty"), &listing)),
            );
    // The title and its hint stand over the card, outside its frame (`.group>h3`,
    // `.group>.hint`): a hint inside the framed group would be drawn as one of its rows.
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(id.child("heading"), NodeKind::Info)
                .with_text(TextRef::new(listing.title))
                .with_heading(HeadingLevel::Two),
        )
        .with_child(if matches!(listing.kind, ListingKind::Exceptions) {
            TreeNode::new(hint.clone(), NodeKind::Note).with_text(listing.more)
        } else {
            flow(hint.clone(), Spacing::Tight)
                .with_child(node(hint.child("sentence"), NodeKind::Note, listing.hint))
                .with_child(
                    TreeNode::new(hint.child("more"), NodeKind::Note)
                        .with_text(listing.more)
                        // It continues the sentence before it, in that sentence's last line.
                        .with_layout(LayoutSpec {
                            inline_run: true,
                            ..LayoutSpec::of(NodeKind::Note)
                        }),
                )
        })
        .with_child(body)
}
