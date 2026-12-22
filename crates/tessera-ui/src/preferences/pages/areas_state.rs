// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the "Areas and windows" page: the windows the session reports, the
//! filter, the search, the selection, the monitor tab and the last move with its undo, plus
//! the tree built from all of it.
//!
//! It is the one place the input of the page lands: a peer sends what the user did to a node
//! ([`UiEvent::Control`](crate::toolkit::event::UiEvent)), the state decides the move, the
//! layout write or the filter, asks the session and builds the tree again. A library keeps no
//! value of its own and never reads a native control back.

use super::areas::{self, MonitorTabs};
use super::awaiting::Awaiting;
use super::cards;
use super::driver::PageEffect;
use super::state::Escape;
use crate::preferences::edit::{Edit, follow_change};
use crate::preferences::{
    AreaFilter, AreaMoveOutcome, AreasState, ChangeFailure, LAYOUT_ENTRIES, MoveStep,
    OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel,
};
use crate::toolkit::component::{NodeKind, NodeState, TextRef, Tree};
use crate::toolkit::id::NodeId;

/// Reads the session: the confirmed model and the windows open now.
pub type AreasSnapshot = Box<dyn Fn() -> (PreferencesModel, OpenWindows)>;

/// What the page asks the window for, beyond a change of the configuration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AreasRequest {
    /// Open the rule editor for the application of the row the user acted on, with the title
    /// of its window (empty when the window has none).
    CreateRule { app: String, title: String },
}

/// The "Areas and windows" page under `parent`, with the state it shows.
pub struct AreasPageState {
    pub(super) running: bool,
    pub(super) result: Option<crate::IntegrationResult>,
    parent: NodeId,
    awaiting: Awaiting<Self>,
    snapshot: AreasSnapshot,
    model: PreferencesModel,
    state: AreasState,
    tabs: MonitorTabs,
    /// Why the session listed no window, `None` when it listed (the list may be empty).
    unavailable: Option<TextRef>,
    /// The last move, while the page still reports it.
    moved: Option<AreaMoveOutcome>,
    toast_revision: u64,
    /// The card filter and context area shown before a followed move, which its undo shows again.
    undo_view: Option<(AreaFilter, Option<u32>)>,
    focus_return: Option<NodeId>,
    /// The control the toolkit last said holds the keyboard focus.
    focused: Option<NodeId>,
    tree: Tree,
}

impl AreasPageState {
    /// The page as the session's `snapshot` has it.
    pub fn new(parent: NodeId, snapshot: AreasSnapshot) -> Self {
        let (model, windows) = snapshot();
        let unavailable = areas::unavailable(&windows);
        let (state, tabs) = load(&model, &rows_of(windows));
        let tree = build(&parent, &state, &model, &tabs, unavailable.clone(), None);
        Self {
            running: false,
            result: None,
            parent,
            awaiting: Awaiting::default(),
            snapshot,
            model,
            state,
            tabs,
            unavailable,
            moved: None,
            toast_revision: 0,
            undo_view: None,
            focus_return: None,
            focused: None,
            tree,
        }
    }

    /// The tree the library realizes: the page node with everything under it.
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The node that takes the focus after the last input: after an undo, which takes its
    /// button away, the pop-up of the first window put back, or the search field when that
    /// window is not listed. The next input replaces it. `None`: the focus stays where it is.
    pub const fn focus_return(&self) -> Option<&NodeId> {
        self.focus_return.as_ref()
    }

    /// The toolkit says the control `node` holds the keyboard focus.
    pub fn focused(&mut self, node: &NodeId) {
        self.focused = Some(node.clone());
    }

    /// The active move notice and its generation.
    pub fn toast_deadline(&self) -> Option<(u64, std::time::Duration)> {
        let id = areas::page_id(&self.parent).keyed("toast", "moved");
        self.tree
            .get(&id)
            .map(|node| (self.toast_revision, super::notices::lifetime(node)))
    }

    /// Expires the move notice without undoing the move.
    pub fn expire_toast(&mut self) {
        self.moved = None;
        self.state.forget_undo();
        self.undo_view = None;
        self.rebuild();
    }

    /// The windows the page lists and the model it draws, read from the session again. The
    /// filter, the search and the selection of windows still open stay as they are.
    pub fn session_changed(&mut self) {
        let (model, windows) = (self.snapshot)();
        self.unavailable = areas::unavailable(&windows);
        self.model = model;
        self.state.refresh(&rows_of(windows));
        self.tabs = tabs_of(&self.model, &self.state, self.tabs.current);
        self.rebuild();
    }

    /// Escape on the page: a search text is dropped, and the answer is the search field the
    /// library refreshes, so it shows the empty text. With no search left the answer is
    /// [`Escape::Pass`], and the window closes.
    pub fn on_escape(&mut self) -> Escape {
        if self.state.query().is_empty() {
            return Escape::Pass;
        }
        self.state.set_query("");
        self.rebuild();
        Escape::Refresh(areas::page_id(&self.parent).child("head").child("search"))
    }

    /// Selects the monitor at `(x, y)` inside a `width` x `height` topology preview.
    pub fn click_topology(&mut self, x: f64, y: f64, width: f64, height: f64) -> Option<u32> {
        let topo = areas::topology_model(&self.tabs, &self.model);
        let id = topo.monitor_at(x, y, width, height)?;
        self.tabs.current = Some(id);
        self.rebuild();
        Some(id)
    }

    /// What the user did to the node `node` of the page. An input that does not fit the node
    /// changes nothing. The tree shows the result; a change goes to the session as a
    /// [`PageEffect::Submit`] and its answer comes back through
    /// [`change_answered`](Self::change_answered), and a row that asks for a rule comes back
    /// as the request to open its editor.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        self.focus_return = None;
        let page = areas::page_id(&self.parent);
        if input == Edit::Press && self.tree.get(node).is_some() {
            if *node == super::integration::group_id(&page).child("close") {
                self.result = None;
                self.rebuild();
                return vec![PageEffect::Realize];
            }
            if let Some(action) = super::integration::action_of(&page, node) {
                return super::integration::ask(&self.model, action, self.running);
            }
        }
        let asked = self.dispatch(node, input);
        self.rebuild();
        let mut effects = vec![PageEffect::Realize];
        effects.extend(asked);
        effects
    }

    /// The session answered a change this page asked for: the page shows what it came to.
    pub fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        self.focus_return = None;
        match self.awaiting.answered(change) {
            Some(then) => then(self, outcome.clone()),
            None => Vec::new(),
        }
    }

    /// Asks for `change`, then reads the model again once the session took it.
    fn follow(&mut self, change: PreferencesChange) -> Vec<PageEffect> {
        vec![self.awaiting.ask(change, |state, outcome| {
            if outcome.is_ok() {
                let (model, _) = (state.snapshot)();
                state.model = model;
            }
            state.rebuild();
            vec![PageEffect::Realize]
        })]
    }

    fn dispatch(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let page = areas::page_id(&self.parent);
        if *node == page.child("head").child("search") {
            if let Edit::Text(query) = input {
                self.state.set_query(&query);
            }
            return Vec::new();
        }
        let selection = page.child("selection");
        if *node == selection.child("clear") && input == Edit::Press {
            self.state.clear_selection();
            return Vec::new();
        }
        if *node == page.keyed("toast", "moved").child("action") && input == Edit::Press {
            return match self.state.take_undo() {
                Some(plan) => self.send(plan, true),
                None => Vec::new(),
            };
        }
        if *node == selection.child("move")
            && let Edit::Choice(index) = input
            && let Some(to) = self.chosen(node, index)
        {
            self.state.set_destination(Some(to));
            let plan = self.state.plan_move();
            return self.send(plan, false);
        }
        if let Some(control) = areas::follow_control(node)
            && let Edit::Toggle(on) = input
            && self.tree.get(node).is_some_and(|node| {
                node.kind == NodeKind::Switch
                        && node.enabled
                        // A value the switch shows already is no change (a toolkit reports the
                        // value the tree wrote back to it).
                        && node.state != NodeState::Checked(on)
            })
            && let Some(change) = follow_change(control, on)
        {
            return self.follow(change);
        }
        if *node == page.child("monitors").child("monitor-scope") && input == Edit::Press {
            if self.tabs.monitors.len() > 1 {
                let next = match self.tabs.current {
                    Some(cur) => {
                        let pos = self
                            .tabs
                            .monitors
                            .iter()
                            .position(|(id, _)| *id == cur)
                            .unwrap_or(0);
                        self.tabs.monitors[(pos + 1) % self.tabs.monitors.len()].0
                    }
                    None => self.tabs.monitors[0].0,
                };
                self.tabs.current = Some(next);
            }
            return Vec::new();
        }
        if let Some(monitor) = node.key("monitor") {
            if input == Edit::Press
                && let Ok(id) = monitor.parse()
                && self.tabs.monitors.iter().any(|(output, _)| *output == id)
            {
                self.tabs.current = Some(id);
            }
            return Vec::new();
        }
        if let Some(card) = node.key("card") {
            return self.on_card(&page, node, card, input);
        }
        if let Some(row) = node.key("row") {
            return self.on_row(&page, node, row, input);
        }
        Vec::new()
    }

    /// The board: the layout pop-up of a card writes the layout of its area (or monitor), a press anywhere
    /// else on the card shows its windows.
    fn on_card(
        &mut self,
        page: &NodeId,
        node: &NodeId,
        card: &str,
        input: Edit,
    ) -> Vec<PageEffect> {
        let Ok(area) = card.parse::<u32>() else {
            return Vec::new();
        };
        if *node == cards::card_id(&page.child("board"), card).child("layout") {
            let Edit::Choice(index) = input else {
                return Vec::new();
            };
            let Some(layout) = self
                .chosen_key(node, index)
                .and_then(|action| LAYOUT_ENTRIES.iter().find(|entry| entry.action == action))
                .map(|entry| entry.id)
            else {
                return Vec::new();
            };
            // A monitor card sets the layout of its monitor, an area card the one of its area.
            let monitor = self
                .state
                .moves_to_monitors()
                .then(|| self.state.destination_name(area).map(str::to_owned))
                .flatten();
            let change =
                PreferencesChange::card_layout(&self.model, area, monitor.as_deref(), layout);
            return self.follow(change);
        }
        if input == Edit::Press {
            self.show_card(area);
        }
        Vec::new()
    }

    /// One row of the list: its switch selects the window, its pop-up moves it, its button
    /// asks for a rule.
    fn on_row(&mut self, page: &NodeId, node: &NodeId, row: &str, input: Edit) -> Vec<PageEffect> {
        let Some(window) = row
            .parse::<u64>()
            .ok()
            .map(tessera_core::layout::WindowId::new)
        else {
            return Vec::new();
        };
        let id = page.child("windows").keyed("row", row);
        if *node == id.child("says").child("select") {
            if let Edit::Toggle(_) = input {
                self.state.toggle(window);
            }
            return Vec::new();
        }
        if *node == id.child("controls").child("move")
            && let Edit::Choice(index) = input
            && let Some(to) = self.chosen(node, index)
        {
            let plan = self.state.plan_move_one(window, to);
            return self.send(plan, false);
        }
        if *node == id.child("controls").child("rule") && input == Edit::Press {
            return self
                .state
                .groups()
                .into_iter()
                .flat_map(|group| group.windows)
                .find(|listed| listed.window == window)
                .map(|listed| {
                    PageEffect::Areas(AreasRequest::CreateRule {
                        app: listed.app,
                        title: listed.title.unwrap_or_default(),
                    })
                })
                .into_iter()
                .collect();
        }
        Vec::new()
    }

    /// Shows the windows of the card `area`: in monitor mode the card is a monitor, else the
    /// area also becomes the one the strip names.
    fn show_card(&mut self, area: u32) {
        if self.state.moves_to_monitors() {
            if self.state.board().iter().any(|(id, _)| *id == area) {
                self.state.set_filter(AreaFilter::Area(area));
            }
            return;
        }
        self.state.set_context_area(area);
        if self.state.context_area() == Some(area) {
            self.state.set_filter(AreaFilter::Area(area));
        }
    }

    /// The destination the option `index` of the pop-up `node` names.
    fn chosen(&self, node: &NodeId, index: usize) -> Option<u32> {
        self.chosen_key(node, index)?.parse().ok()
    }

    /// The domain key of the option `index` of the pop-up `node`, as the tree declared it.
    fn chosen_key(&self, node: &NodeId, index: usize) -> Option<String> {
        Some(self.tree.get(node)?.options.get(index)?.key.clone())
    }

    /// Asks the session for every step of `plan`, one after the other, and records what each
    /// came to once the last is answered: a refused step does not stop the ones after it. An
    /// undo that lost no window reports nothing: the page simply shows the windows back where
    /// they were.
    fn send(&mut self, plan: Vec<MoveStep>, undo: bool) -> Vec<PageEffect> {
        if plan.is_empty() {
            return Vec::new();
        }
        self.send_step(plan, 0, Vec::new(), undo)
    }

    fn send_step(
        &mut self,
        plan: Vec<MoveStep>,
        at: usize,
        failed: Vec<tessera_core::layout::WindowId>,
        undo: bool,
    ) -> Vec<PageEffect> {
        let Some(step) = plan.get(at) else {
            self.record(&plan, &failed, undo);
            self.rebuild();
            self.focus_return = self.focus_after(&plan, undo);
            return vec![PageEffect::Realize];
        };
        let window = step.window;
        let change = if self.state.moves_to_monitors() {
            PreferencesChange::MoveWindowToMonitor {
                window,
                output: step.to,
            }
        } else {
            PreferencesChange::MoveWindowToArea {
                window,
                area: step.to,
            }
        };
        vec![self.awaiting.ask(change, move |state, outcome| {
            let mut failed = failed;
            if outcome.is_err() {
                failed.push(window);
            }
            state.send_step(plan, at + 1, failed, undo)
        })]
    }

    /// Where the focus goes once a move is answered: to the Undo of its notice when the move took
    /// away the control that held it (a control that stays keeps it), or, after the
    /// undo took that button away, to the pop-up of the first window put back (the search field
    /// when that window is not listed).
    fn focus_after(&self, plan: &[MoveStep], undo: bool) -> Option<NodeId> {
        let page = areas::page_id(&self.parent);
        let undo_button = page.keyed("toast", "moved").child("action");
        if !undo {
            let lost = self
                .focused
                .as_ref()
                .is_some_and(|focused| self.tree.get(focused).is_none());
            return (lost && self.tree.get(&undo_button).is_some()).then_some(undo_button);
        }
        plan.first()
            .map(|step| {
                page.child("windows")
                    .keyed("row", step.window.raw().to_string())
                    .child("controls")
                    .child("move")
            })
            .filter(|row| self.tree.get(row).is_some())
            .or_else(|| Some(page.child("head").child("search")))
    }

    /// What the page shows of a move whose steps were all answered.
    fn record(&mut self, plan: &[MoveStep], failed: &[tessera_core::layout::WindowId], undo: bool) {
        let outcome = self.state.record_move(plan, failed);
        if undo {
            self.state.forget_undo();
            if let Some((filter, context)) = self.undo_view.take() {
                if let Some(area) = context {
                    self.state.set_context_area(area);
                }
                self.state.set_filter(filter);
            }
        } else if outcome.failed == 0
            && outcome.moved > 0
            && self.model.general.follow_space_thrown_windows
        {
            // The page goes with the windows to where they went.
            self.undo_view = Some((self.state.filter(), self.state.context_area()));
            self.show_card(outcome.destination);
        } else {
            self.undo_view = None;
        }
        self.moved = (!undo || outcome.failed > 0).then_some(outcome);
        if self.moved.is_some() {
            self.toast_revision = self.toast_revision.wrapping_add(1);
        }
    }

    fn rebuild(&mut self) {
        let mut page = areas::page(
            &self.parent,
            &self.state,
            &self.model,
            &self.tabs,
            self.unavailable.clone(),
            self.moved.as_ref(),
        );
        super::integration::feedback_band(
            &mut page,
            &self.model,
            self.running,
            self.result.as_ref(),
        );
        self.tree = Tree::new(page).expect("unique area nodes");
    }
}

fn build(
    parent: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    tabs: &MonitorTabs,
    unavailable: Option<TextRef>,
    moved: Option<&AreaMoveOutcome>,
) -> Tree {
    Tree::new(areas::page(parent, state, model, tabs, unavailable, moved))
        .expect("the nodes of the page are unique and nested under it")
}

fn rows_of(windows: OpenWindows) -> Vec<OpenWindowRow> {
    match windows {
        OpenWindows::Listed(rows) => rows,
        OpenWindows::Unsupported | OpenWindows::Failed(_) => Vec::new(),
    }
}

/// The monitor scopes the page offers: none when cards are already monitors,
/// otherwise the offered monitors keeping `current` when it is still listed and taking the
/// first otherwise.
fn tabs_of(model: &PreferencesModel, state: &AreasState, current: Option<u32>) -> MonitorTabs {
    let monitors = if state.moves_to_monitors() {
        Vec::new()
    } else {
        model.monitor_move_targets.clone()
    };
    let current = current
        .filter(|id| monitors.iter().any(|(monitor, _)| monitor == id))
        .or_else(|| monitors.first().map(|(id, _)| *id));
    MonitorTabs { current, monitors }
}

/// The state the page opens with: its area cards (or monitors when areas cannot
/// be moved between), the selected card, move destination and monitor scope.
fn load(model: &PreferencesModel, rows: &[OpenWindowRow]) -> (AreasState, MonitorTabs) {
    let areas = model
        .workspace_layout_rows
        .iter()
        .map(|row| (row.workspace, row.name.clone()))
        .collect();
    let mut state = AreasState::new(areas, rows, model.active_workspace);
    state.use_monitors_of(model);
    let current = if state.moves_to_monitors() {
        let board = state.board();
        board
            .iter()
            .find(|(id, _)| Some(*id) == model.focused_output)
            .or_else(|| board.first())
            .map(|(id, _)| *id)
    } else {
        state.context_area()
    };
    if let Some(card) = current {
        state.set_filter(AreaFilter::Area(card));
    }
    let destination = if state.moves_to_monitors() {
        state.destinations().first().map(|(id, _)| *id)
    } else {
        state
            .areas()
            .iter()
            .map(|(area, _)| *area)
            .find(|area| Some(*area) != state.context_area())
            .or_else(|| state.context_area())
    };
    state.set_destination(destination);
    let tabs = tabs_of(model, &state, None);
    (state, tabs)
}
