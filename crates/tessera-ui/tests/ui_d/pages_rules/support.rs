// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) const PAGE: u32 = tessera_ui::toolkit::design_values::DesignValues::spacing(
    tessera_ui::toolkit::names::Spacing::Page,
);
pub(crate) const SECTION: u32 = tessera_ui::toolkit::design_values::DesignValues::spacing(
    tessera_ui::toolkit::names::Spacing::Section,
);
pub(crate) const TIGHT: u32 = tessera_ui::toolkit::design_values::DesignValues::spacing(
    tessera_ui::toolkit::names::Spacing::Tight,
);
pub(crate) const RADIO_HEIGHT: u32 = 22;

pub(crate) use tessera_ui_test_support::test_support::TestTable as Table;

pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

pub(crate) fn content() -> NodeId {
    window().child("content")
}

/// A pick by click that answers at once; the tree only needs to know there is one.
pub(crate) struct Clicker;

impl WindowPicker for Clicker {
    fn begin(
        &self,
        done: Box<dyn FnOnce(ClickPickOutcome)>,
    ) -> Result<(), tessera_ui::PickStartError> {
        done(ClickPickOutcome::Cancelled);
        Ok(())
    }

    fn cancel(&self) {}
}

pub(crate) fn firefox() -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class("org.mozilla.firefox"),
        app: "org.mozilla.firefox".to_owned(),
        app_name: Some("Firefox".to_owned()),
        instance: "navigator".to_owned(),
        title: Some("Mozilla Firefox".to_owned()),
        size: None,
        placement: None,
        workspace: None,
    }
}

pub(crate) fn untitled_firefox() -> OpenWindowRow {
    OpenWindowRow {
        title: None,
        ..firefox()
    }
}

/// What a session of the rules page is built over.
pub(crate) struct Setup {
    pub(crate) areas: bool,
    /// Whether the session holds two rules that name a workspace.
    pub(crate) area_rules: bool,
    pub(crate) windows: Vec<OpenWindowRow>,
    pub(crate) picker: bool,
    pub(crate) titles: Vec<String>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            areas: true,
            area_rules: true,
            windows: vec![firefox()],
            picker: true,
            titles: Vec::new(),
        }
    }
}

impl Setup {
    pub(crate) fn model(&self, localizer: &Localizer) -> PreferencesModel {
        let mut model = PreferencesModel::new(localizer);
        model.floating.applications = vec![
            FloatingBundle {
                bundle_id: "org.gnome.Calculator".to_owned(),
                window_titles: self.titles.clone(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
            FloatingBundle {
                bundle_id: "org.gimp.Gimp".to_owned(),
                window_titles: vec!["Inbox".to_owned(), "Notes".to_owned()],
                enabled: false,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
        ];
        model.workspace_assignment_rows = ["org.mozilla.firefox", "org.slack.Slack"]
            .iter()
            .filter(|_| self.area_rules)
            .zip(0u32..)
            .map(|(id, workspace)| WorkspaceAssignmentRow {
                id: (*id).to_owned(),
                window_titles: Vec::new(),
                destination: tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(workspace),
                ),
                enabled: true,
            })
            .collect();
        model.general.workspace_assignments_unsupported = if self.areas {
            None
        } else {
            Some("no areas".to_owned())
        };
        model
    }

    pub(crate) fn session(&self) -> (RulesState, PreferencesModel) {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let model = self.model(&localizer);
        let windows = self.windows.clone();
        let picker = self
            .picker
            .then(|| Rc::new(Clicker) as Rc<dyn WindowPicker>);
        let state = RulesState::new(
            model.clone(),
            localizer,
            Rc::new(move || OpenWindows::Listed(windows.clone())),
            picker,
        );
        (state, model)
    }
}

pub(crate) fn editor_over(
    setup: &Setup,
    form: &RuleForm,
    editing: bool,
    error: Option<TextRef>,
) -> Tree {
    let (state, _) = setup.session();
    let view = EditorView {
        editing,
        error,
        ..EditorView::default()
    };
    let dialog = rule_editor::dialog(&window(), form, &state, &view);
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(dialog))
        .expect("the editor ids are unique and nested")
}

pub(crate) fn page_over(setup: &Setup, undo: bool) -> Tree {
    let (state, model) = setup.session();
    if undo {
        let ask = state.ask_remove(0).expect("a row to remove");
        state.settle(ask, &Ok(())).expect("the session accepts");
    }
    let page = rules::page(&content(), &state, &model, None, None);
    let content = TreeNode::new(content(), NodeKind::Page).with_child(page);
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(content))
        .expect("the page ids are unique and nested")
}

/// The text as a realizer shows it: nested messages resolved first.
pub(crate) fn localized(localizer: &Localizer, text: &TextRef) -> String {
    if text.args.is_empty() {
        return localizer.text(&text.id);
    }
    let mut args = FluentArgs::new();
    for (name, arg) in &text.args {
        match arg {
            TextArg::Count(count) => args.set(*name, *count),
            TextArg::Text(nested) => args.set(*name, localized(localizer, nested)),
            TextArg::Data(data) => args.set(*name, data.as_str()),
            TextArg::Shortcut(data) => args.set(*name, data.as_str()),
            TextArg::Lines(lines) => args.set(
                *name,
                lines
                    .iter()
                    .map(|line| localized(localizer, line))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        }
    }
    localizer.text_with(&text.id, &args)
}

pub(crate) fn spelled(text: &TextRef) -> String {
    let args: Vec<String> = text
        .args
        .iter()
        .map(|(name, arg)| match arg {
            TextArg::Count(count) => format!("{name}={count}"),
            TextArg::Text(inner) => format!("{name}=<{}>", spelled(inner)),
            TextArg::Data(data) => format!("{name}={data:?}"),
            TextArg::Shortcut(data) => format!("{name}={data:?}"),
            TextArg::Lines(lines) => format!(
                "{name}=<{}>",
                lines.iter().map(spelled).collect::<Vec<_>>().join("|")
            ),
        })
        .collect();
    if args.is_empty() {
        text.id.clone()
    } else {
        format!("{} {}", text.id, args.join(" "))
    }
}

pub(crate) fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    write!(out, "{indent}{} {:?} {:?}", node.id, node.kind, node.level).unwrap();
    if let Some(gap) = node.layout.gap {
        write!(out, " gap={gap:?}").unwrap();
    }
    if let Some(lead) = node.layout.lead {
        write!(out, " lead={lead:?}").unwrap();
    }
    if let Some(pad) = node.layout.pad {
        write!(out, " pad={pad:?}").unwrap();
    }
    if let Some(text) = &node.text {
        write!(out, " {}", spelled(text)).unwrap();
    }
    if let Some(name) = &node.accessible_name {
        write!(out, " named={}", spelled(name)).unwrap();
    }
    if node.state != NodeState::None {
        write!(out, " [{:?}]", node.state).unwrap();
    }
    if !node.enabled {
        write!(out, " [off]").unwrap();
    }
    writeln!(out).unwrap();
    for (place, option) in node.options.iter().enumerate() {
        let mark = if node.selected == Some(place) {
            '*'
        } else {
            '-'
        };
        writeln!(
            out,
            "{indent}  {mark} {} {}",
            option.key,
            spelled(&option.text)
        )
        .unwrap();
    }
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

pub(crate) fn outlined(sections: &[(&str, &Tree)]) -> String {
    let mut out = String::new();
    for (name, tree) in sections {
        writeln!(out, "== {name}").unwrap();
        outline(tree.root(), 0, &mut out);
    }
    out
}

pub(crate) fn frames_of(tree: &Tree) -> Vec<Frame> {
    let viewport = Viewport {
        size: Size {
            width: 700,
            height: 900,
        },
        compact: false,
    };
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            let height = match node.kind {
                NodeKind::Radio => RADIO_HEIGHT,
                NodeKind::Entry | NodeKind::Choice | NodeKind::Button => 32,
                _ => 20,
            };
            Size {
                width: 160.min(limit),
                height,
            }
        },
    )
}

pub(crate) fn frame_of<'a>(frames: &'a [Frame], id: &NodeId) -> &'a Frame {
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("{id} has a frame"))
}

pub(crate) fn dialog_id() -> NodeId {
    window().keyed("dialog", "rule-editor")
}

pub(crate) fn ids_of(tree: &Tree) -> BTreeSet<String> {
    tree.nodes().map(|node| node.id.to_string()).collect()
}

pub(crate) fn has(tree: &Tree, suffix: &str) -> bool {
    ids_of(tree).iter().any(|id| id.ends_with(suffix))
}

pub(crate) fn edited(setup: &Setup) -> RuleForm {
    let (state, _) = setup.session();
    RuleForm::from_rule(&state.exception_rows()[0])
}

pub(crate) fn with_title() -> Setup {
    Setup {
        titles: vec![literal_title_pattern("Inbox")],
        ..Setup::default()
    }
}

pub(crate) fn written_by_hand() -> Setup {
    Setup {
        titles: vec!["^Doc.*s$".to_owned()],
        ..Setup::default()
    }
}

pub(crate) fn reference_node(setup: &Setup) -> TreeNode {
    editor_over(setup, &RuleForm::default(), false, None)
        .root()
        .children[0]
        .clone()
}

pub(crate) fn node_of<'a>(tree: &'a Tree, id: &NodeId) -> &'a TreeNode {
    tree.get(id).unwrap_or_else(|| panic!("{id} exists"))
}

pub(crate) fn match_states(tree: &Tree) -> Vec<NodeState> {
    let matches = dialog_id().child("when").child("match");
    ["app", "contains", "exact"]
        .iter()
        .map(|key| node_of(tree, &matches.keyed("option", *key)).state.clone())
        .collect()
}

pub(crate) fn announced(page: &RulesPageState) -> Option<&str> {
    page.announcement().map(|text| text.id.as_str())
}

/// The page of the default setup with the small-window rule as `(float, limit)`.
pub(crate) fn page_with_small_windows(float: bool, limit: u32) -> (Tree, PreferencesModel) {
    let (state, mut model) = Setup::default().session();
    model.floating.float_small_windows = float;
    model.floating.small_window_threshold = limit;
    let page = rules::page(&content(), &state, &model, None, None);
    let content = TreeNode::new(content(), NodeKind::Page).with_child(page);
    let tree = Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(content))
        .expect("the page ids are unique and nested");
    (tree, model)
}
