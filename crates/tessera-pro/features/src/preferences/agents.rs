// SPDX-License-Identifier: Elastic-2.0
//! The "AI agents" page of the Preferences window: what the listener does now, the
//! permission and the mode it unlocks, what the agent sees and the command that connects one,
//! and the opt-in integration of the session that needs one.
//!
//! The page is its rows and the controls that make them. The strip that
//! reports the listener is one of those rows; what it reports is the rule of
//! [`McpSectionState`], which every library reads instead of deciding it. The tools the agent
//! sees are this page's own: one box per kind of tool. The integration group is declared in
//! [`integration`] and embedded here ([`integration::group_id`]).
//!
//! The section is absent where MCP is unsupported or the session cannot back its switch (see
//! [`offered`]); where MCP is locked the switch only turns it off, and a link leads to the Pro
//! page.

use super::agents_pane::AgentsPaneModel;
use crate::access::{Access, ProFeature};
use crate::i18n::ids as pro_ids;
use tessera_i18n::Localizer;
use tessera_i18n::ids;
pub(crate) mod connect;
pub(crate) mod subjects;
use tessera_ui::extension::page_state;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};
use tessera_ui::preferences::pages::integration;
use tessera_ui::preferences::pages::notices::pro_gate;
use tessera_ui::preferences::pages::rows::{RowsError, card_at, rows_within};
use tessera_ui::preferences::{
    GeneralPaneModel, McpListenerState, McpToolRow, McpToolSelection, PreferencesModel,
};
use tessera_ui::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, NodeState, Role, TextRef, TreeNode,
};
use tessera_ui::toolkit::fold::FoldState;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Weight};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};
use tessera_ui::view_model::{
    ControlGroup, ControlKind, IntegrationStrip, McpSectionState, PreferencesPage,
    SectionControlDescriptor, toggle_row,
};

/// The navigation row of the AI agents section, in the Pro group.
pub static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "agents",
    title_id: pro_ids::UI_TAB_AGENTS,
    header_description_id: pro_ids::UI_HEADER_DESC_AGENTS,
    icon_name: "app.tesseratiling.Tessera-agents-symbolic",
    glyph: None,
    group: super::GROUP,
    anchors: SectionAnchors::Controls(ANCHORS),
    offered,
};

/// The AI agents section.
pub const SECTION: SectionId = SectionId::Contributed(ContributedSection::of(&DESCRIPTOR));

const MCP: tessera_i18n::Message = pro_ids::UI_SEARCH_SYNONYM_MCP;

/// The rows the search reaches: the switch always, the rest while it is offered.
const ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control(
        ControlId::McpEnabled.id(),
        pro_ids::UI_SEARCH_ENTRY_AGENTS,
        &[MCP],
    ),
    SearchAnchor::control("agents.tools", pro_ids::UI_SEARCH_ENTRY_AGENT_TOOLS, &[MCP]),
    SearchAnchor::control("agents.connect", pro_ids::UI_MCP_CONNECT_TITLE, &[MCP]),
];
/// Only while MCP is not unsupported and the session backs its switch.
fn offered(model: &PreferencesModel) -> bool {
    super::access(model).access(ProFeature::Mcp) != Access::Unsupported
        && model.general.control_offered(ControlId::McpEnabled.id())
}

/// The neutral page of the section in `localizer`: its header and the controls of
/// [`controls`]. A control the session cannot back (`GeneralPaneModel::unavailable`) is left
/// out, never shown disabled with a reason.
#[must_use]
pub fn neutral_page(model: &PreferencesModel, localizer: &Localizer) -> PreferencesPage {
    let unavailable = &model.general.unavailable;
    let mut controls = controls(model, localizer);
    controls.retain(|control| !unavailable.contains_key(&control.id));
    PreferencesPage {
        section: SECTION,
        slug: DESCRIPTOR.slug,
        title: SECTION.title(localizer),
        header_title: SECTION.title(localizer),
        description: localizer.text(DESCRIPTOR.header_description_id.as_str()),
        selected: model.active_tab == SECTION,
        controls,
    }
}

fn controls(model: &PreferencesModel, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
    let general = &model.general;
    let group = |id: tessera_i18n::Message| ControlGroup {
        id,
        title: id.text(localizer),
    };
    let on = general.mcp_switch_on();
    // The strip names what the listener does: the mode while it accepts
    // connections, and that nothing is opened otherwise. A switch left on
    // behind a listener that could not start says so in its own words.
    let strip = McpSectionState::of(general);
    let status = SectionControlDescriptor::catalog(
        localizer,
        "application.mcp-status",
        ControlKind::Note,
        true,
        (strip.title, strip.detail),
        on.to_string(),
    );
    let locked = super::access(model).access(ProFeature::Mcp) == Access::Locked;
    // Where the listener is locked or failed the switch shows what the user allowed, not what
    // runs, so it still turns MCP off. Only turning it on requires Pro.
    let switch_value = if locked || general.mcp_listener == McpListenerState::Failed {
        general.mcp_enabled
    } else {
        on
    };
    let mut permission = vec![toggle_row(
        localizer,
        ControlId::McpEnabled.id(),
        (
            ids::UI_PREFERENCES_MCP_ENABLED,
            pro_ids::UI_PREFERENCES_MCP_ENABLED_HELP,
        ),
        switch_value,
    )];
    if locked {
        let switch = &mut permission[0];
        switch.enabled = switch_value;
        switch.disabled_reason =
            (!switch_value).then(|| TextRef::new(ids::UI_FEATURE_GATE_REQUIRES_PRO));
    }
    let mut controls = if locked || general.mcp_listener == McpListenerState::Failed {
        vec![status]
    } else {
        vec![]
    };
    let group = group(pro_ids::UI_MCP_PERMISSION_TITLE);
    controls.extend(
        permission
            .into_iter()
            .map(|control| control.in_group(&group)),
    );
    controls
}

/// The id of the page under `content`; every node of the page hangs from it.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SECTION.id())
}

/// The id of the button that undoes the last agent action, under `content`.
pub fn undo_id(content: &NodeId) -> NodeId {
    page_id(content)
        .keyed("group", "ui-mcp-activity-title")
        .child("card")
        .keyed("row", "undo")
        .child("undo-last-agent-action")
}

/// Why "Undo last agent action" is off, or `None` while there is an action to undo.
fn activity_card(content: &NodeId, undone: bool) -> TreeNode {
    let page = page_id(content);
    let group = page.keyed("group", "ui-mcp-activity-title");
    let card = group.child("card");
    let row = card.keyed("row", "undo");
    let copy = row.child("copy");
    let undo = if undone {
        TreeNode::new(row.child("undone"), NodeKind::Info)
            .with_text(TextRef::new(tessera_i18n::Message::from_bundle(
                "ui-mcp-undone",
            )))
            .with_live(Live::Polite)
    } else {
        TreeNode::new(undo_id(content), NodeKind::Button).with_text(TextRef::new(
            tessera_i18n::Message::from_bundle("ui-mcp-undo"),
        ))
    };
    // A button stays at the end of its row in the narrow window, as the core keeps
    // `ControlKind::Action` rows (`Compact::Keep`): the prototype keeps this row
    // horizontal (`.row`, not `.row.stack`).
    let row_layout = LayoutSpec {
        compact: Compact::Keep,
        ..LayoutSpec::of(NodeKind::ListRow)
    };
    let row_node = TreeNode::new(row, NodeKind::ListRow)
        .with_look(Look::FormRow)
        .with_layout(row_layout)
        .with_child(
            TreeNode::new(copy.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    gap: Some(Spacing::RowDescription),
                    size: SizeRule::Fill,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(copy.child("title"), NodeKind::Info)
                        .with_text(TextRef::new(pro_ids::UI_MCP_ACTIVITY_UNDO_TITLE)),
                ),
        )
        .with_child(undo);
    TreeNode::new(group, NodeKind::Group)
        .with_text(TextRef::new(pro_ids::UI_MCP_ACTIVITY_TITLE))
        .with_heading(HeadingLevel::Two)
        .with_child(card_at(card, vec![row_node]))
}

/// The page, a group under `content`: the strip that reports the listener, the permission and
/// the tools, the command that connects an agent, the Activity & Undo card, and the integration
/// group where the session has one to offer.
pub(super) fn page(
    content: &NodeId,
    page: &PreferencesPage,
    model: &PreferencesModel,
    integration: &IntegrationStrip,
    folds: &FoldState,

    flags: (bool, bool),
) -> Result<TreeNode, RowsError> {
    let id = page_id(content);
    let mut nodes = rows_within(&id, page, Measure::FEW_OPTIONS)?;
    strip_of_listener(&id, &mut nodes, &McpSectionState::of(&model.general));
    // Without Pro the strip is the Pro gate, its button at the end of the row.
    if super::access(model).access(ProFeature::Mcp) == Access::Locked
        && let Some(strip) = find_mut(&mut nodes, &id.keyed("note", "application.mcp-status"))
    {
        let state = McpSectionState::of(&model.general);
        let anchor = strip.anchor.take();
        *strip = pro_gate(
            strip.id.clone(),
            TextRef::new(state.title),
            TextRef::new(state.detail),
            super::pro::SECTION,
        );
        strip.anchor = anchor;
    }
    if let Some(index) = nodes.iter().position(|node| node.kind == NodeKind::Banner)
        && let Some(next) = nodes.get_mut(index + 1)
    {
        next.layout.lead = Some(Spacing::Banner);
    }
    if super::access(model).access(ProFeature::Mcp) != Access::Locked {
        if let Some(strip) = find_mut(&mut nodes, &id.keyed("note", "application.mcp-status")) {
            if let Some(reason) = &model.general.mcp_listener_failure {
                strip.children = vec![
                    TreeNode::new(strip.id.child("description"), NodeKind::Note)
                        .with_text(TextRef::verbatim(reason.clone())),
                ];
            }
            strip.children.push(
                TreeNode::new(strip.id.child("retry"), NodeKind::Button).with_text(TextRef::new(
                    tessera_i18n::Message::from_bundle("ui-mcp-retry"),
                )),
            );
        }
        if model.general.mcp_listener == McpListenerState::Running {
            connect::append(&id, &mut nodes);
        }
        nodes.extend(subjects::rows(&id, model, folds, flags.0));
    }

    let group = integration::group(&id, integration);
    let activity =
        (flags.1 || model.general.mcp_undo_count > 0).then(|| activity_card(content, flags.1));
    Ok(TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(nodes)
        .with_children(activity)
        .with_children(group))
}

/// The node of `nodes`, at any depth, that has `id`.
fn find_mut<'a>(nodes: &'a mut [TreeNode], id: &NodeId) -> Option<&'a mut TreeNode> {
    for node in nodes {
        if node.id == *id {
            return Some(node);
        }
        if let Some(found) = find_mut(&mut node.children, id) {
            return Some(found);
        }
    }
    None
}

/// The strip that reports the listener (`.banner`): a banner whose level is the colour of its
/// bar, led by its icon, with the title and the line under it. The page's note of the status
/// becomes it; a listener that failed to start is reported as a failure.
fn strip_of_listener(page: &NodeId, nodes: &mut [TreeNode], state: &McpSectionState) {
    let id = page.keyed("note", "application.mcp-status");
    let Some(at) = nodes.iter().position(|node| node.id == id) else {
        return;
    };
    // What follows stands the banner gap under the strip (Spacing::Banner).
    if let Some(next) = nodes.get_mut(at + 1) {
        next.layout.lead = Some(Spacing::Banner);
    }
    let note = &mut nodes[at];
    let mut strip = TreeNode::new(id, NodeKind::Banner)
        .with_level(state.level)
        .with_look(Look::StatusBanner)
        .with_symbol(state.symbol)
        .with_layout(LayoutSpec {
            align: Align::Stretch,
            gap: Some(Spacing::Tight),
            pad: Some(Spacing::Related),
            text: None,
            // `.banner strong`: the title of the banner is bold.
            weight: Weight::Bold,
            bar: Some(Measure::BannerBar),
            ..LayoutSpec::of(NodeKind::Banner)
        })
        .with_children(std::mem::take(&mut note.children));
    strip.text = note.text.take();
    // The caption under the title stands the help gap under it (Spacing::Help).
    if let Some(caption) = strip.children.first_mut() {
        caption.layout.lead = Some(Spacing::Help);
    }
    // A strip that is always on the page reports; only a failure interrupts.
    if state.level != Level::Failure {
        strip.role = Role::Status;
    }
    *note = strip;
}

/// The catalog id that describes the grant `name` of the Pro server (a tool, or a resource by
/// its URI), `None` for a name this build does not know.
#[must_use]
pub fn tool_description(name: &str) -> Option<tessera_i18n::Message> {
    tessera_mcp::policy::grants()
        .find(|grant| grant.name == name)
        .map(|grant| tessera_i18n::Message::from_bundle(grant.page_text_id))
}

/// The names the saved list holds and this build does not know: they grant nothing, and the
/// reader can only take them out.
pub(super) fn unknown_names(general: &GeneralPaneModel) -> Vec<McpToolRow> {
    let McpToolSelection::Selected(names) = &general.mcp_allowed_tools else {
        return Vec::new();
    };
    names
        .iter()
        .filter(|name| !tessera_mcp::policy::grants().any(|tool| tool.name == **name))
        .map(|name| McpToolRow {
            name: name.clone(),
            mutates: false,
        })
        .collect()
}
