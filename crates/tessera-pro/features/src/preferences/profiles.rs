// SPDX-License-Identifier: Elastic-2.0
//! The Profiles page of the Preferences window: the profile in force and why, the facts the
//! session cannot read, the Automatic switch, one row per profile of the configuration with its
//! buttons, and the button that opens the configuration folder.
//!
//! The editor and confirmation belong to the open window.

use crate::i18n::ids as pro_ids;
use tessera_core::profiles::Verdict;
use tessera_i18n::ids;

use tessera_ui::extension::page_state;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};

use tessera_ui::preferences::pages::rows::{card_at, form_row, row_help};
use tessera_ui::preferences::pages::shell;

use super::profiles_pane::{ProfileReason, ProfilesPaneModel};
use tessera_ui::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, NodeState, Symbol, TagTone, TextArg, TextRef,
    TreeNode,
};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, Weight};
use tessera_ui::toolkit::names::{Color, Spacing};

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
    // "Use now" is drawn in the row of each valid profile that is not in use.
    SearchAnchor::control("profiles.use", pro_ids::UI_PROFILES_USE_NOW, &[]).shown_when(|model| {
        let profiles = page_state::<ProfilesPaneModel>(model, SECTION);
        let active = profiles.active.as_ref();
        (profiles.rows.iter()).any(|row| row.error.is_none() && active != Some(&row.name))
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

/// The line of buttons of the profile `name`.
#[must_use]
pub fn actions_id(page: &NodeId, name: &str) -> NodeId {
    row_id(page, name).child("controls")
}

/// The button that edits the profile at `index` of `model`.
#[must_use]
pub fn edit_id(page: &NodeId, model: &ProfilesPaneModel, index: usize) -> NodeId {
    profile_row_id(page, model, index)
        .child("controls")
        .keyed("edit", index.to_string())
}

/// The "Use now" button of the profile `name`.
#[must_use]
pub fn use_id(page: &NodeId, name: &str) -> NodeId {
    actions_id(page, name).child("use")
}

/// The button that starts a new profile.
#[must_use]
pub fn new_id(page: &NodeId) -> NodeId {
    page.child("head").child("new")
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

/// The row of the profile at `index`: its place, its name and whether it is in use, why it applies
/// or not and what it changes, then its buttons. The row of a refused profile has no place. It says
/// why and offers to fix it.
fn profile_row(page: &NodeId, profiles: &ProfilesPaneModel, index: usize) -> TreeNode {
    let profile = &profiles.rows[index];
    let row = profile_row_id(page, profiles, index);
    let copy = row.child("copy");
    let title = copy.child("title");
    let valid = profile.error.is_none();
    let in_use = valid && profiles.active.as_ref() == Some(&profile.name);
    let name = || TextRef::verbatim(profile.name.clone());

    let place = valid.then(|| {
        TreeNode::new(title.child("place"), NodeKind::Info)
            .with_text(TextRef::verbatim((index + 1).to_string()))
            .with_layout(LayoutSpec {
                ink: Some(Color::SecondaryText),
                weight: Weight::Semibold,
                ..LayoutSpec::of(NodeKind::Info)
            })
            .with_decorative(true)
    });
    let title = super::controls_line(
        title.clone(),
        place
            .into_iter()
            .chain([TreeNode::new(title.child("name"), NodeKind::Info)
                .with_text(name())
                .with_layout(LayoutSpec {
                    weight: Weight::Semibold,
                    ..LayoutSpec::of(NodeKind::Info)
                })])
            .chain(in_use.then(|| {
                TreeNode::new(title.child("in-use"), NodeKind::Info)
                    .with_text(TextRef::new(pro_ids::UI_PROFILES_IN_USE))
                    .with_look(Look::Tag(TagTone::Brand))
            })),
    );
    let found = profiles.findings.get(index).map_or(&[][..], Vec::as_slice);
    let verdict = profiles.verdicts.get(index).map(|verdict| {
        let line = row_help(
            copy.child("verdict"),
            super::profile_verdict::verdict(verdict, profiles.manual && in_use, found),
        )
        .with_live(Live::Polite);
        if matches!(verdict, Verdict::Failed(_)) {
            line
        } else {
            line.with_level(Level::Success)
        }
    });
    let changes = (!profile.changes.is_empty()).then(|| {
        row_help(
            copy.child("changes"),
            TextRef::new(pro_ids::UI_PROFILES_CHANGES)
                .arg("changes", TextArg::Data(profile.changes.join(" · "))),
        )
    });
    let error = profile.error.as_ref().map(|reason| {
        TreeNode::new(copy.child("error"), NodeKind::Note)
            .with_text(
                TextRef::new(pro_ids::UI_PROFILES_INVALID)
                    .arg("reason", TextArg::Data(reason.clone())),
            )
            .with_level(Level::Failure)
    });

    let controls = row.child("controls");
    let button = |id: NodeId, title| {
        TreeNode::new(id, NodeKind::Button)
            .with_accessible_name(TextRef::lines([TextRef::new(title), name()]))
    };
    let buttons = if valid {
        let icon = |key: &'static str, symbol, title, enabled| {
            button(controls.keyed(key, index.to_string()), title)
                .with_symbol(symbol)
                .with_look(Look::Borderless)
                .with_enabled(enabled)
        };
        let last = profiles
            .rows
            .get(index + 1)
            .is_none_or(|next| next.error.is_some());
        (!in_use)
            .then(|| {
                button(controls.child("use"), pro_ids::UI_PROFILES_USE_NOW)
                    .with_text(TextRef::new(pro_ids::UI_PROFILES_USE_NOW))
            })
            .into_iter()
            .chain([
                icon("up", Symbol::MoveEarlier, pro_ids::UI_PE_UP, index > 0),
                icon("down", Symbol::MoveLater, pro_ids::UI_PE_DOWN, !last),
                icon("edit", Symbol::Edit, pro_ids::UI_PE_EDIT, true),
            ])
            .collect()
    } else {
        vec![
            button(edit_id(page, profiles, index), pro_ids::UI_PE_FIX)
                .with_text(TextRef::new(pro_ids::UI_PE_FIX)),
        ]
    };

    let mut line = form_row(
        row,
        [title]
            .into_iter()
            .chain(verdict)
            .chain(changes)
            .chain(error),
        [super::controls_line(controls.clone(), buttons)],
    )
    .with_reorderable(valid)
    .with_accessible_name(name());
    // The buttons take the line under the words when the row has no room for both.
    line.layout.compact = Compact::Stack;
    line.layout.wrap = true;
    line
}

/// How the order decides, or how to start while there is no profile, beside the button that makes
/// a new one.
fn head(page: &NodeId, profiles: &ProfilesPaneModel) -> TreeNode {
    let id = page.child("head");
    let hint = if profiles.rows.is_empty() {
        pro_ids::UI_PE_EMPTY
    } else {
        pro_ids::UI_PROFILES_ORDER_HINT
    };
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Start,
            gap: Some(Spacing::Row),
            compact: Compact::Stack,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(id.child("hint"), NodeKind::Note)
                .with_text(TextRef::new(hint))
                .with_layout(LayoutSpec::description()),
        )
        .with_child(
            TreeNode::new(new_id(page), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_PE_NEW))
                .with_prominent()
                .with_anchor("profiles.new"),
        )
}

fn list(page: &NodeId, profiles: &ProfilesPaneModel) -> TreeNode {
    let id = list_id(page);
    let rows = (0..profiles.rows.len())
        .map(|index| profile_row(page, profiles, index))
        .collect();
    let mut list = group(id.clone(), Spacing::Heading)
        .with_anchor("profiles.use")
        .with_child(
            TreeNode::new(id.child("heading"), NodeKind::Info)
                .with_text(TextRef::new(pro_ids::UI_PROFILES_HEADING))
                .with_heading(HeadingLevel::Two),
        )
        .with_child(card_at(id.child("card"), rows).with_look(Look::RowList));
    list.layout.lead = Some(Spacing::Banner);
    list
}

/// The page, a group under `content`, in this order: status, Automatic, the button that makes a
/// profile, the profiles, the configuration folder.
#[must_use]
pub fn page(content: &NodeId, model: &PreferencesModel) -> TreeNode {
    let id = page_id(content);
    let profiles = &page_state::<ProfilesPaneModel>(model, SECTION);
    let page = group(id.clone(), Spacing::Section)
        .with_children([
            status(&id, profiles),
            automatic(&id, profiles),
            head(&id, profiles),
        ])
        .with_children((!profiles.rows.is_empty()).then(|| list(&id, profiles)))
        .with_children([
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
    use super::profiles_pane::ProfileRow;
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
        assert!(tree.get(&edit_id(&page, &model, index)).is_some());
    }
}
