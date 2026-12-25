// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

pub(crate) const CYCLE: [LayoutId; 3] = [LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized];
pub(crate) const WIDTH: &str = "layouts.min-width";

/// A session of two areas on two monitors that applies the changes the page asks for, or
/// answers `refuse` while it is set.
#[derive(Clone)]
pub(crate) struct Session {
    pub(crate) draft: Rc<RefCell<PreferencesDraft>>,
    pub(crate) refuse: Rc<RefCell<Option<ChangeFailure>>>,
    pub(crate) sent: Rc<RefCell<Vec<PreferencesChange>>>,
}

impl Session {
    pub(crate) fn new() -> Self {
        let mut draft = PreferencesDraft::for_locale("en");
        let model = &mut draft.model.preferences;
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        model.selected_layout = LayoutId::Tall;
        model.layouts.active_cycle = CYCLE.to_vec();
        model.per_workspace_layouts = true;
        model.workspace_layout_rows = vec![
            WorkspaceLayoutRow {
                workspace: 0,
                name: "Work".to_owned(),
                layout: LayoutId::Tall,
            },
            WorkspaceLayoutRow {
                workspace: 1,
                name: String::new(),
                layout: LayoutId::Wide,
            },
        ];
        model.arrangement = ArrangementChoice::IndependentPerOutput;
        model.outputs = vec!["Left".to_owned(), "Right".to_owned()];
        model.workspace_output_layouts.clear();
        Self {
            draft: Rc::new(RefCell::new(draft)),
            refuse: Rc::default(),
            sent: Rc::default(),
        }
    }

    pub(crate) fn model(&self) -> PreferencesModel {
        self.draft.borrow().model.preferences.clone()
    }

    pub(crate) fn edit(&self, change: impl FnOnce(&mut PreferencesModel)) {
        change(&mut self.draft.borrow_mut().model.preferences);
    }

    pub(crate) fn state(&self) -> Rig<LayoutsPageState<Plain>> {
        let session = self.clone();
        let on_change = Box::new(move |change: PreferencesChange| {
            session.sent.borrow_mut().push(change.clone());
            if let Some(failure) = session.refuse.borrow().clone() {
                return Err(failure);
            }
            session.edit(|model| match change {
                PreferencesChange::SelectLayout(layout) => model.selected_layout = layout,
                PreferencesChange::SetLayoutCycle(cycle) => model.layouts.active_cycle = cycle,
                PreferencesChange::SetWorkspaceLayout { workspace, layout } => {
                    for row in &mut model.workspace_layout_rows {
                        if row.workspace == workspace {
                            row.layout = layout;
                        }
                    }
                }
                PreferencesChange::SetWorkspaceOutputLayout {
                    workspace,
                    output,
                    layout,
                } => model
                    .workspace_output_layouts
                    .push((workspace, output, layout)),
                PreferencesChange::SetPerWorkspaceLayouts(on) => model.per_workspace_layouts = on,
                PreferencesChange::SetArrangement(choice) => model.arrangement = choice,
                PreferencesChange::SetMainPaneCount(count) => model.main_pane_count = count,
                PreferencesChange::SetWindowMinimumWidth(width) => {
                    model.general.window_minimum_width = width;
                }
                _ => {}
            });
            Ok(())
        });
        let session = self.clone();
        let snapshot = Box::new(move || session.draft.borrow().clone());
        let page =
            LayoutsPageState::new(content(), Rc::new(Localizer::with_locale("en")), snapshot)
                .expect("the page builds");
        Rig::new(page, on_change)
    }

    pub(crate) fn sent(&self) -> Vec<PreferencesChange> {
        self.sent.borrow().clone()
    }

    pub(crate) fn refuse_with(&self, failure: ChangeFailure) {
        *self.refuse.borrow_mut() = Some(failure);
    }
}

pub(crate) fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

pub(crate) fn page() -> NodeId {
    page_id(&content())
}

/// The row of `layout` in the cycle.
pub(crate) fn card(layout: LayoutId) -> NodeId {
    layouts::gallery_id(&page()).keyed("card", layout.key())
}

/// The card of the layout shown.
pub(crate) fn detail() -> NodeId {
    layouts::detail_id(&page())
}

/// The button of the card shown that puts its layout in use.
pub(crate) fn use_button() -> NodeId {
    detail().child("head").child("use-row").child("use")
}

/// A control of the card shown that moves its layout or takes it out of the cycle.
pub(crate) fn action(key: &'static str) -> NodeId {
    let actions = detail().child("actions");
    match key {
        "remove" => actions.child("remove"),
        key => actions.child("tools").child(key),
    }
}

/// The keys of the moves the Move menu of the card shown offers, in its order.
pub(crate) fn moves_offered(state: &LayoutsPageState<Plain>) -> Vec<String> {
    node(state, &action("move"))
        .expect("the Move menu")
        .options
        .iter()
        .map(|option| option.key.clone())
        .collect()
}

/// The choice of the Move menu of the card shown that names the move `key`.
pub(crate) fn move_choice(state: &LayoutsPageState<Plain>, key: &str) -> Edit {
    let offered = moves_offered(state);
    Edit::Choice(
        offered
            .iter()
            .position(|offered| offered == key)
            .unwrap_or_else(|| panic!("the Move menu offers {key}: {offered:?}")),
    )
}

/// The layouts of the cycle, in the order the rows of the page list them.
pub(crate) fn rows_of(state: &LayoutsPageState<Plain>) -> Vec<String> {
    node(state, &layouts::gallery_id(&page()))
        .expect("the cycle")
        .children
        .iter()
        .filter_map(|row| row.id.key("card").map(str::to_owned))
        .collect()
}

pub(crate) fn node<'a>(state: &'a LayoutsPageState<Plain>, id: &NodeId) -> Option<&'a TreeNode> {
    state.tree().get(id)
}

pub(crate) fn cycle_sent(order: &[LayoutId]) -> PreferencesChange {
    PreferencesChange::SetLayoutCycle(order.to_vec())
}

pub(crate) fn name(layout: LayoutId) -> TextArg {
    TextArg::Text(TextRef::new(tessera_ui::preferences::layout_message(
        layout,
    )))
}

/// The index of `layout` among the options of the choice `id`.
pub(crate) fn option_of(state: &LayoutsPageState<Plain>, id: &NodeId, layout: LayoutId) -> usize {
    let action = LAYOUT_ENTRIES
        .iter()
        .find(|entry| entry.id == layout)
        .expect("a known layout")
        .action;
    node(state, id)
        .expect("the choice is declared")
        .options
        .iter()
        .position(|option| option.key == action)
        .expect("the layout is offered")
}

pub(crate) fn refusal(state: &LayoutsPageState<Plain>, id: &NodeId) -> Option<TextRef> {
    node(state, id).map(|line| {
        assert_eq!(line.kind, NodeKind::Feedback);
        assert_eq!(line.level, Level::Failure);
        line.text.clone().expect("a reason")
    })
}

/// The row of the number of main windows.
pub(crate) fn count_row() -> NodeId {
    detail()
        .child("main-area")
        .keyed("row", ControlId::MainPaneCount.id())
}

/// Why the number of main windows was refused: the note under the title of its row, with its sign.
pub(crate) fn why(state: &LayoutsPageState<Plain>) -> Option<TextRef> {
    node(state, &count_row().child("reason")).map(|line| {
        assert_eq!((line.kind, line.level), (NodeKind::Note, Level::Failure));
        assert_eq!(line.symbol, Some(Symbol::Level(Level::Warning)));
        line.text.clone().expect("a reason")
    })
}

pub(crate) fn refused(reason: &str) -> TextRef {
    TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CHANGE_REFUSED)
        .arg("reason", TextArg::Data(reason.to_owned()))
}

/// The line under the row of the width, which a refused setting of the generic rows never gets.
pub(crate) fn row_line(state: &LayoutsPageState<Plain>) -> Option<TextRef> {
    state
        .tree()
        .nodes()
        .find(|node| node.kind == NodeKind::Feedback && node.id.key("row") == Some(WIDTH))
        .and_then(|line| line.text.clone())
}

pub(crate) fn width_node(state: &LayoutsPageState<Plain>) -> TreeNode {
    state
        .tree()
        .nodes()
        .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(WIDTH))
        .expect("the page holds the settings of the section")
        .clone()
}

/// The errors a page asks the window to show: none when the page shows the reason itself.
pub(crate) fn shown_errors(effects: &[PageEffect]) -> Vec<&str> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            PageEffect::ShowError(message) => Some(message.as_str()),
            _ => None,
        })
        .collect()
}
