// SPDX-License-Identifier: Elastic-2.0
//! The Profiles page of the Preferences window: the profile in force and why, the facts the
//! session cannot read, the Automatic switch, one row per profile of the configuration with its
//! "Use now" button, and the button that opens the configuration folder.
//!
//! The editor and confirmation belong to the open window.

use crate::i18n::ids as pro_ids;
use tessera_i18n::ids;

use tessera_ui::extension::page_state;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};

use tessera_ui::preferences::pages::rows::{LINE_ROW, card_at, form_row, row_help};
use tessera_ui::preferences::pages::shell;

use super::profiles_pane::{ProfileReason, ProfileRow, ProfilesPaneModel};
use tessera_ui::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, NodeState, TextArg, TextRef, TreeNode,
};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Compact, LayoutSpec};
use tessera_ui::toolkit::names::Spacing;

/// The navigation row of the Profiles section, in the Pro group.
pub static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "profiles",
    title_id: pro_ids::UI_TAB_PROFILES,
    heading_id: None,
    header_description_id: pro_ids::UI_HEADER_DESC_PROFILES,
    icon_name: "app.tesseratiling.Tessera-profiles-symbolic",
    glyph: Some("⇄"),
    group: super::GROUP,
    anchors: SectionAnchors::Controls(ANCHORS),
    requires: Some(crate::access::ProFeature::ContextProfiles.feature()),
    offered,
};

/// The Profiles section.
pub const SECTION: SectionId = SectionId::Contributed(ContributedSection::of(&DESCRIPTOR));

/// The Profiles rows: the Automatic switch and the list whose rows each use a profile now.
const ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control("profiles.new", pro_ids::UI_PE_NEW, &[]),
    SearchAnchor::control(
        "profiles.automatic",
        crate::i18n::ids::UI_PROFILES_AUTOMATIC,
        &[],
    ),
    // "Use now" is drawn per profile row: none without a profile.
    SearchAnchor::control("profiles.use", pro_ids::UI_PROFILES_USE_NOW, &[]).shown_when(|model| {
        !page_state::<ProfilesPaneModel>(model, SECTION)
            .rows
            .is_empty()
    }),
];

fn offered(model: &PreferencesModel) -> bool {
    model.pages.contains_key(SECTION.id())
}

/// The id of the page under `content`.
#[must_use]
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SECTION.id())
}

/// The line that names the profile in force.
#[must_use]
pub fn active_id(page: &NodeId) -> NodeId {
    status_row(page).child("copy").child("active")
}

fn status_row(page: &NodeId) -> NodeId {
    page.child("status").child("card").keyed("row", "active")
}

/// The Automatic switch.
#[must_use]
pub fn automatic_id(page: &NodeId) -> NodeId {
    page.child("automatic")
        .keyed("row", "automatic")
        .child("control")
}

fn list_id(page: &NodeId) -> NodeId {
    page.child("list")
}

/// The row of the profile `name`.
#[must_use]
pub fn row_id(page: &NodeId, name: &str) -> NodeId {
    list_id(page).child("card").keyed("profile", name)
}

/// The text column of the row under the profile at `index`: its verdict and its buttons.
fn tools_id(page: &NodeId, index: usize) -> NodeId {
    list_id(page)
        .child("card")
        .keyed("tools", index.to_string())
        .child("copy")
}

/// The line of buttons of the profile at `index`.
#[must_use]
pub fn actions_id(page: &NodeId, index: usize) -> NodeId {
    tools_id(page, index).keyed("actions", index.to_string())
}

/// The "Use now" button of the profile `name`.
#[must_use]
pub fn use_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("use")
}

/// The button that opens the folder of the configuration file.
#[must_use]
pub fn open_config_id(page: &NodeId) -> NodeId {
    page.child("open-config")
}

fn group(id: NodeId, gap: Spacing) -> TreeNode {
    TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
        gap: Some(gap),
        ..LayoutSpec::of(NodeKind::Group)
    })
}

/// The active profile and any pending change.
fn status(page: &NodeId, profiles: &ProfilesPaneModel) -> TreeNode {
    let row = status_row(page);
    let copy = row.child("copy");
    let active = profiles.active.as_ref().map_or_else(
        || TextRef::new(pro_ids::UI_PROFILES_DEFAULT),
        |name| TextRef::new(pro_ids::UI_PROFILES_ACTIVE).arg("name", TextArg::Data(name.clone())),
    );
    // With no profile in force the title says it all, unless one waits to apply.
    let reason =
        (profiles.active.is_some() || profiles.reason != ProfileReason::NoMatch).then(|| {
            row_help(
                copy.child("reason"),
                TextRef::new(pro_ids::UI_PROFILES_REASON)
                    .arg("reason", TextArg::Data(profiles.reason.slug().to_owned())),
            )
        });
    let lines = [TreeNode::new(active_id(page), NodeKind::Info)
        .with_text(active)
        .with_live(Live::Polite)]
    .into_iter()
    .chain(reason)
    .chain(profiles.unknown.iter().map(|fact| {
        TreeNode::new(copy.keyed("unknown", fact.as_str()), NodeKind::Note)
            .with_text(
                TextRef::new(pro_ids::UI_PROFILES_FACT_UNKNOWN)
                    .arg("fact", TextArg::Data(fact.clone())),
            )
            .with_level(Level::Warning)
    }));
    super::list_card(page.child("status"), None, vec![form_row(row, lines, [])])
}

fn automatic(page: &NodeId, profiles: &ProfilesPaneModel) -> TreeNode {
    let card = page.child("automatic");
    let row = card.keyed("row", "automatic");
    let switch = TreeNode::new(automatic_id(page), NodeKind::Switch)
        .with_text(TextRef::new(crate::i18n::ids::UI_PROFILES_AUTOMATIC))
        .with_state(NodeState::Checked(!profiles.manual))
        .with_anchor("profiles.automatic");
    card_at(
        card,
        vec![
            TreeNode::new(row, NodeKind::ListRow)
                // A switch stays at the end of its row in the narrow window.
                .with_layout(LayoutSpec {
                    compact: Compact::Keep,
                    ..LayoutSpec::of(NodeKind::ListRow)
                })
                .with_text(TextRef::new(crate::i18n::ids::UI_PROFILES_AUTOMATIC))
                .with_child(switch),
        ],
    )
    .with_look(Look::RowList)
}

fn profile_row(row: NodeId, profile: &ProfileRow) -> TreeNode {
    // The prototype puts priority and changes on one line. An invalid profile shows only the error.
    let meta = profile.error.is_none().then(|| {
        TreeNode::new(row.child("description"), NodeKind::Note).with_text(
            TextRef::new(pro_ids::UI_PROFILES_ROW_META)
                .arg("priority", TextArg::Count(i64::from(profile.priority)))
                .arg("keys", TextArg::Data(profile.changes.join(", "))),
        )
    });
    TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_layout(LINE_ROW)
        .with_reorderable(profile.error.is_none())
        .with_text(TextRef::verbatim(profile.name.clone()))
        .with_children(meta)
        .with_children(profile.error.as_ref().map(|reason| {
            TreeNode::new(row.child("description"), NodeKind::Note)
                .with_text(
                    TextRef::new(pro_ids::UI_PROFILES_INVALID)
                        .arg("reason", TextArg::Data(reason.clone())),
                )
                .with_level(Level::Failure)
        }))
        // An invalid profile never activates: its row says why and offers nothing.
        .with_children(profile.error.is_none().then(|| {
            TreeNode::new(row.child("use"), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_PROFILES_USE_NOW))
        }))
}

fn list(page: &NodeId, profiles: &ProfilesPaneModel) -> TreeNode {
    let id = list_id(page);
    let node = group(id.clone(), Spacing::Heading)
        .with_anchor("profiles.use")
        .with_child(
            TreeNode::new(id.child("heading"), NodeKind::Info)
                .with_text(TextRef::new(pro_ids::UI_PROFILES_HEADING))
                .with_heading(HeadingLevel::Two),
        )
        .with_child(
            TreeNode::new(id.child("description"), NodeKind::Note)
                .with_text(TextRef::new(pro_ids::UI_PROFILES_DESCRIPTION))
                .with_layout(LayoutSpec::description()),
        );
    let node = node.with_child(
        TreeNode::new(id.child("new"), NodeKind::Button)
            .with_text(TextRef::new(pro_ids::UI_PE_NEW))
            .with_anchor("profiles.new"),
    );
    if profiles.rows.is_empty() {
        return node.with_child(
            TreeNode::new(id.child("empty"), NodeKind::Note)
                .with_text(TextRef::new(pro_ids::UI_PE_EMPTY)),
        );
    }
    node.with_child(
        card_at(
            id.child("card"),
            profiles
                .rows
                .iter()
                .enumerate()
                .flat_map(|(i, profile)| {
                    let valid = profile.error.is_none();
                    let row = profile_row_id(page, profiles, i);
                    let verdict = profiles.verdicts.get(i).map(|v| {
                        let manual =
                            profiles.manual && profiles.active.as_ref() == Some(&profile.name);
                        TreeNode::new(tools_id(page, i).child("verdict"), NodeKind::Note)
                            .with_text(super::profile_editor::verdict(v, manual))
                            .with_live(Live::Polite)
                    });
                    let action = |key: &'static str, title, enabled| {
                        TreeNode::new(
                            actions_id(page, i).keyed(key, i.to_string()),
                            NodeKind::Button,
                        )
                        .with_text(TextRef::new(title))
                        .with_accessible_name(TextRef::lines([
                            TextRef::new(title),
                            TextRef::verbatim(profile.name.clone()),
                        ]))
                        .with_enabled(enabled)
                    };
                    let mut buttons = vec![action(
                        "edit",
                        if valid {
                            pro_ids::UI_PE_EDIT
                        } else {
                            pro_ids::UI_PE_FIX
                        },
                        true,
                    )];
                    if valid {
                        buttons.push(action("up", pro_ids::UI_PE_UP, i > 0));
                        buttons.push(action(
                            "down",
                            pro_ids::UI_PE_DOWN,
                            profiles.rows.get(i + 1).is_some_and(|r| r.error.is_none()),
                        ));
                    }
                    let buttons = super::controls_line(actions_id(page, i), buttons);
                    // The card has no padding of its own: only a row keeps its content off the edge.
                    [
                        profile_row(row, profile),
                        form_row(
                            id.child("card").keyed("tools", i.to_string()),
                            verdict.into_iter().chain([buttons]),
                            [],
                        ),
                    ]
                })
                .collect(),
        )
        .with_look(Look::RowList),
    )
}

/// The page, a group under `content`, in this order: status,
/// Automatic, the profiles, the configuration folder.
#[must_use]
pub fn page(content: &NodeId, model: &PreferencesModel) -> TreeNode {
    let id = page_id(content);
    let profiles = &page_state::<ProfilesPaneModel>(model, SECTION);
    let page = group(id.clone(), Spacing::Section).with_children([
        status(&id, profiles),
        automatic(&id, profiles),
        list(&id, profiles),
        TreeNode::new(id.child("file"), NodeKind::Button)
            .with_text(TextRef::new(pro_ids::UI_PE_FILE)),
        TreeNode::new(open_config_id(&id), NodeKind::Button)
            .with_text(TextRef::new(ids::UI_PREFERENCES_OPEN_CONFIG_FOLDER)),
    ]);
    shell::headed(page, SECTION, model, None)
}

fn profile_row_id(page: &NodeId, model: &ProfilesPaneModel, i: usize) -> NodeId {
    let name = &model.rows[i].name;
    if name.is_empty() || model.rows[..i].iter().any(|p| p.name == *name) {
        list_id(page).child("card").keyed("invalid", i.to_string())
    } else {
        row_id(page, name)
    }
}

#[test]
fn a_profile_name_cannot_collide_with_an_unnamed_row() {
    use tessera_ui::toolkit::{component::Tree, id::Surface};
    let page = NodeId::root(Surface::Preferences).child("page");
    let model = ProfilesPaneModel {
        rows: vec![
            ProfileRow {
                name: "invalid:1".into(),
                ..Default::default()
            },
            ProfileRow {
                error: Some("missing".into()),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let tree = Tree::new(list(&page, &model)).unwrap();
    assert!(tree.get(&row_id(&page, "invalid:1")).is_some());
    for index in 0..2 {
        assert!(tree.get(&actions_id(&page, index)).is_some());
    }
}
