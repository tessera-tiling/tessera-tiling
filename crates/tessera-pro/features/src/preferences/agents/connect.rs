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
pub(super) fn append(page: &NodeId, nodes: &mut [TreeNode], model: &PreferencesModel) {
    let loc = model.localizer();
    let agents = &model.general.agent_activity.agents;
    let here = agents
        .iter()
        .filter(|a| a.connected)
        .map(|a| name(&loc, &a.name))
        .collect::<Vec<_>>();
    let title = if here.is_empty() {
        loc.text("ui-mcp-none-connected")
    } else {
        loc.text_with(
            "ui-mcp-connected",
            &tessera_i18n::fluent_args!["names"=>here.join(", ")],
        )
    };
    let detail = if agents.is_empty() {
        loc.text("ui-mcp-choose")
    } else {
        let mut lines = agents
            .iter()
            .filter(|a| !a.connected)
            .map(|a| {
                let args =
                    tessera_i18n::fluent_args!["name"=>name(&loc,&a.name),"time"=>ago(&loc,a.seen)];
                loc.text_with("ui-mcp-away", &args)
            })
            .collect::<Vec<_>>();
        lines.push(loc.text("ui-mcp-reported"));
        lines.join(" ")
    };

    let id = page.keyed("group", "ui-mcp-permission-title").child("card");
    if let Some(card) = find_mut(nodes, &id) {
        let row = id.keyed("row", "connect");
        let button = TreeNode::new(row.child("connect"), NodeKind::Button);
        let button = if agents.is_empty() {
            button.with_prominent()
        } else {
            button
        };
        card.children.push(
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_look(Look::FormRow)
                .with_anchor("agents.connect")
                .with_child(subjects::copy(
                    &row,
                    TextRef::verbatim(title),
                    TextRef::verbatim(detail),
                    None,
                ))
                .with_child(button.with_text(subjects::label(if agents.is_empty() {
                    "ui-mcp-connect-button"
                } else {
                    "ui-mcp-another"
                }))),
        );
    }
}

pub(super) fn name(loc: &Localizer, value: &str) -> String {
    if value.is_empty() {
        loc.text("ui-mcp-unnamed")
    } else {
        value.to_owned()
    }
}
pub(super) fn ago(loc: &Localizer, at: std::time::Instant) -> String {
    let minutes = at.elapsed().as_secs() / 60;
    if minutes == 0 {
        loc.text("ui-mcp-now")
    } else {
        loc.text_with(
            "ui-mcp-minutes",
            &tessera_i18n::fluent_args!["count"=>minutes],
        )
    }
}
#[derive(Default)]
pub(crate) struct Sheet {
    opened: u64,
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
        let os = Platform::from_os(std::env::consts::OS).unwrap_or(Platform::Linux);
        self.show_on(os, model);
    }
    fn show_on(&mut self, os: Platform, model: &PreferencesModel) {
        let pane: AgentsPaneModel = page_state(model, SECTION);
        let guide = self.client.guide(&pane, os, self.json);
        let refused = guide.text.is_none();
        self.text = guide.text.unwrap_or_default();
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
        let mut children = vec![choices];
        if !refused {
            children.push(line("first", format!("1. {}", loc.text(guide.first))));
        }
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
        let log = &model.general.agent_activity;
        if self.tree.is_none() {
            self.opened = log.joins;
        }
        if refused {
            let reason = line("refused", loc.text("ui-mcp-path-refused"));
            children.push(reason.with_live(Live::Polite));
        } else {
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
            let wait = if log.joins != self.opened
                && log
                    .agents
                    .iter()
                    .any(|a| a.connected && a.name == log.latest)
            {
                loc.text_with(
                    "ui-mcp-arrived",
                    &tessera_i18n::fluent_args!["name"=>name(&loc,&log.latest)],
                )
            } else {
                let mut line = loc.text("ui-mcp-wait");
                if let Some(check) = guide.check {
                    line.push_str(&format!(" {} {check}", loc.text("ui-mcp-check")));
                }
                line
            };
            children.push(line("wait", wait).with_live(Live::Polite));
        }
        children.push(
            TreeNode::new(root.child("done"), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_BUTTON_CLOSE)),
        );
        self.tree = Tree::whole(dialogs::sheet(
            &window_id(),
            "connect-agent",
            TextRef::new(pro_ids::UI_MCP_CONNECT_TITLE),
            children,
        ));
        if self.tree.is_none() {
            self.focus = None;
            self.text.clear();
        }
    }
}

#[test]
fn a_refused_path_shows_the_reason_and_nothing_to_copy() {
    crate::i18n::register();
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    let pane = AgentsPaneModel {
        program: r"C:\My $Apps\tessera.exe".into(),
    };
    tessera_ui::extension::set_page_state(&mut model, SECTION, &pane);
    model.general.agent_activity.joins = 3;
    for (client, json, refused) in [
        (Client::Claude, false, true),
        (Client::Codex, false, true),
        (Client::Other, false, true),
        (Client::Other, true, false),
        (Client::Desktop, false, false),
    ] {
        let mut sheet = Sheet {
            client,
            json,
            ..Sheet::default()
        };
        sheet.show_on(Platform::Windows, &model);
        let tree = sheet.tree.as_ref().unwrap();
        let has = |name| tree.nodes().any(|n| n.id.name() == Some(name));
        assert_eq!(has("refused"), refused);
        for name in ["first", "command", "copy", "next", "wait"] {
            assert_eq!(has(name), !refused, "{name}");
        }
        assert!(has("clients") && has("done"));
        assert_eq!(sheet.text.is_empty(), refused);
        // An agent that joined before the sheet opened is no answer to a later choice.
        assert_eq!(sheet.opened, 3);
    }
}
