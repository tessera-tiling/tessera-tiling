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
use super::areas::{Bindings, Message};
use super::awaiting::Awaiting;
use super::driver::PageEffect;
use super::state::Escape;
use super::unsaved::UnsavedInputs;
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
    pub(super) change: super::integration::Change,
    parent: NodeId,
    awaiting: Awaiting<Self>,
    snapshot: AreasSnapshot,
    /// The model as the session last held it.
    saved: PreferencesModel,
    /// The model the page draws: `saved` with the values the session could not write.
    pub(super) model: PreferencesModel,
    unsaved: UnsavedInputs,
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
    bindings: Bindings,
}

impl AreasPageState {
    /// The page as the session's `snapshot` has it.
    pub fn new(parent: NodeId, snapshot: AreasSnapshot) -> Self {
        let (model, windows) = snapshot();
        let unavailable = areas::unavailable(&windows);
        let (state, tabs) = load(&model, &rows_of(windows));
        let change = super::integration::Change::default();
        let (tree, bindings) = build(
            &parent,
            &state,
            &model,
            &tabs,
            unavailable.clone(),
            None,
            &change,
        );
        Self {
            change,
            parent,
            awaiting: Awaiting::default(),
            snapshot,
            saved: model.clone(),
            model,
            unsaved: UnsavedInputs::default(),
            state,
            tabs,
            unavailable,
            moved: None,
            toast_revision: 0,
            undo_view: None,
            focus_return: None,
            focused: None,
            tree,
            bindings,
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
        self.take(model);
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
        if let Some(then) = self.awaiting.answered(change) {
            return then(self, outcome.clone());
        }
        match self.unsaved.retried(change) {
            Some(node) => self.settle(change, &node, outcome),
            None => Vec::new(),
        }
    }

    /// Asks for the `change` of the control `node`.
    fn follow(&mut self, node: &NodeId, change: PreferencesChange) -> Vec<PageEffect> {
        let (asked, node) = (change.clone(), node.clone());
        vec![self.awaiting.ask(change, move |state, outcome| {
            state.settle(&asked, &node, &outcome)
        })]
    }

    /// The control `node` shows what the session has now, or the value it could not write.
    fn settle(
        &mut self,
        change: &PreferencesChange,
        node: &NodeId,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        self.unsaved.answered(node, change, outcome);
        let (model, _) = (self.snapshot)();
        self.take(model);
        self.rebuild();
        vec![PageEffect::Realize]
    }

    /// The page draws `saved`, the model of the session, with the values it could not write.
    fn take(&mut self, saved: PreferencesModel) {
        self.model = self.unsaved.refresh(&mut self.saved, saved);
    }

    pub(crate) fn has_message(&self, id: &NodeId) -> bool {
        self.bindings.0.contains_key(id)
    }
    fn dispatch(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let Some(message) = self.bindings.0.get(node).copied() else {
            return Vec::new();
        };
        let press = input == Edit::Press;
        match message {
            Message::Search => {
                if let Edit::Text(query) = input {
                    self.state.set_query(&query);
                }
            }
            Message::Clear => {
                if press {
                    self.state.clear_selection();
                }
            }
            Message::Undo => {
                if press && let Some(plan) = self.state.take_undo() {
                    return self.send(plan, true);
                }
            }
            Message::Move => {
                if let Edit::Choice(index) = input
                    && let Some(to) = self.chosen(node, index)
                {
                    self.state.set_destination(Some(to));
                    return self.send(self.state.plan_move(), false);
                }
            }
            Message::Follow(control) => {
                if let Edit::Toggle(on) = input
                    && self.tree.get(node).is_some_and(|node| {
                        node.kind == NodeKind::Switch
                            && node.enabled
                            && node.state != NodeState::Checked(on)
                    })
                    && let Some(change) = follow_change(control, on)
                {
                    return self.follow(node, change);
                }
            }
            Message::Integration(action) => {
                if press {
                    return self.change.ask(&self.model, action);
                }
            }
            Message::CloseIntegration => {
                if press {
                    self.change.result = None;
                }
            }
            Message::CycleMonitor => {
                if press {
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
            }

            Message::Monitor(id) => {
                if press && self.tabs.monitors.iter().any(|(output, _)| *output == id) {
                    self.tabs.current = Some(id);
                }
            }
            Message::Show(area) => {
                if press {
                    self.show_card(area);
                }
            }
            Message::Layout(area) => {
                if let Edit::Choice(index) = input {
                    let Some(layout) = self
                        .chosen_key(node, index)
                        .and_then(|action| {
                            LAYOUT_ENTRIES.iter().find(|entry| entry.action == action)
                        })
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
                    let change = PreferencesChange::card_layout(
                        &self.model,
                        area,
                        monitor.as_deref(),
                        layout,
                    );
                    return self.follow(node, change);
                }
            }

            Message::Select(window) => {
                if let Edit::Toggle(_) = input {
                    self.state.toggle(window);
                }
            }
            Message::MoveOne(window) => {
                if let Edit::Choice(index) = input
                    && let Some(to) = self.chosen(node, index)
                {
                    let plan = self.state.plan_move_one(window, to);
                    return self.send(plan, false);
                }
            }
            Message::Rule(window) => {
                if press {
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
            }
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
        failed: Vec<(tessera_core::layout::WindowId, String)>,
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
            if let Err(failure) = outcome {
                failed.push((window, failure.message().to_owned()));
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
    fn record(
        &mut self,
        plan: &[MoveStep],
        failed: &[(tessera_core::layout::WindowId, String)],
        undo: bool,
    ) {
        let windows: Vec<_> = failed.iter().map(|(window, _)| *window).collect();
        let mut outcome = self.state.record_move(plan, &windows);
        outcome.reason = failed.first().map(|(_, reason)| reason.clone());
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
        (self.tree, self.bindings) = build(
            &self.parent,
            &self.state,
            &self.model,
            &self.tabs,
            self.unavailable.clone(),
            self.moved.as_ref(),
            &self.change,
        );
    }
}

fn build(
    parent: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    tabs: &MonitorTabs,
    unavailable: Option<TextRef>,
    moved: Option<&AreaMoveOutcome>,
    change: &super::integration::Change,
) -> (Tree, Bindings) {
    let mut bindings = Bindings::default();
    let mut page = areas::bound_page(
        parent,
        state,
        model,
        tabs,
        unavailable,
        moved,
        &mut bindings,
    );
    super::integration::feedback_band(&mut page, model, change);
    let id = page.id.clone();
    let tree = Tree::new(page).expect("the nodes of the page are unique and nested under it");
    let close = super::integration::group_id(&id).child("close");
    if tree.get(&close).is_some() {
        bindings.0.insert(close, Message::CloseIntegration);
    }
    let action = crate::IntegrationAction::Install;
    let button = super::integration::action_id(&id, action);
    if tree.get(&button).is_some() {
        bindings.0.insert(button, Message::Integration(action));
    }
    (tree, bindings)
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
