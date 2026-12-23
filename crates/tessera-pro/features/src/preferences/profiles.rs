// SPDX-License-Identifier: Elastic-2.0
//! The Profiles page of the Preferences window: the profile in force and why, the facts the
//! session cannot read, the Automatic switch, one row per profile of the configuration with its
//! "Use now" button, and the button that opens the configuration folder. Without Pro every
//! control is off and the Pro gate leads the page, its button opening the Pro page.
//!
//! The editor and confirmation belong to the open window.

use crate::access::{Access, ProFeature};
use crate::i18n::ids as pro_ids;
use tessera_i18n::ids;

use tessera_ui::extension::page_state;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};
use tessera_ui::preferences::pages::notices::pro_gate;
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
    header_description_id: pro_ids::UI_HEADER_DESC_PROFILES,
    icon_name: "app.tesseratiling.Tessera-profiles-symbolic",
    glyph: Some("⇄"),
    group: super::GROUP,
    anchors: SectionAnchors::Controls(ANCHORS),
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

/// Locked context profiles keep the page to say that they need Pro.
fn offered(model: &PreferencesModel) -> bool {
    super::access(model).access(ProFeature::ContextProfiles) != Access::Unsupported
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

/// The gate shown without Pro.
fn locked_id(page: &NodeId) -> NodeId {
    page.child("locked")
}

/// The button of the gate shown without Pro, which leads to the Pro page.
#[must_use]
pub fn requires_pro_id(page: &NodeId) -> NodeId {
    locked_id(page).child("action")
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

/// Why a control is off: the session has no Pro licence.
fn locked_reason(available: bool) -> Option<TextRef> {
    (!available).then(|| TextRef::new(ids::UI_FEATURE_GATE_PROFILES_REQUIRES_PRO))
}

/// The untitled card of the profile in force: its name, why it applies, and the facts the
/// session cannot read.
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

fn automatic(page: &NodeId, profiles: &ProfilesPaneModel, available: bool) -> TreeNode {
    let card = page.child("automatic");
    let row = card.keyed("row", "automatic");
    let switch = TreeNode::new(automatic_id(page), NodeKind::Switch)
        .with_text(TextRef::new(crate::i18n::ids::UI_PROFILES_AUTOMATIC))
        .with_state(NodeState::Checked(!profiles.manual))
        .with_enabled(available)
        .with_disabled_reason(locked_reason(available))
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

fn profile_row(page: &NodeId, profile: &ProfileRow, key: &str, available: bool) -> TreeNode {
    let row = row_id(page, key);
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
        .with_reorderable(available && profile.error.is_none())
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
            TreeNode::new(use_id(page, key), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_PROFILES_USE_NOW))
                .with_enabled(available)
                .with_disabled_reason(locked_reason(available))
        }))
}

fn list(page: &NodeId, profiles: &ProfilesPaneModel, available: bool) -> TreeNode {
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
            .with_anchor("profiles.new")
            .with_enabled(available),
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
                    let key = row_key(profiles, i);
                    let mut parts = vec![profile_row(page, profile, &key, available)];
                    if let Some(v) = profiles.verdicts.get(i) {
                        let manual =
                            profiles.manual && profiles.active.as_ref() == Some(&profile.name);
                        parts.push(
                            TreeNode::new(
                                id.child("card").keyed("verdict", i.to_string()),
                                NodeKind::Note,
                            )
                            .with_text(super::profile_editor::verdict(v, manual))
                            .with_live(Live::Polite),
                        );
                    }
                    let action = |key: &'static str, title, enabled| {
                        TreeNode::new(
                            id.child("card")
                                .keyed("actions", i.to_string())
                                .keyed(key, i.to_string()),
                            NodeKind::Button,
                        )
                        .with_text(TextRef::new(title))
                        .with_accessible_name(TextRef::lines([
                            TextRef::new(title),
                            TextRef::verbatim(profile.name.clone()),
                        ]))
                        .with_enabled(available && enabled)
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
                    parts.push(
                        group(
                            id.child("card").keyed("actions", i.to_string()),
                            Spacing::Heading,
                        )
                        .with_children(buttons),
                    );
                    parts
                })
                .collect(),
        )
        .with_look(Look::RowList),
    )
}

/// The page, a group under `content`, in this order: the Pro gate without Pro, status,
/// Automatic, the profiles, the configuration folder.
#[must_use]
pub fn page(content: &NodeId, model: &PreferencesModel) -> TreeNode {
    let id = page_id(content);
    let available = super::access(model).access(ProFeature::ContextProfiles) == Access::Available;
    let profiles = &page_state::<ProfilesPaneModel>(model, SECTION);
    let gate = (!available).then(|| {
        let mut gate = pro_gate(
            locked_id(&id),
            TextRef::new(ids::UI_FEATURE_GATE_PROFILES_REQUIRES_PRO),
            TextRef::new(pro_ids::UI_PROFILES_REQUIRES_PRO_NOTE),
            super::pro::SECTION,
        );
        // This page's prototype names the gate button "Tessera Pro", not "Open Tessera Pro".
        if let Some(action) = gate.children.last_mut() {
            action.text = Some(TextRef::verbatim("Tessera Pro".to_owned()));
        }
        gate
    });
    let page = group(id.clone(), Spacing::Section)
        .with_children(gate)
        .with_children([
            status(&id, profiles),
            automatic(&id, profiles, available),
            list(&id, profiles, available),
            TreeNode::new(id.child("file"), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_PE_FILE)),
            TreeNode::new(open_config_id(&id), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_PREFERENCES_OPEN_CONFIG_FOLDER)),
        ]);
    shell::headed(page, SECTION, model, None)
}

pub(super) fn row_key(model: &ProfilesPaneModel, i: usize) -> String {
    let name = &model.rows[i].name;
    if name.is_empty() || model.rows[..i].iter().any(|p| p.name == *name) {
        format!("invalid:{i}")
    } else {
        name.clone()
    }
}
