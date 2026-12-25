// SPDX-License-Identifier: GPL-3.0-or-later
//! The identity card of the About page: version, build and the facts the session states.

use super::*;

pub(super) fn count(number: usize) -> TextArg {
    TextArg::Count(i64::try_from(number).unwrap_or(i64::MAX))
}

/// One stated line: the row names the fact and the node under it says what it is. A value the
/// session gave travels as its own text (`data`), named by `text`; a value the catalog words
/// is `text` alone.
pub(super) fn stated(
    parent: &NodeId,
    key: &'static str,
    label: tessera_i18n::Message,
    text: TextRef,
    data: Option<String>,
) -> TreeNode {
    let row = parent.keyed("row", key);
    let mut value = TreeNode::new(row.child("value"), NodeKind::Info).with_text(text);
    if let Some(data) = data {
        // A value the session reported is the user's own text: they may select it and copy it.
        value = value
            .with_state(NodeState::Text(data))
            .with_selectable(true);
    }
    // The value stays at the end of the label's line in every width.
    TreeNode::new(row, NodeKind::ListRow)
        .with_text(TextRef::new(label))
        .with_layout(LayoutSpec {
            compact: Compact::Keep,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_child(value)
}

/// A fact the session reports as free text: the value, or the catalog's words for one it did
/// not report (a blank would read as a bug).
pub(super) fn fact(
    parent: &NodeId,
    key: &'static str,
    label: tessera_i18n::Message,
    value: &str,
) -> TreeNode {
    if value.is_empty() {
        return stated(
            parent,
            key,
            label,
            TextRef::new(tessera_i18n::ids::UI_ABOUT_UNKNOWN),
            None,
        );
    }
    stated(
        parent,
        key,
        label,
        TextRef::new(label),
        Some(value.to_owned()),
    )
}

/// The version and the license as one line, each word from the catalog so a language places
/// the license name where it wants it.
pub(super) fn version_line(state: &AboutState) -> TextRef {
    TextRef::new(tessera_i18n::ids::UI_ABOUT_VERSION_LINE)
        .arg(
            "label",
            TextArg::Text(TextRef::new(tessera_i18n::ids::UI_LABEL_ABOUT_VERSION)),
        )
        .arg("version", TextArg::Data(state.version().to_owned()))
        .arg(
            "license",
            TextArg::Text(
                TextRef::new(tessera_i18n::ids::UI_LABEL_ABOUT_LICENSE_NAMED)
                    .arg("license", TextArg::Data(state.license().to_owned())),
            ),
        )
}

/// One fact of the environment as the tag under the version (`.tag`), named by what it states and showing the value the session reported. A fact the session did not report says
/// so, under the name of what it is.
pub(super) fn tag(parent: &NodeId, field: AboutField, value: &str) -> TreeNode {
    let chip = TreeNode::new(parent.keyed("chip", field.key()), NodeKind::Info)
        .with_anchor(field.anchor())
        .with_look(Look::Tag(TagTone::Muted));
    let mut chip = if value.is_empty() {
        chip.with_text(TextRef::new(tessera_i18n::ids::UI_ABOUT_UNKNOWN))
            .with_accessible_name(TextRef::new(field.label_id()))
    } else {
        chip.with_text(TextRef::new(field.label_id()))
            .with_state(NodeState::Text(value.to_owned()))
            .with_selectable(true)
    };
    // A tag states a fact and is not pressed.
    chip.role = Role::Label;
    chip
}

/// What the application is at a glance, in the card of every page: the mark beside the name,
/// the version with the license under it and the environment as tags that wrap onto lines,
/// with the button that copies them at the end. The mark and the texts stay side by side in
/// every width; the copy button goes under them once the window turns compact. A library reads
/// the arrangement here and invents none of it.
pub(super) fn identity(bindings: &mut Commands, page: &NodeId, state: &AboutState) -> TreeNode {
    let id = cards::card_id(page, "identity");
    let brand = TextRef::new(tessera_i18n::ids::UI_NAV_BRAND);
    let head_id = id.child("head");
    let texts = head_id.child("text");
    // The tags stand under the version line, at the related-content gap.
    let tags = TreeNode::new(texts.child("chips"), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            gap: Some(Spacing::Symbol),
            lead: Some(Spacing::Related),
            wrap: true,
            give_way: GiveWay::Early,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(
            AboutField::ALL.map(|field| tag(&texts.child("chips"), field, &state.raw_fact(field))),
        );
    let copy = action_button(
        bindings,
        page,
        Action::Copy,
        TextRef::new(tessera_i18n::ids::UI_BUTTON_ABOUT_COPY),
    )
    .with_symbol(Symbol::Copy);
    // The version and the license are one line of the card, which the search names by the
    // version; the license has its own line in its fold below.
    let version = TreeNode::new(texts.keyed("line", "0"), NodeKind::Note)
        .with_text(version_line(state))
        .with_anchor("about.version")
        .with_layout(LayoutSpec {
            // `.about p`: the line of the body, not of a caption.
            text: Some(Text::Body),
            max_width: Some(Measure::ParagraphMaxWidth),
            ..LayoutSpec::of(NodeKind::Note)
        });
    // The application icon leads the row, in the size the core names.
    let mark = TreeNode::new(head_id.child("mark"), NodeKind::Diagram)
        .with_symbol(Symbol::OwnApplication)
        // The name of the application stands beside it.
        .with_decorative(true)
        .with_layout(LayoutSpec {
            size: SizeRule::Metric(Measure::BrandMarkSize),
            ..LayoutSpec::of(NodeKind::Diagram)
        });
    // The name of the application heads its texts as its mark (`.about b`, weight 650).
    let title = TreeNode::new(texts.child("title"), NodeKind::Info)
        .with_text(brand.clone())
        .with_layout(LayoutSpec {
            text: Some(Text::Brand),
            weight: Weight::Heading,
            max_width: Some(Measure::ParagraphMaxWidth),
            ..LayoutSpec::of(NodeKind::Info)
        });
    // `.about b` and `.about p` follow each other with no gap.
    let texts = TreeNode::new(texts, NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: None,
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(title)
        .with_child(version)
        .with_child(tags);
    let head = TreeNode::new(head_id, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Row),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(mark)
        .with_child(texts);
    // The copy control keeps its own width and sits at the start of its line.
    let actions = TreeNode::new(id.child("actions"), NodeKind::Group)
        .with_layout(LayoutSpec {
            align: Align::Start,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(copy);
    // One row: the head and the copy control, centered on each other; one under the other once
    // the window turns compact.
    TreeNode::new(id, NodeKind::Card)
        .with_text(brand)
        // The identity block takes the page's identity padding.
        .with_look(Look::Identity)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Row),
            compact: Compact::Stack,
            flush: true,
            min_height: Some(Measure::IdentityCardMinHeight),
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_children([head, actions])
}

/// The group `key` whose heading stands over more than its card (a button, a hint, a line): a
/// framed group draws every child as a row of its frame, so the heading is the first child of a
/// bare group and the card keeps the frame (`.group>h3`, `.group>.hint` stand outside `.list`).
pub(super) fn headed_section(page: &NodeId, key: &str, title: tessera_i18n::Message) -> TreeNode {
    let id = page.keyed("group", key);
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Heading),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(id.child("heading"), NodeKind::Info)
                .with_text(TextRef::new(title))
                .with_heading(HeadingLevel::Two),
        )
}

/// The card that holds the rows of the group `group`: the drawn card of every group of rows.
pub(super) fn rows_card(group: &NodeId, rows: impl IntoIterator<Item = TreeNode>) -> TreeNode {
    TreeNode::new(group.child("card"), NodeKind::Card)
        .with_layout(LayoutSpec {
            flush: true,
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_children(rows)
}

/// A card whose rows hold it edge to edge, a divider above each but the first: the rows pad
/// themselves, as the grouped rows do.
pub(super) fn ruled_card(group: &NodeId, rows: impl IntoIterator<Item = TreeNode>) -> TreeNode {
    rows_card(
        group,
        rows.into_iter().enumerate().map(|(index, mut row)| {
            row.layout.divider = index > 0;
            row
        }),
    )
    .with_layout(LayoutSpec {
        gap: None,
        pad: None,
        flush: true,
        ..LayoutSpec::of(NodeKind::Card)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reported_fact_is_a_muted_tag_the_user_may_select() {
        let parent = NodeId::root(crate::toolkit::id::Surface::Preferences).child("chips");
        let tag = tag(&parent, AboutField::Interface, "GTK 4");
        assert_eq!(
            (tag.kind, tag.look, tag.role, tag.state, tag.selectable),
            (
                NodeKind::Info,
                Look::Tag(TagTone::Muted),
                Role::Label,
                NodeState::Text("GTK 4".to_owned()),
                true,
            )
        );
    }

    #[test]
    fn an_unreported_fact_is_a_muted_tag_named_by_what_it_is() {
        let parent = NodeId::root(crate::toolkit::id::Surface::Preferences).child("chips");
        let tag = tag(&parent, AboutField::Interface, "");
        assert_eq!(
            (tag.kind, tag.look, tag.role, tag.selectable),
            (
                NodeKind::Info,
                Look::Tag(TagTone::Muted),
                Role::Label,
                false
            )
        );
        assert_eq!(
            tag.accessible_name,
            Some(TextRef::new(AboutField::Interface.label_id()))
        );
    }
}
