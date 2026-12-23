// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) const TITLE: tessera_i18n::Message = tessera_i18n::ids::UI_PREFERENCES_TITLE;
pub(crate) const COUNT: tessera_i18n::Message = tessera_i18n::ids::HUD_WINDOW_COUNT;

pub(crate) fn english() -> Localizer {
    Localizer::with_locale("en")
}

pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

pub(crate) fn row(key: &str) -> NodeId {
    window().child("page").keyed("row", key)
}

pub(crate) fn switch(key: &str, count: i64) -> TreeNode {
    TreeNode::new(row(key), NodeKind::Switch)
        .with_text(TextRef::new(COUNT).arg("count", TextArg::Count(count)))
}

/// A window with one page that holds a row per `(key, count)`, in that order.
pub(crate) fn tree_of(rows: &[(&str, i64)]) -> Tree {
    let page = TreeNode::new(window().child("page"), NodeKind::Page)
        .with_children(rows.iter().map(|&(key, count)| switch(key, count)));
    let root = TreeNode::new(window(), NodeKind::Window)
        .with_text(TextRef::new(TITLE))
        .with_child(page);
    Tree::new(root).expect("the ids are unique and nested")
}

pub(crate) fn realizer() -> Realizer<RecordingFactory> {
    Realizer::new(RecordingFactory::default())
}

pub(crate) fn realize(realizer: &mut Realizer<RecordingFactory>, tree: &Tree) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
}

/// The calls made since `before` calls were seen.
pub(crate) fn since(realizer: &Realizer<RecordingFactory>, before: usize) -> Vec<Call> {
    realizer.factory().calls().split_off(before)
}

/// The id and kind of every node a first realization created, in call order.
pub(crate) fn created(realizer: &Realizer<RecordingFactory>) -> Vec<(NodeId, NodeKind)> {
    realizer
        .factory()
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Create { id, kind, .. } => Some((id, kind)),
            Call::Update { .. } => None,
            other => panic!("a first realization only creates and updates, saw {other:?}"),
        })
        .collect()
}

pub(crate) fn nodes_of(tree: &Tree) -> Vec<(NodeId, NodeKind)> {
    tree.realized_nodes(false)
        .map(|node| (node.id.clone(), node.kind))
        .collect()
}

pub(crate) fn picker(
    keys_and_texts: &[(&str, tessera_i18n::Message)],
    selected: Option<usize>,
) -> Tree {
    let choice = TreeNode::new(window().child("picker"), NodeKind::Choice).with_options(
        keys_and_texts.iter().map(|&(key, text)| ChoiceOption {
            key: key.to_owned(),
            text: TextRef::new(text),
            accessible_name: None,
        }),
        selected,
    );
    let root = TreeNode::new(window(), NodeKind::Window).with_child(choice);
    Tree::new(root).expect("the ids are unique and nested")
}

pub(crate) const SECTIONS: [(&str, tessera_i18n::Message); 2] = [
    ("rules", tessera_i18n::ids::UI_TAB_RULES),
    ("layouts", tessera_i18n::ids::UI_TAB_LAYOUTS),
];

pub(crate) fn options_of(call: &Call) -> (&[ResolvedOption], Option<usize>) {
    match call {
        Call::Create {
            options, selected, ..
        }
        | Call::Update {
            options, selected, ..
        } => (options, *selected),
        other => panic!("{other:?} carries no options"),
    }
}

pub(crate) fn texts(options: &[ResolvedOption]) -> Vec<(&str, &str)> {
    options
        .iter()
        .map(|option| (option.key.as_str(), option.text.as_str()))
        .collect()
}

/// A [`RecordingFactory`] that also keeps each node it is asked to create, to read what a
/// peer receives.
pub(crate) struct Capturing {
    pub(crate) inner: RecordingFactory,
    pub(crate) created: Rc<RefCell<Vec<ResolvedNode>>>,
}

macro_rules! capturing_methods {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.created.borrow_mut().push(node.clone());
            self.inner.$method(node)
        })*
    };
}

impl ToolkitFactory for Capturing {
    type Control = RecordingPeer;
    type Window = RecordingPeer;
    type List = RecordingPeer;
    type Card = RecordingPeer;
    type Board = RecordingPeer;
    type Dialog = RecordingPeer;
    type Toast = RecordingPeer;
    type ShortcutRecorder = RecordingPeer;
    type Search = RecordingPeer;
    type Diagram = RecordingPeer;
    type Hud = RecordingPeer;
    type Tray = RecordingPeer;
    type Notifier = RecordingPeer;

    capturing_methods! {
        window => Window,
        header => Control,
        footer => Control,
        sidebar => Control,
        nav_item => Control,
        search => Search,
        page => Control,
        group => Control,
        fold => Control,
        card => Card,
        list => List,
        list_row => Control,
        chip => Control,
        diagram => Diagram,
        preview => Diagram,
        switch => Control,
        choice => Control,
        radio => Control,
        entry => Control,
        number => Control,
        color => Control,
        button => Control,
        menu_button => Control,
        link => Control,
        note => Control,
        field_button => Control,
        feedback => Control,
        info => Control,
        banner => Control,
        table => Control,
        dialog => Dialog,
        question => Dialog,
        sheet => Dialog,
        toast => Toast,
        secondary_surface => Dialog,
        hud => Hud,
        tray_menu => Tray,
        menu_item => Control,
        notification => Notifier,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
        text_field => Control,
        separator => Control,
    }
}

pub(crate) const SIZE: NodeState = NodeState::Number(NumberState {
    value: 7,
    low: 0,
    high: 64,
    step: 1,
    draft: None,
});

pub(crate) fn number_page(error: Option<tessera_i18n::Message>) -> Tree {
    let page = window().child("page");
    let row = page.keyed("row", "tiling.padding");
    let row_node = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_child(TreeNode::new(row.child("control"), NodeKind::Number).with_state(SIZE))
        .with_children(error.map(|id| refusal(&row, TextRef::new(id))));
    let page_node = TreeNode::new(page, NodeKind::Page).with_child(row_node);
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(page_node))
        .expect("the ids are unique and nested")
}

pub(crate) fn realize_all(realizer: &mut Realizer<RecordingFactory>, tree: &Tree) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
}

pub(crate) const WINDOW_LABEL: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_WINDOW_LABEL;

pub(crate) fn labelled_tree(area: i64) -> Tree {
    let labelled = TreeNode::new(row("a"), NodeKind::Switch)
        .with_text(TextRef::new(TITLE))
        .with_accessible_name(
            TextRef::new(WINDOW_LABEL)
                .arg("app", TextArg::Data("Alacritty".into()))
                .arg("title", TextArg::Data("Notes".into()))
                .arg("area", TextArg::Count(area)),
        );
    let page = TreeNode::new(window().child("page"), NodeKind::Page).with_child(labelled);
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(page))
        .expect("the ids are unique and nested")
}

pub(crate) fn hinted_tree(accelerator: Option<&str>) -> Tree {
    let mut hinted = TreeNode::new(row("a"), NodeKind::Switch).with_text(TextRef::new(TITLE));
    if let Some(accelerator) = accelerator {
        hinted =
            hinted.with_accelerator(TrayShortcut::parse(accelerator).expect("a valid accelerator"));
    }
    let page = TreeNode::new(window().child("page"), NodeKind::Page).with_child(hinted);
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(page))
        .expect("the ids are unique and nested")
}

/// A window with one page and one button row, `shape` applied to the row.
pub(crate) fn shaped_tree(shape: impl Fn(TreeNode) -> TreeNode) -> Tree {
    let button = shape(TreeNode::new(row("a"), NodeKind::Button).with_text(TextRef::new(TITLE)));
    let page = TreeNode::new(window().child("page"), NodeKind::Page).with_child(button);
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(page))
        .expect("the ids are unique and nested")
}

/// The node the factory is handed for the row of `tree`.
pub(crate) fn handed_row(tree: &Tree) -> ResolvedNode {
    let created = Rc::new(RefCell::new(Vec::new()));
    let mut realizer = Realizer::new(Capturing {
        inner: RecordingFactory::default(),
        created: Rc::clone(&created),
    });
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
    let created = created.borrow();
    created
        .iter()
        .find(|node| node.id == row("a"))
        .cloned()
        .expect("the row was created")
}

/// Realizes `before`, then `after`: the realizer must update the row's peer and nothing else.
pub(crate) fn assert_change_updates_the_row(before: &Tree, after: &Tree) {
    let mut realizer = realizer();
    realize(&mut realizer, before);
    let seen = realizer.factory().calls().len();
    realize(&mut realizer, after);
    let calls = since(&realizer, seen);
    assert!(
        matches!(calls.as_slice(), [Call::Update { id, .. }] if *id == row("a")),
        "{calls:?}"
    );
}

/// The row with `COUNT` as its own text, to compare against what attention resolves to.
pub(crate) fn switch_text(count: i64) -> Tree {
    shaped_tree(move |node| node.with_text(TextRef::new(COUNT).arg("count", TextArg::Count(count))))
}
