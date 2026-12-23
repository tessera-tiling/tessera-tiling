// SPDX-License-Identifier: Elastic-2.0
//! One page-owned connection sheet. Copy always takes the displayed text.
use super::super::agents_pane::guide::Client;
use super::*;
use tessera_ui::Platform;
use tessera_ui::preferences::pages::dialogs::{self, window_id};
use tessera_ui::toolkit::component::Tree;

pub(crate) fn button(parent: &NodeId) -> NodeId {
    page_id(parent)
        .keyed("group", "ui-mcp-permission-title")
        .child("card")
        .keyed("row", "connect")
        .child("connect")
}
pub(super) fn append(page: &NodeId, nodes: &mut [TreeNode]) {
    let id = page.keyed("group", "ui-mcp-permission-title").child("card");
    if let Some(card) = find_mut(nodes, &id) {
        let row = id.keyed("row", "connect");
        card.children.push(
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_look(Look::FormRow)
                .with_anchor("agents.connect")
                .with_child(subjects::copy(
                    &row,
                    TextRef::new(pro_ids::UI_MCP_CONNECT_TITLE),
                    subjects::label("ui-mcp-choose"),
                    false,
                ))
                .with_child(
                    TreeNode::new(row.child("connect"), NodeKind::Button)
                        .with_prominent()
                        .with_text(subjects::label("ui-mcp-connect-button")),
                ),
        );
    }
}

#[derive(Default)]
pub(crate) struct Sheet {
    client: Client,
    json: bool,
    pub tree: Option<Tree>,
    pub focus: Option<NodeId>,
    pub text: String,
}
impl Sheet {
    pub fn close(&mut self, parent: &NodeId) {
        self.tree = None;
        self.focus = Some(button(parent));
    }
    pub fn choose(&mut self, node: &NodeId) {
        if let Some(key) = node.key("client")
            && let Some(&(client, _, _)) = Client::ALL.iter().find(|(_, id, _)| *id == key)
        {
            self.client = client;
        }
        if let Some(key) = node.key("format") {
            self.json = key == "json";
        }
        self.focus = Some(node.clone());
    }
    pub fn show(&mut self, model: &PreferencesModel) {
        let pane: AgentsPaneModel = page_state(model, SECTION);
        let guide = self.client.guide(
            &pane,
            Platform::from_os(std::env::consts::OS).unwrap_or(Platform::Linux),
            self.json,
        );
        self.text = guide.text;
        let loc = model.localizer();
        let root = dialogs::sheet_id(&window_id(), "connect-agent");
        let cards = root.child("clients");
        let mut choices = TreeNode::new(cards.clone(), NodeKind::Group)
            .with_look(Look::Carded)
            .with_text(subjects::label("ui-mcp-which"));
        for (client, key, title) in Client::ALL {
            let id = cards.keyed("client", key);
            if self.tree.is_none() && client == self.client {
                self.focus = Some(id.clone());
            }
            let name = if title.is_empty() {
                subjects::label("ui-mcp-other")
            } else {
                TextRef::verbatim(title)
            };
            choices.children.push(
                TreeNode::new(id, NodeKind::Radio)
                    .with_text(name)
                    .with_state(NodeState::Checked(client == self.client)),
            );
        }
        let line = |key, text| {
            TreeNode::new(root.child(key), NodeKind::Note).with_text(TextRef::verbatim(text))
        };
        let mut children = vec![
            choices,
            line("first", format!("1. {}", loc.text(guide.first))),
        ];
        if self.client == Client::Other {
            let id = root.child("format");
            let mut formats = TreeNode::new(id.clone(), NodeKind::Group)
                .with_look(Look::Segmented)
                .with_accessible_name(TextRef::new(pro_ids::UI_MCP_CONNECT_FORMAT_LABEL))
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    ..LayoutSpec::of(NodeKind::Group)
                });
            for (key, label, json) in [
                ("cli", pro_ids::UI_MCP_CONNECT_FORMAT_CLI, false),
                ("json", pro_ids::UI_MCP_CONNECT_FORMAT_JSON, true),
            ] {
                formats.children.push(
                    TreeNode::new(id.keyed("format", key), NodeKind::Chip)
                        .with_state(NodeState::Checked(self.json == json))
                        .with_text(TextRef::new(label)),
                );
            }
            children.push(formats);
        }
        if let Some(file) = guide.file {
            children.push(line("file", file.to_owned()).with_selectable(true));
        }
        children.push(
            TreeNode::new(root.child("command"), NodeKind::Info)
                .with_text(TextRef::verbatim(self.text.clone()))
                .with_state(NodeState::Text(self.text.clone()))
                .with_look(Look::Command)
                .with_selectable(true)
                .with_layout(LayoutSpec {
                    wrap: true,
                    text: Some(Text::Mono),
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        );
        children.push(
            TreeNode::new(root.child("copy"), NodeKind::Button)
                .with_text(TextRef::new(pro_ids::UI_BUTTON_MCP_COPY))
                .with_prominent(),
        );
        if self.text.starts_with('{') {
            children.push(line("keep", loc.text("ui-mcp-keep-others")));
        }
        children.push(line("next", format!("2. {}", loc.text(guide.next))));
        if let Some(check) = guide.check {
            children.push(line(
                "check",
                format!("{} {check}", loc.text("ui-mcp-check")),
            ));
        }
        children.push(
            TreeNode::new(root.child("done"), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_BUTTON_CLOSE)),
        );
        self.tree = Some(
            Tree::new(dialogs::sheet(
                &window_id(),
                "connect-agent",
                TextRef::new(pro_ids::UI_MCP_CONNECT_TITLE),
                children,
            ))
            .expect("unique connection steps"),
        );
    }
}
