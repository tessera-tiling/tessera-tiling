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
use tessera_settings::McpMode;
use tessera_ui::extension::page_state;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::{
    ContributedSection, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};
use tessera_ui::preferences::pages::integration;
use tessera_ui::preferences::pages::notices::pro_gate;
use tessera_ui::preferences::pages::rows::{RowsError, card_at, rows_within};
use tessera_ui::preferences::{
    GeneralPaneModel, McpListenerState, McpToolDescriptor, McpToolRow, McpToolSelection,
    PreferencesModel,
};
use tessera_ui::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, NodeState, Role, Symbol, TagTone, TextArg, TextRef,
    TreeNode,
};
use tessera_ui::toolkit::fold::{Fold, FoldState};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Span, Weight};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};
use tessera_ui::view_model::{
    ControlGroup, ControlKind, ControlOption, IntegrationStrip, McpSectionState, PreferencesPage,
    SectionControlDescriptor, mcp_mode_message, toggle_row,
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
    SearchAnchor::control("agents.tools", pro_ids::UI_SEARCH_ENTRY_AGENT_TOOLS, &[MCP])
        .of(ControlId::McpToolsScope)
        .when_offered()
        .shown_when(switch_on),
    SearchAnchor::control(
        ControlId::McpMode.id(),
        ids::UI_PREFERENCES_MCP_MODE,
        &[MCP],
    )
    .when_offered()
    .shown_when(switch_on),
    SearchAnchor::control(
        ControlId::McpToolsScope.id(),
        pro_ids::UI_MCP_TOOLS_SCOPE,
        &[MCP],
    )
    .when_offered()
    .shown_when(switch_on),
];

/// The mode and the scope of the tools are drawn only while the switch is on: the one rule
/// the page and the search index ask.
fn switch_on(model: &PreferencesModel) -> bool {
    model.general.mcp_switch_on()
}

/// Only while MCP is not unsupported and the session backs its switch.
fn offered(model: &PreferencesModel) -> bool {
    super::access(model).access(ProFeature::Mcp) != Access::Unsupported
        && model.general.control_offered(ControlId::McpEnabled.id())
}

/// The control id of the command that connects an agent.
const COMMAND: &str = "application.mcp-command";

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

/// The AI agents (MCP) page: what the listener does now, the
/// permission and the mode it unlocks, what the agent sees, and the command that connects
/// it.
///
/// The mode and the scope follow the switch: they are listed only while it is on.
/// The tool boxes themselves are declared by `tools_beside_scope` from
/// `mcp_tools_offered()`.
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
    if switch_on(model) {
        // Each option says what the agent may do; the order is the one
        // `edit::choices` reports the selection in.
        permission.push(
            SectionControlDescriptor::plain(
                localizer,
                ControlId::McpMode.id(),
                ControlKind::Radio,
                true,
                ids::UI_PREFERENCES_MCP_MODE,
                localizer.text(mcp_mode_message(general.mcp_mode).as_str()),
            )
            .with_options(
                McpSectionState::modes()
                    .iter()
                    .map(|&mode| {
                        ControlOption::explained(
                            localizer,
                            (
                                mcp_mode_message(mode),
                                match mode {
                                    McpMode::Control => pro_ids::UI_MCP_MODE_CONTROL_HELP,
                                    McpMode::ReadOnly => pro_ids::UI_MCP_MODE_READ_ONLY_HELP,
                                },
                            ),
                        )
                    })
                    .collect(),
            ),
        );
    }
    let tools = switch_on(model).then(|| {
        let offered = general.mcp_tools_offered().len();
        let args = vec![
            (
                "count",
                TextArg::Count(i64::try_from(offered).unwrap_or(i64::MAX)),
            ),
            (
                "mode",
                TextArg::Text(TextRef::new(mcp_mode_message(general.mcp_mode))),
            ),
        ];
        SectionControlDescriptor::plain(
            localizer,
            ControlId::McpToolsScope.id(),
            ControlKind::Radio,
            true,
            pro_ids::UI_MCP_TOOLS_SCOPE,
            (if general.mcp_allows_every_tool() {
                ids::UI_PREFERENCES_MCP_TOOLS_ALL
            } else {
                ids::UI_PREFERENCES_MCP_TOOLS_CHOSEN
            })
            .text(localizer),
        )
        .with_options(vec![
            ControlOption::counted(
                localizer,
                (
                    ids::UI_PREFERENCES_MCP_TOOLS_ALL,
                    pro_ids::UI_MCP_TOOLS_ALL_HELP,
                ),
                args,
            ),
            ControlOption::explained(
                localizer,
                (
                    ids::UI_PREFERENCES_MCP_TOOLS_CHOSEN,
                    pro_ids::UI_MCP_TOOLS_CHOSEN_HELP,
                ),
            ),
        ])
    });
    // The command is what the agent is configured with; the page declares its copy
    // button (`ui-button-mcp-copy`, see `copy_beside_command`) beside it, as the About
    // page declares its own.
    let connect = vec![SectionControlDescriptor::catalog(
        localizer,
        COMMAND,
        ControlKind::TextEntry,
        false,
        (
            pro_ids::UI_LABEL_MCP_COMMAND,
            pro_ids::UI_TOOLTIP_MCP_COMMAND,
        ),
        connection(model, ConnectFormat::Cli),
    )];

    let mut controls = vec![status];
    controls.extend(
        [
            (group(pro_ids::UI_MCP_PERMISSION_TITLE), permission),
            (
                group(ids::UI_PREFERENCES_MCP_TOOLS_TITLE),
                tools.into_iter().collect::<Vec<_>>(),
            ),
            (group(pro_ids::UI_MCP_CONNECT_TITLE), connect),
        ]
        .into_iter()
        .flat_map(|(group, rows)| {
            rows.into_iter()
                .map(move |control| control.in_group(&group))
        }),
    );
    controls
}

/// The catalog id of the group that offers the tools of the agent.
const TOOLS: tessera_i18n::Message = ids::UI_PREFERENCES_MCP_TOOLS_TITLE;

/// The catalog id of the group of the saved names this build does not know.
const UNKNOWN: tessera_i18n::Message = pro_ids::UI_MCP_TOOLS_UNKNOWN;

/// The catalog id of the group that holds the command that connects an agent.
const CONNECT: tessera_i18n::Message = pro_ids::UI_MCP_CONNECT_TITLE;

/// The catalog id of the title of the command.
const LABEL: tessera_i18n::Message = pro_ids::UI_LABEL_MCP_COMMAND;

/// The id of the page under `content`; every node of the page hangs from it.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SECTION.id())
}

/// The row of the tools scope under the page `page`: the card of the tools group holds it.
fn scope_row(page: &NodeId) -> NodeId {
    page.keyed("group", TOOLS.as_str())
        .child("card")
        .keyed("row", ControlId::McpToolsScope.id())
}

/// The id of the group of tool boxes under `content`: it hangs from the row of the scope, under
/// its radios, and exists only while the reader chose the tools.
pub fn tools_id(content: &NodeId) -> NodeId {
    scope_row(&page_id(content)).child("tools")
}

/// The id of the row of the command under `content` that connects an agent.
fn command_row(page: &NodeId) -> NodeId {
    page.keyed("group", CONNECT.as_str())
        .child("card")
        .keyed("row", COMMAND)
}

/// The id of the line that holds the command and its copy button under `content`.
pub fn command_line_id(content: &NodeId) -> NodeId {
    command_row(&page_id(content)).child("line")
}

/// The connection snippet format selected in the Connect card.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ConnectFormat {
    /// The CLI command (`tessera mcp`).
    #[default]
    Cli,
    /// The `mcpServers` JSON configuration snippet.
    Json,
}

/// What the page shows and copies to connect an agent, in `format`.
pub(super) fn connection(model: &PreferencesModel, format: ConnectFormat) -> String {
    let pane: AgentsPaneModel = page_state(model, SECTION);
    match format {
        ConnectFormat::Cli => pane.cli(),
        ConnectFormat::Json => pane.json(),
    }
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
fn undo_reason(model: &PreferencesModel) -> Option<TextRef> {
    (model.general.mcp_undo_count == 0).then(|| TextRef::new(pro_ids::UI_MCP_UNDO_NOTHING))
}

/// The Activity & Undo card containing the reversible snapshot count and undo button.
fn activity_card(content: &NodeId, model: &PreferencesModel) -> TreeNode {
    let page = page_id(content);
    let group = page.keyed("group", "ui-mcp-activity-title");
    let card = group.child("card");
    let row = card.keyed("row", "undo");
    let copy = row.child("copy");
    let snapshots = TextArg::Count(i64::try_from(model.general.mcp_undo_count).unwrap_or(i64::MAX));
    let reason = undo_reason(model);
    let line = reason.clone().map(|reason| {
        TreeNode::new(copy.child("reason"), NodeKind::Note)
            .with_text(reason)
            .with_look(Look::Help)
    });
    let undo = TreeNode::new(undo_id(content), NodeKind::Button)
        .with_text(TextRef::new(ids::UI_PREFERENCES_MCP_UNDO_LAST_ACTION))
        // The press is the user's, so what agents may do now does not matter.
        .with_enabled(reason.is_none())
        .with_disabled_reason(reason)
        .with_described_by(line.iter().map(|line| line.id.clone()));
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
                )
                .with_child(
                    TreeNode::new(copy.child("snapshots"), NodeKind::Note)
                        .with_text(
                            TextRef::new(pro_ids::UI_MCP_UNDO_SNAPSHOTS).arg("count", snapshots),
                        )
                        .with_look(Look::Help),
                )
                .with_children(line),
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
pub fn page(
    content: &NodeId,
    page: &PreferencesPage,
    model: &PreferencesModel,
    integration: &IntegrationStrip,
    folds: &FoldState,
    format: ConnectFormat,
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
    tools_beside_scope(&id, &mut nodes, model, folds);
    copy_beside_command(&id, &mut nodes, model, format);
    let group = integration::group(&id, integration);
    let activity = activity_card(content, model);
    Ok(TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(nodes)
        .with_child(activity)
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

/// The strip that reports the listener (`.banner`): its icon in the colour of its level, with the
/// title and the line under it. Only a failure or a warning is a box. The page's note of the status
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
    let asks = matches!(state.level, Level::Failure | Level::Warning);
    let mut strip = TreeNode::new(id, NodeKind::Banner)
        .with_level(state.level)
        .with_look(if asks {
            Look::StatusBanner
        } else {
            Look::StatusLine
        })
        .with_symbol(state.symbol)
        .with_layout(LayoutSpec {
            align: Align::Stretch,
            gap: Some(Spacing::Tight),
            pad: asks.then_some(Spacing::Related),
            text: None,
            // `.banner strong`: the title of the banner is semibold.
            weight: Weight::Semibold,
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

/// The boxes of the tools the agent sees, in the row of the scope under its radios. They show
/// only while the reader chose the tools: with every tool the mode allows there is nothing to
/// choose. Each tool is one box (`.check.chip`), checked while the agent may see it, one group
/// of boxes per kind of tool that shares lines. The wire name of the tool is data, not copy: it
/// travels as the text of the node, which is also its accessible name, so a library draws what
/// the node says and never reads the key of the node. The line that counts what the agent sees
/// is the last node of the group.
fn tools_beside_scope(
    page: &NodeId,
    nodes: &mut [TreeNode],
    model: &PreferencesModel,
    folds: &FoldState,
) {
    let general = &model.general;
    if general.mcp_allows_every_tool() {
        return;
    }
    let Some(row) = find_mut(nodes, &scope_row(page)) else {
        return;
    };
    let tools = row.id.child("tools");
    let mut group = TreeNode::new(tools.clone(), NodeKind::Group).with_layout(LayoutSpec {
        gap: Some(Spacing::Related),
        ..LayoutSpec::of(NodeKind::Group)
    });
    let actions_id = tools.child("actions");
    let actions = TreeNode::new(actions_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            gap: Some(Spacing::Tight),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(actions_id.child("allow-read-only"), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_MCP_TOOLS_ALLOW_READ_ONLY)),
        )
        .with_child(
            TreeNode::new(actions_id.child("select-all"), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_MCP_TOOLS_SELECT_ALL)),
        );
    group.children.push(actions);
    let mut groups = McpSectionState::tool_groups(general);
    let unknown = unknown_names(general);
    if !unknown.is_empty() {
        groups.push((UNKNOWN, unknown));
    }
    for (kind, names) in groups {
        let id = tools.keyed("group", kind.as_str());
        let (badge_id, badge_tone) = if kind == ids::UI_PREFERENCES_MCP_TOOLS_CONTROL {
            (pro_ids::UI_MCP_BADGE_MUTATION, TagTone::Brand)
        } else if kind == UNKNOWN {
            (pro_ids::UI_MCP_BADGE_UNKNOWN, TagTone::Muted)
        } else {
            (pro_ids::UI_MCP_BADGE_READ, TagTone::Muted)
        };
        let mut badge = TreeNode::new(id.child("badge"), NodeKind::Info)
            .with_text(TextRef::new(badge_id))
            .with_look(Look::Tag(badge_tone));
        badge.role = Role::Label;
        let fold = Fold::new(id.clone(), TextRef::new(kind), TextRef::new(badge_id), true);
        let mut fold_node = fold.node(folds, Vec::new());
        fold_node.layout.axis = Axis::Vertical;
        fold_node.layout.gap = Some(Spacing::Tight);
        fold_node.layout.align = Align::Start;
        fold_node.children.push(badge);
        fold_node
            .children
            .extend(names.into_iter().flat_map(|tool| {
                let name = tool.tool_name();
                let allowed = general.mcp_tool_is_allowed(name);
                let chip_id = id.keyed("tool", name);
                let note_id = id.keyed("tool-description", name);
                let mut chip = TreeNode::new(chip_id, NodeKind::Chip)
                    .with_text(TextRef::verbatim(name.to_owned()))
                    .with_accessible_name(TextRef::verbatim(name.to_owned()))
                    .with_state(NodeState::Checked(allowed))
                    .with_layout(LayoutSpec {
                        text: Some(Text::Mono),
                        ..LayoutSpec::of(NodeKind::Chip)
                    });
                // The box and, under it, what the tool does.
                let mut nodes = Vec::new();
                if let Some(desc_id) = tool_description(&tool.name) {
                    chip = chip.with_described_by([note_id.clone()]);
                    nodes.push(chip);
                    nodes.push(
                        TreeNode::new(note_id, NodeKind::Note).with_text(TextRef::new(desc_id)),
                    );
                } else {
                    nodes.push(chip);
                }
                nodes
            }));
        group.children.push(fold_node);
    }
    group.children.push(
        TreeNode::new(tools.child("count"), NodeKind::Note)
            .with_text(general.mcp_tools_count())
            .with_live(Live::Polite),
    );
    row.children.push(group);
}

/// The command and its copy button on one line (`.codeline`), under the title and the line of
/// the row of the command: the command is a read-only text the reader may select, in
/// fixed-width type, and the button copies what the text holds. The line wraps, so the button
/// drops under a command too long for the window.
fn copy_beside_command(
    page: &NodeId,
    nodes: &mut [TreeNode],
    model: &PreferencesModel,
    format: ConnectFormat,
) {
    let Some(row) = find_mut(nodes, &command_row(page)) else {
        return;
    };
    let Some(entry) = row.children.pop() else {
        return;
    };
    // `.row.stack`: the title and its line (`.copy`, 2 points apart), then the command one
    // stacked gap under them.
    row.layout.axis = Axis::Vertical;
    row.layout.align = Align::Stretch;
    row.layout.title_gap = Some(Spacing::Help);
    row.layout.gap = Some(Spacing::Tight);
    let format_id = row.id.child("format");
    // The name of the segments is for a screen reader only (`.segc[aria-label]`).
    let selector = TreeNode::new(format_id.clone(), NodeKind::Group)
        .with_look(Look::Segmented)
        .with_accessible_name(TextRef::new(pro_ids::UI_MCP_CONNECT_FORMAT_LABEL))
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Tight),
            lead: Some(Spacing::Stacked),
            wrap: true,
            compact: Compact::Wrap,
            span: Span::Full,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(format_id.keyed("format", "cli"), NodeKind::Chip)
                .with_text(TextRef::new(pro_ids::UI_MCP_CONNECT_FORMAT_CLI))
                .with_state(NodeState::Checked(format == ConnectFormat::Cli)),
        )
        .with_child(
            TreeNode::new(format_id.keyed("format", "json"), NodeKind::Chip)
                .with_text(TextRef::new(pro_ids::UI_MCP_CONNECT_FORMAT_JSON))
                .with_state(NodeState::Checked(format == ConnectFormat::Json)),
        );
    let line = row.id.child("line");
    let command = TreeNode::new(line.child("command"), NodeKind::Info)
        .with_text(TextRef::new(LABEL))
        .with_state(NodeState::Text(connection(model, format)))
        .with_layout(LayoutSpec {
            size: SizeRule::AtLeast(Measure::AgentCommandMinWidth),
            text: Some(Text::Mono),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Info)
        })
        .with_look(Look::Command)
        .with_selectable(true)
        .with_described_by(entry.described_by);
    let command = match entry.anchor {
        Some(anchor) => command.with_anchor(anchor),
        None => command,
    };
    let copy = TreeNode::new(line.child("copy"), NodeKind::Button)
        .with_text(TextRef::new(pro_ids::UI_BUTTON_MCP_COPY))
        .with_read_only()
        .with_symbol(Symbol::Copy);
    row.children.push(selector);
    row.children.push(
        TreeNode::new(line, NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                gap: Some(Spacing::Related),
                lead: Some(Spacing::Related),
                wrap: true,
                compact: Compact::Wrap,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(command)
            .with_child(copy),
    );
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
        .filter(|name| !general.mcp_tools.iter().any(|tool| tool.name == **name))
        .map(|name| McpToolRow {
            name: name.clone(),
            mutates: false,
        })
        .collect()
}
