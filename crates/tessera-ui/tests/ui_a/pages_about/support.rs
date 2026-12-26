// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The space a card keeps outside its frame, on each side.
pub(crate) const CARD_MARGIN: u32 = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.card.margin;
pub(crate) const LINE_HEIGHT: u32 =
    tessera_ui::toolkit::design_values::DesignValues::text(tessera_ui::toolkit::names::Text::Body);

pub(crate) use tessera_ui_test_support::test_support::TestTable as Table;

pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

pub(crate) fn content() -> NodeId {
    window().child("content")
}

pub(crate) fn english() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

pub(crate) fn model() -> PreferencesModel {
    PreferencesModel::new(&english())
}

pub(crate) fn about(model: &PreferencesModel) -> AboutState {
    AboutState::new(model.clone(), english())
}

/// A session that reported every fact and a quiet snapshot.
pub(crate) fn reported() -> PreferencesModel {
    let mut model = model();
    model.about.ui_provider = "gtk".to_owned();
    model.about.session = tessera_ui::preferences::SessionKind::desktop(None, Some("wayland"));
    model.about.window_manager = tessera_ui::preferences::WindowManagerId::KWin;
    model.about.language = "English".to_owned();
    let mut summary = tessera_ui_test_support::adapters::quiet_summary();
    summary.layout = LayoutId::Wide;
    summary.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
    summary.managed_window_count = 4;
    model.debug.diagnostic_summary = Some(summary);
    model
}

/// A session with something to warn about: an order that diverged, a diagnostic the session
/// mapped, a shortcut the display server kept and a save that failed.
pub(crate) fn troubled() -> PreferencesModel {
    let mut model = reported();
    let summary = model
        .debug
        .diagnostic_summary
        .as_mut()
        .expect("the session reported a snapshot");
    summary.divergences = vec![DivergenceRow {
        divergence: Divergence {
            window: WindowId::new(0x42),
            kind: DivergenceKind::WrongWorkspace {
                expected: WorkspaceId::new(0),
                observed: WorkspaceId::new(2),
            },
            attempts: 3,
            exhausted: true,
        },
        app: Some("Firefox".to_owned()),
    }];
    summary.config_warnings = vec![DiagnosticRow {
        message_id: tessera_i18n::ids::UI_DEBUG_WORKSPACE_INDEX_OUT_OF_RANGE,
        args: vec![("index", "7".to_owned())],
    }];
    model.shortcuts.collisions = vec![ShortcutCollisionRow {
        command: ShortcutAction::ALL[0].action_id().to_owned(),
        accelerator: "<Alt>space".to_owned(),
        owner: "the desktop".to_owned(),
    }];
    model.debug.last_write_failure = Some("read-only file system".to_owned());
    model
}

pub(crate) fn text_of(text: &TextRef) -> String {
    let args: Vec<String> = text
        .args
        .iter()
        .map(|(name, arg)| match arg {
            TextArg::Count(count) => format!("{name}={count}"),
            TextArg::Data(data) => format!("{name}={data:?}"),
            TextArg::Shortcut(data) => format!("{name}={data:?}"),
            TextArg::Text(nested) => format!("{name}={}", text_of(nested)),
            TextArg::Lines(lines) => format!(
                "{name}=[{}]",
                lines.iter().map(text_of).collect::<Vec<_>>().join("|")
            ),
        })
        .collect();
    if args.is_empty() {
        text.id.clone()
    } else {
        format!("{}({})", text.id, args.join(", "))
    }
}

pub(crate) fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map(text_of).unwrap_or_default();
    write!(
        out,
        "{}{} {:?} {:?} {:?}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role,
        node.level
    )
    .unwrap();
    if !text.is_empty() {
        write!(out, " {text}").unwrap();
    }
    if let Some(summary) = &node.summary {
        write!(out, " | {}", text_of(summary)).unwrap();
    }
    if node.state != NodeState::None {
        write!(out, " = {:?}", node.state).unwrap();
    }
    out.push('\n');
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

pub(crate) fn tree_of(page: TreeNode) -> Tree {
    let content = TreeNode::new(content(), NodeKind::Page).with_child(page);
    let root = TreeNode::new(window(), NodeKind::Window).with_child(content);
    Tree::new(root).expect("the ids are unique and nested")
}

pub(crate) fn frames_of(tree: &Tree) -> Vec<Frame> {
    frames_in(
        tree,
        Viewport {
            size: Size {
                width: 700,
                height: 500,
            },
            compact: false,
        },
    )
}

/// The frames in a window `width` px wide, as the window the core declares would report it.
pub(crate) fn frames_in_window(tree: &Tree, width: u32) -> Vec<Frame> {
    frames_in(
        tree,
        tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.viewport(Size {
            width,
            height: 2000,
        }),
    )
}

fn frames_in(tree: &Tree, viewport: Viewport) -> Vec<Frame> {
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 120.min(limit),
            height: LINE_HEIGHT,
        },
    )
}

pub(crate) fn rect_of(frames: &[Frame], id: &NodeId) -> Rect {
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("{id} has a frame"))
        .rect
}

pub(crate) fn find<'a>(node: &'a TreeNode, id: &NodeId) -> &'a TreeNode {
    std::iter::once(node)
        .chain(node.children.iter())
        .find(|child| &child.id == id)
        .unwrap_or_else(|| panic!("{id} is declared"))
}

/// The texts of the identity card, beside its mark: the name of the application over the
/// version and one line per fact of the environment.
pub(crate) fn identity_head(card: &TreeNode) -> &TreeNode {
    find(card, &card.id.child("head"))
}

pub(crate) fn identity_texts(card: &TreeNode) -> &TreeNode {
    let head = identity_head(card);
    find(head, &head.id.child("text"))
}

/// The tag of the fact `key` under the version of the identity card.
pub(crate) fn tag_of<'a>(page: &'a TreeNode, key: &str) -> &'a TreeNode {
    let card = find(page, &page.id.keyed("card", "identity"));
    let texts = identity_texts(card);
    let chips = find(texts, &texts.id.child("chips"));
    find(chips, &chips.id.keyed("chip", key))
}

/// The group `key` of the page: a heading over what it holds.
pub(crate) fn group_of<'a>(page: &'a TreeNode, key: &str) -> &'a TreeNode {
    find(page, &page.id.keyed("group", key))
}

/// The card of rows of the group `group`.
pub(crate) fn card_of(group: &TreeNode) -> &TreeNode {
    find(group, &group.id.child("card"))
}

/// Every node of the page, parents before children.
pub(crate) fn nodes(node: &TreeNode) -> Vec<&TreeNode> {
    let mut all = vec![node];
    for child in &node.children {
        all.extend(nodes(child));
    }
    all
}

pub(crate) fn built(model: &PreferencesModel) -> TreeNode {
    page(&content(), &about(model), model)
}

pub(crate) fn every_scene() -> Vec<TreeNode> {
    let mut session = troubled();
    session.general.updates.checked = true;
    session.general.updates.available = Some("9.0.0".into());
    vec![built(&model()), built(&reported()), built(&session)]
}

/// Every message the node and its descendants name, with the arguments each one is given.
pub(crate) fn texts(node: &TreeNode, out: &mut BTreeMap<String, Vec<(&'static str, bool)>>) {
    fn nested(text: &TextRef, out: &mut BTreeMap<String, Vec<(&'static str, bool)>>) {
        let args = text
            .args
            .iter()
            .map(|(name, arg)| (*name, matches!(arg, TextArg::Count(_))))
            .collect();
        out.insert(text.id.clone(), args);
        for (_, arg) in &text.args {
            if let TextArg::Text(inner) = arg {
                nested(inner, out);
            }
        }
    }
    for text in node
        .text
        .iter()
        .chain(node.options.iter().map(|option| &option.text))
    {
        nested(text, out);
    }
    for child in &node.children {
        texts(child, out);
    }
}

/// The integration of a session that offers one, in `state`.
pub(crate) struct Probe(pub(crate) IntegrationState);

impl IntegrationProvider for Probe {
    fn status(&self) -> IntegrationStatus {
        IntegrationStatus {
            kind: IntegrationKind::new(
                tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
                tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
                tessera_i18n::ids::UI_SECTION_INTEGRATION,
            ),
            state: self.0.clone(),
            location: "/home/reader/.local/share/gnome-shell/extensions".to_owned(),
        }
    }

    fn apply(&self, _confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
        Ok(IntegrationOutcome::Removed {
            cleanup_failures: Vec::new(),
        })
    }
}

/// `model` with an integration the session offers, absent from the system.
pub(crate) fn offering(mut model: PreferencesModel) -> PreferencesModel {
    model.debug.integration = Some(IntegrationHandle::new(Arc::new(Probe(
        IntegrationState::Absent,
    ))));
    model
}

/// `model` with a backend that claims no operation: no window manager is reached.
pub(crate) fn unreached(mut model: PreferencesModel) -> PreferencesModel {
    model.debug.backend = Some(BackendFacts {
        id: "gnome-wayland".to_owned(),
        experimental: true,
        capabilities: vec![("move-window".to_owned(), "unavailable")],
    });
    assert!(!model.debug.window_manager_reachable());
    model
}

/// The parts of the page under its head, in the order it stacks them.
pub(crate) fn parts(page: &TreeNode) -> Vec<NodeId> {
    let head = tessera_ui::preferences::pages::shell::page_head_id(&page.id);
    assert_eq!(page.children[0].id, head, "the page starts with its head");
    page.children[1..]
        .iter()
        .map(|node| node.id.clone())
        .collect()
}

/// Where a part of the page stands, among the parts.
pub(crate) fn at(page: &TreeNode, id: &NodeId) -> usize {
    parts(page)
        .iter()
        .position(|part| part == id)
        .unwrap_or_else(|| panic!("{id} is a part of the page"))
}
