// SPDX-License-Identifier: Elastic-2.0
use super::*;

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
pub(super) fn strip_of_listener(page: &NodeId, nodes: &mut [TreeNode], state: &McpSectionState) {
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
pub(super) fn tools_beside_scope(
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
pub(super) fn copy_beside_command(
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
