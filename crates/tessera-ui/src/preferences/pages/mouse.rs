// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Mouse" page of the Preferences window: each option says what happens, and
//! the picture beside the row says it too ([`previews::row_diagram`], through [`rows`]).
//!
//! The page is its rows and the controls that make them: the descriptors of
//! the shared Mouse list, one per option, and the line the page adds — the warning of a
//! system whose own tiling fights Tessera's. It holds no
//! state of its own and draws nothing the rows do not already carry.

use tessera_i18n::BASE_KEYS;

use super::rows::{RowsError, rows, set_apart};
use super::shortcuts::base_key_text;
use crate::preferences::PreferencesModel;
use crate::preferences::navigation::SectionId;
use crate::preferences::shortcuts::KEY_JOIN;
use crate::toolkit::component::{Level, Look, NodeKind, Symbol, TextRef, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule};
use crate::toolkit::names::{Spacing, Text};
use crate::toolkit::profile::Profile;
use crate::view_model::PreferencesPage;

/// The id of the page under `content`; every node of the page hangs from it.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SectionId::Mouse.id())
}

/// The page, a group under `content`: the rows of the mouse controls in page order, each with
/// the picture of what it does beside it.
pub fn page<P: Profile>(
    content: &NodeId,
    page: &PreferencesPage,
    model: &PreferencesModel,
) -> Result<TreeNode, RowsError> {
    let id = page_id(content);
    let mut groups = rows::<P>(&id, page)?;
    promote_tiling_warning(&id, &mut groups);
    add_drag_modifier_header(&id, &mut groups, model);
    for note in groups.iter_mut().filter(|node| node.kind == NodeKind::Note) {
        note.look = Look::Help;
        note.layout.text = Some(Text::Body);
    }
    groups.iter_mut().for_each(space_pictures);
    Ok(TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(groups))
}

/// Promotes `mouse.native-tiling-warning` from a plain note to a warning banner.
fn promote_tiling_warning(page: &NodeId, groups: &mut [TreeNode]) {
    let warning_id = page.keyed("note", "mouse.native-tiling-warning");
    let Some(at) = groups.iter().position(|node| node.id == warning_id) else {
        return;
    };
    if let Some(next) = groups.get_mut(at + 1) {
        next.layout.lead = Some(Spacing::Banner);
    }
    let note = &mut groups[at];
    // `.banner.warn`: a title in the level's colour over the details, like the other bands.
    let detail = note
        .text
        .take()
        .expect("the tiling warning note carries its text");
    let mut banner = super::notices::banner_row(
        warning_id,
        Level::Warning,
        [
            TextRef::new(tessera_i18n::ids::UI_MOUSE_NATIVE_TILING_TITLE),
            detail,
        ],
        None,
    );
    super::notices::band_shape(&mut banner, true);
    *note = banner;
}

/// Adds live drag-modifier keycaps and a quick link to Shortcuts in the Movement header.
fn add_drag_modifier_header(page: &NodeId, groups: &mut [TreeNode], model: &PreferencesModel) {
    let movement_id = page.keyed("group", "ui-section-mouse-movement");
    let Some(movement) = groups.iter_mut().find(|node| node.id == movement_id) else {
        return;
    };
    let keys: Vec<String> = model
        .shortcuts
        .modifier_groups
        .iter()
        .flatten()
        .find(|group| !group.is_empty())
        .cloned()
        .unwrap_or_else(|| vec!["option".to_owned()]);
    let header_id = movement_id.child("card").child("drag-modifier");
    let keys_id = header_id.child("keys");
    let mut keycaps = TreeNode::new(keys_id.clone(), NodeKind::Group).with_layout(LayoutSpec {
        axis: Axis::Horizontal,
        align: Align::Center,
        // The keys of the combination stand the key cap gap apart (`.keys`).
        gap: Some(Spacing::Keycap),
        wrap: true,
        size: SizeRule::Fill,
        ..LayoutSpec::of(NodeKind::Group)
    });
    keycaps.children.push(
        TreeNode::new(keys_id.child("label"), NodeKind::Info)
            .with_text(TextRef::new(tessera_i18n::ids::UI_MOUSE_DRAG_MODIFIER))
            // The label is the title of the row: it reads in the weight of a row title.
            .with_layout(LayoutSpec {
                weight: LayoutSpec::of(NodeKind::ListRow).weight,
                ..LayoutSpec::of(NodeKind::Info)
            }),
    );
    for (idx, key) in keys.iter().enumerate() {
        // The keys are joined by the sign of a combination, as the shortcuts write them.
        if idx > 0 {
            keycaps.children.push(
                TreeNode::new(keys_id.keyed("join", idx.to_string()), NodeKind::Info)
                    .with_text(TextRef::verbatim(KEY_JOIN)),
            );
        }
        let mut keycap = TreeNode::new(keys_id.keyed("key", idx.to_string()), NodeKind::Info)
            .with_text(modifier_text(key, model.general.terms))
            .with_look(Look::Keycap);
        // The label stands its own gap from the first key, not the gap between keys.
        if idx == 0 {
            keycap.layout.lead = Some(Spacing::Tight);
        }
        keycaps.children.push(keycap);
    }
    let link = TreeNode::new(header_id.child("shortcuts"), NodeKind::Link)
        .with_text(TextRef::new(tessera_i18n::ids::UI_MOUSE_SHORTCUTS_LINK))
        .with_opens(SectionId::Shortcuts)
        .with_symbol(Symbol::Disclosure);
    let header = TreeNode::new(header_id, NodeKind::ListRow)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            // The prototype keeps the link on the line of the keycaps at any width.
            compact: Compact::Keep,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_child(keycaps)
        .with_child(link);
    // The header is the first row of the group's card (`.row.mouse-drag-head`), not a line above it.
    let Some(card) = movement
        .children
        .iter_mut()
        .find(|node| node.kind == NodeKind::Card)
    else {
        return;
    };
    card.children.insert(0, header);
    card.children = set_apart(std::mem::take(&mut card.children));
}
/// The chip text of a modifier, named the way the session names modifiers.
fn modifier_text(key: &str, terms: crate::preferences::SessionTerms) -> TextRef {
    match BASE_KEYS.iter().find(|(name, _)| *name == key) {
        Some((_, id)) => base_key_text(*id, terms.modifier_names),
        None => TextRef::verbatim(key),
    }
}

/// The picture of an option stands one row gap ([`Spacing::Row`]) from its title.
fn space_pictures(node: &mut TreeNode) {
    if node.kind == NodeKind::ListRow
        && node
            .children
            .iter()
            .any(|child| child.kind == NodeKind::Diagram)
    {
        node.layout.gap = Some(Spacing::Row);
    }
    node.children.iter_mut().for_each(space_pictures);
}

#[cfg(test)]
mod tests {
    use super::modifier_text;
    use crate::preferences::navigation::SectionId;
    use crate::preferences::shortcuts::KEY_JOIN;
    use crate::preferences::{ModifierNames, SessionTerms, StatusIconPlace};
    use crate::toolkit::component::TextRef;
    use crate::toolkit::component::{Look, NodeKind, Role, TreeNode};
    use crate::toolkit::id::{NodeId, Surface};
    use crate::toolkit::names::Spacing;
    use crate::toolkit::profile::Profile;
    use crate::view_model::{PreferencesDraft, UiModel};

    fn terms(modifier_names: ModifierNames) -> SessionTerms {
        SessionTerms {
            modifier_names,
            ..SessionTerms::default()
        }
    }

    #[test]
    fn mouse_modifier_chips_follow_the_session_modifier_names() {
        assert_eq!(
            modifier_text("option", terms(ModifierNames::Glyphs)),
            TextRef::verbatim("⌥")
        );
        // The status-icon place no longer decides the chip.
        let menu_bar = SessionTerms {
            status_icon: StatusIconPlace::MenuBar,
            ..SessionTerms::default()
        };
        assert_eq!(
            modifier_text("option", menu_bar),
            TextRef::new(tessera_i18n::ids::UI_KEY_ALT)
        );
        assert_eq!(
            modifier_text("command", terms(ModifierNames::Win)),
            TextRef::new(tessera_i18n::ids::UI_KEY_WIN)
        );
        assert_eq!(
            modifier_text("command", terms(ModifierNames::Super)),
            TextRef::new(tessera_i18n::ids::UI_KEY_SUPER)
        );
        assert_eq!(
            modifier_text("shift", terms(ModifierNames::Win)),
            TextRef::new(tessera_i18n::ids::UI_KEY_SHIFT)
        );
        assert_eq!(
            modifier_text("Hyper", terms(ModifierNames::Glyphs)),
            TextRef::verbatim("Hyper")
        );
    }

    struct Kinds;

    impl Profile for Kinds {
        type Role = NodeKind;

        fn role(kind: NodeKind) -> NodeKind {
            kind
        }

        fn sidebar_role() -> NodeKind {
            NodeKind::Sidebar
        }

        fn accent_uptake(_: crate::accent::AccentPart) -> crate::accent::AccentUptake {
            crate::accent::AccentUptake::SystemAccent
        }
    }

    /// The keys of the drag-modifier row of the Mouse page of an English session.
    fn drag_keys() -> TreeNode {
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let model = UiModel::for_locale("en");
        let page = PreferencesDraft::from_model(model.clone())
            .pages(&localizer)
            .into_iter()
            .find(|page| page.section == SectionId::Mouse)
            .expect("the Mouse section is offered");
        let root =
            super::page::<Kinds>(&content, &page, &model.preferences).expect("the page builds");
        let keys = super::page_id(&content)
            .keyed("group", "ui-section-mouse-movement")
            .child("card")
            .child("drag-modifier")
            .child("keys");
        crate::toolkit::component::Tree::new(root)
            .expect("the page is a tree")
            .get(&keys)
            .cloned()
            .expect("the drag-modifier keys")
    }

    #[test]
    fn the_drag_modifier_keys_are_read_only_keycaps_joined_by_the_key_sign() {
        let keys = drag_keys();
        let parts: Vec<_> = keys
            .children
            .iter()
            .map(|node| (node.kind, node.look, node.role))
            .collect();
        let keycap = (NodeKind::Info, Look::Keycap, Role::Label);
        let join = (NodeKind::Info, Look::Plain, Role::Label);
        assert_eq!(
            parts,
            vec![
                (NodeKind::Info, Look::Plain, Role::Label),
                keycap,
                join,
                keycap
            ]
        );
        assert_eq!(
            keys.children[2].text,
            Some(crate::toolkit::component::TextRef::verbatim(KEY_JOIN))
        );
    }

    #[test]
    fn the_drag_modifier_keys_stand_the_keycap_gap_apart_and_the_label_its_own() {
        let keys = drag_keys();
        assert_eq!(keys.layout.gap, Some(Spacing::Keycap));
        assert_eq!(keys.children[1].layout.lead, Some(Spacing::Tight));
    }
}
