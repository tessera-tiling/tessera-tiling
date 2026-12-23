// SPDX-License-Identifier: Elastic-2.0
//! The state machine of the AI agents page: the model the page draws, the screen state the
//! model does not carry (the open folds, the connect format, the integration change that runs)
//! and the tree built from both. A row edit asks the session through the core edit rules; a
//! session that refuses keeps its reason under the row that asked.

use std::collections::BTreeMap;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::extension::SectionContribution;
use tessera_ui::integration::IntegrationResult;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::awaiting::Awaiting;
use tessera_ui::preferences::pages::driver::{Follow, PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::integration;
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::pages::shell;
use tessera_ui::preferences::pages::state::{Drafts, place_refusals, place_typed};
use tessera_ui::preferences::pages::unsaved::UnsavedInputs;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, TextRef, Tree};
use tessera_ui::toolkit::fold::FoldState;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::input::{CopyRequest, control_change};
use tessera_ui::view_model::{IntegrationStrip, SettingsRequest, integration_outcome};

use super::agents;

/// The catalog id of the message that says the command is on the clipboard.
const COPIED_MESSAGE: tessera_i18n::Message = crate::i18n::ids::UI_MCP_COMMAND_COPIED;
/// The AI agents page of one window.
pub struct AgentsPageState {
    parent: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    /// What the session held when the page last read it.
    saved: PreferencesModel,
    /// `saved` with the values the session could not write.
    model: PreferencesModel,
    unsaved: UnsavedInputs,
    awaiting: Awaiting<Self>,
    /// Open/closed state of the permission subjects.
    folds: FoldState,
    removed: std::collections::BTreeSet<String>,
    refused: bool,
    history: bool,
    requested_undo: bool,
    refresh_at: Option<std::time::Instant>,
    /// The connection sheet, including its current selection.
    sheet: agents::connect::Sheet,
    /// Whether an integration change runs, so the buttons of its group are off.
    running: bool,
    /// How the last integration change ended.
    outcome: Option<(Level, String)>,
    /// The text of the refusal under the row of each control id.
    refusals: BTreeMap<String, TextRef>,
    /// The text typed into each entry or number row and not confirmed yet, by row id.
    typed: BTreeMap<String, String>,
    /// The controls that hold a draft, for Escape.
    drafts: Drafts,
    tree: Tree,
}

impl AgentsPageState {
    /// The page under `parent`, reading the session through `snapshot`.
    ///
    /// # Errors
    ///
    /// Returns [`RowsError`] when the rows of the page cannot be built.
    pub fn new(
        parent: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Self, RowsError> {
        let model = snapshot();
        let mut state = Self {
            tree: Tree::new(tessera_ui::toolkit::component::TreeNode::new(
                agents::page_id(&parent),
                NodeKind::Group,
            ))
            .expect("one node is a tree"),
            parent,
            snapshot,
            saved: model.clone(),
            model,
            unsaved: UnsavedInputs::default(),
            awaiting: Awaiting::default(),
            folds: FoldState::default(),
            removed: Default::default(),
            refused: false,
            history: false,
            requested_undo: false,
            refresh_at: None,
            sheet: agents::connect::Sheet::default(),
            running: false,
            outcome: None,
            refusals: BTreeMap::new(),
            typed: BTreeMap::new(),
            drafts: Drafts::default(),
        };
        state.rebuild()?;
        Ok(state)
    }

    /// The tree to realize.
    #[must_use]
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// What the integration group's strip reports.
    #[must_use]
    pub fn integration(&self) -> IntegrationStrip {
        IntegrationStrip {
            status: self
                .model
                .debug
                .integration
                .as_ref()
                .map(|handle| handle.status().clone()),
            running: self.running,
            outcome: self.outcome.clone(),
        }
    }

    /// Reads the session again: a value it could not write stays while its setting does.
    fn read_session(&mut self) {
        self.apply_snapshot((self.snapshot)());
    }
    fn apply_snapshot(&mut self, now: PreferencesModel) {
        self.unsaved.follow(&self.saved, &now);
        if self.model.general.agent_undo != now.general.agent_undo
            && std::mem::take(&mut self.requested_undo)
            && matches!(
                now.general.agent_undo,
                tessera_core::mcp::activity::AgentUndo::Undone(_)
            )
            && self.sheet.tree.is_none()
        {
            self.sheet.focus = Some(agents::activity::undone(&self.parent));
        }
        self.saved = now;
        self.model = self.saved.clone();
        self.unsaved.apply(&mut self.model);
        // A retry is pending, but the summary describes the effective grants.
        self.model.general.mcp_mode = self.saved.general.mcp_mode;
        self.model
            .general
            .mcp_allowed_tools
            .clone_from(&self.saved.general.mcp_allowed_tools);
    }

    fn rebuild(&mut self) -> Result<(), RowsError> {
        self.refresh_at =
            agents::activity::deadline(&self.model, self.history, std::time::Instant::now());
        let localizer = self.model.localizer();
        if self.sheet.tree.is_some() {
            if self.history {
                self.sheet.tree = Some(agents::activity::sheet(&self.model));
            } else if self.model.general.mcp_listener
                == tessera_ui::preferences::McpListenerState::Running
            {
                self.sheet.show(&self.model);
            } else {
                self.sheet.tree = None;
                self.sheet.focus = None;
            }
        }
        let page = agents::neutral_page(&self.model, &localizer);
        let node = agents::page(
            &self.parent,
            &page,
            &self.model,
            &self.integration(),
            &self.folds,
            self.refused,
        )?;
        let mut node = shell::headed(node, agents::SECTION, &self.model, None);
        place_typed(&mut node, &self.typed);
        place_refusals(&mut node, &self.refusals, &|reason| reason.clone());
        self.tree = Tree::new(node).expect("the nodes of the page are unique and nested under it");
        Ok(())
    }

    /// Tracks the draft of the row of `node` and builds the tree again.
    fn settled(&mut self, node: &NodeId) -> Result<(), RowsError> {
        if let Some(row) = node.key("row") {
            let held = self.typed.contains_key(row)
                || self.refusals.contains_key(row)
                || self.unsaved.shown(node);
            self.drafts.track(node, held);
        }
        self.rebuild()
    }

    fn close_sheet(&mut self) -> Vec<PageEffect> {
        self.sheet.close(&self.parent);
        if self.history {
            self.history = false;
            self.refresh_at =
                agents::activity::deadline(&self.model, false, std::time::Instant::now());
            self.sheet.focus = Some(agents::activity::button(&self.parent));
        }
        vec![PageEffect::Realize, PageEffect::CloseDialog]
    }
    fn dispatch(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        if self.tree.get(node).is_some()
            && matches!(input, Edit::Press | Edit::Toggle(_))
            && let Some(effects) = self.tool_input(node, &input)
        {
            return Some(effects);
        }
        if input != Edit::Press {
            return self.row_input(node, input);
        }
        if let Some(effects) = self.integration_input(node) {
            return Some(effects);
        }
        if *node == agents::undo_id(&self.parent) && self.tree.get(node).is_some() {
            self.requested_undo = true;
            return Some(self.send(PreferencesChange::UndoLastAgentAction, None, Some(node)));
        }
        let target = self.tree.get(node)?;
        if target.kind == NodeKind::Fold {
            let open = target.state == NodeState::Checked(true);
            self.folds.toggle(node, open);
            return Some(Vec::new());
        }
        if let Some(section) = target.opens {
            return Some(vec![PageEffect::Settings(SettingsRequest::OpenSection(
                section,
            ))]);
        }
        self.row_input(node, input)
    }

    /// The copy button of the command that connects an agent: the window puts the command on
    /// the clipboard and says that it is there.
    fn copy(&self) -> Vec<PageEffect> {
        vec![PageEffect::Settings(SettingsRequest::Copy(CopyRequest {
            text: self.sheet.text.clone(),
            confirmation: COPIED_MESSAGE,
        }))]
    }

    /// The integration group: its buttons ask the window for the consent dialog
    /// ([`SettingsRequest::Consent`]). A change already running offers nothing.
    fn integration_input(&self, node: &NodeId) -> Option<Vec<PageEffect>> {
        if self.running {
            return None;
        }
        let action = integration::action_of(&agents::page_id(&self.parent), node)?;
        let status = self.model.debug.integration.as_ref()?.status().clone();
        Some(vec![PageEffect::Settings(SettingsRequest::Consent {
            action,
            status,
        })])
    }

    fn tool_input(&mut self, node: &NodeId, input: &Edit) -> Option<Vec<PageEffect>> {
        use agents::subjects::{LEVELS, actions};
        use tessera_ui::preferences::mcp_levels::Permissions;
        if node.name() == Some("retry") {
            return Some(self.send(PreferencesChange::SetMcpEnabled(true), None, Some(node)));
        }
        let subject = node.key("row")?;
        if node.name() == Some("title") && node.key("group") == Some("ui-mcp-tools-title") {
            self.folds.toggle(
                &agents::page_id(&self.parent)
                    .keyed("group", "ui-mcp-tools-title")
                    .child("card")
                    .keyed("row", subject),
                false,
            );
            return Some(vec![]);
        }
        let all = actions(
            self.model
                .general
                .workspace_assignments_unsupported
                .is_none(),
        );
        let general = &self.model.general;
        let mut policy = Permissions::new(&all, general.mcp_mode, &general.mcp_allowed_tools);
        let changed = if let Some(key) = node.key("level") {
            let level = LEVELS.iter().position(|k| *k == key)?;
            if level == policy.level(subject) {
                return Some(vec![]);
            }
            policy.level_change(subject, level, &self.removed)
        } else {
            let name = node.key("tool").or_else(|| node.key("remove"))?;
            if let Edit::Toggle(on) = input
                && policy.allows(name) == *on
            {
                return Some(vec![]);
            }
            policy.toggle(name, &mut self.removed)
        };
        self.refused = !changed;
        if !changed {
            return Some(vec![]);
        }
        let (mode, tools) = policy.saved();
        Some(self.send(
            PreferencesChange::SetMcpPermissions { mode, tools },
            Some(ControlId::McpToolsScope.id()),
            Some(node),
        ))
    }

    fn row_input(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        let (Some(target), Some(id)) = (self.tree.get(node), node.key("row")) else {
            return None;
        };
        let id = id.to_owned();
        let typed = match &input {
            Edit::Text(text) if matches!(target.kind, NodeKind::Entry | NodeKind::Number) => {
                Some(text.clone())
            }
            _ => None,
        };
        let answer = control_change(target, input, &self.model, &self.model.localizer())?;
        if let Some(text) = typed {
            self.typed.insert(id.clone(), text);
        }
        let change = match answer {
            Ok(change) => change,
            Err(error) => {
                self.refusals.insert(id, TextRef::new(error.message));
                return Some(Vec::new());
            }
        };
        self.refusals.remove(&id);
        Some(self.send(change, Some(&id), Some(node)))
    }

    /// Asks the session for the change; the answer comes back through
    /// [`PreferencesPage::change_answered`]. A session that refuses keeps the failure under the
    /// row that asked for it. A value the session could not write is the window's band, and the
    /// value the reader typed stays for the retry.
    fn send(
        &mut self,
        change: PreferencesChange,
        row: Option<&str>,
        node: Option<&NodeId>,
    ) -> Vec<PageEffect> {
        let row = row.map(str::to_owned);
        let node = node.cloned();
        let asked = change.clone();
        vec![self.awaiting.ask(change, move |state, outcome| {
            state.settle(&asked, row.as_deref(), node.as_ref(), &outcome)
        })]
    }

    /// What the answer to `change`, or to its retry, does to the row and the control that asked.
    fn settle(
        &mut self,
        change: &PreferencesChange,
        row: Option<&str>,
        node: Option<&NodeId>,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if matches!(change, PreferencesChange::SetMcpPermissions { .. }) && outcome.is_err() {
            self.removed.clear();
        }
        if outcome.is_err() && matches!(change, PreferencesChange::UndoLastAgentAction) {
            self.requested_undo = false;
        }
        let mut revert = None;
        if let Some(node) = node {
            self.unsaved.answered(node, change, outcome);
        }
        if !outcome.as_ref().is_err_and(ChangeFailure::is_not_saved)
            && let Some(row) = row
        {
            self.typed.remove(row);
        }
        if let Err(failure) = outcome
            && !failure.is_not_saved()
        {
            if let Some(row) = row {
                self.refusals
                    .insert(row.to_owned(), TextRef::verbatim(failure.message()));
            }
            revert = node.cloned();
        }
        self.read_session();
        let rebuilt = match node {
            Some(node) => self.settled(node),
            None => self.rebuild(),
        };
        let mut effects = vec![rebuilt.map_or_else(
            |error| PageEffect::ShowError(error.to_string()),
            |()| PageEffect::Realize,
        )];
        effects.extend(revert.map(PageEffect::RefreshControl));
        effects
    }

    /// Escape on the control `node`: its draft and the reason under its row are dropped. The
    /// answer is the node the library refreshes; `None` when the row held no draft.
    fn escape(&mut self, node: &NodeId) -> Result<Option<NodeId>, RowsError> {
        let Some(id) = node.key("row") else {
            return Ok(None);
        };
        let dropped = self.typed.remove(id).is_some()
            | self.refusals.remove(id).is_some()
            | self.unsaved.take_back(node, &self.saved);
        if !dropped {
            return Ok(None);
        }
        self.read_session();
        self.rebuild()?;
        Ok(Some(node.clone()))
    }
}

fn realized(outcome: Result<(), RowsError>) -> Vec<PageEffect> {
    match outcome {
        Ok(()) => vec![PageEffect::Realize],
        Err(err) => vec![PageEffect::ShowError(err.to_string())],
    }
}

impl PreferencesPage for AgentsPageState {
    fn section(&self) -> SectionId {
        agents::SECTION
    }

    fn follows(&self) -> Follow {
        Follow::Listener
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn reveal(&mut self, anchor: &str) -> Vec<PageEffect> {
        if self.folds.open_for_anchor(&self.tree, anchor) && self.rebuild().is_ok() {
            vec![PageEffect::Realize]
        } else {
            Vec::new()
        }
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        self.sheet.focus = None;
        if let Some(tree) = &self.sheet.tree {
            tree.get(node)?;
            match node.name() {
                Some("close" | "done") => return Some(self.close_sheet()),
                Some("copy") => return Some(self.copy()),
                Some("client" | "format") => {
                    self.sheet.choose(node);
                    self.sheet.show(&self.model);
                    return Some(vec![PageEffect::Realize]);
                }
                _ => return None,
            }
        }
        if *node == agents::activity::button(&self.parent)
            && input == Edit::Press
            && self.tree.get(node).is_some()
        {
            self.history = true;
            self.refresh_at =
                agents::activity::deadline(&self.model, true, std::time::Instant::now());
            self.sheet.tree = Some(agents::activity::sheet(&self.model));
            self.sheet.focus = self.sheet.tree.as_ref().and_then(|tree| {
                tree.nodes()
                    .find(|n| n.id.name() == Some("close"))
                    .map(|n| n.id.clone())
            });
            return Some(vec![PageEffect::Realize]);
        }
        if *node == agents::connect::button(&self.parent)
            && self.tree.get(node).is_some()
            && input == Edit::Press
        {
            self.sheet.show(&self.model);
            return Some(vec![PageEffect::Realize]);
        }
        let asked = self.dispatch(node, input)?;
        Some(match self.settled(node) {
            Ok(()) => {
                let mut effects = vec![PageEffect::Realize];
                effects.extend(asked);
                effects
            }
            Err(err) => vec![PageEffect::Realize, PageEffect::ShowError(err.to_string())],
        })
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        match self.awaiting.answered(change) {
            Some(then) => then(self, outcome.clone()),
            None => match self.unsaved.retried(change) {
                Some(node) => {
                    let tools = matches!(change, PreferencesChange::SetMcpPermissions { .. });
                    let row = if tools {
                        Some(ControlId::McpToolsScope.id())
                    } else {
                        node.key("row")
                    };
                    self.settle(change, row, Some(&node), outcome)
                }
                None => Vec::new(),
            },
        }
    }

    fn dialog(&self) -> Option<&Tree> {
        self.sheet.tree.as_ref()
    }
    fn session_focus(&mut self) -> Option<NodeId> {
        if self
            .sheet
            .focus
            .as_ref()
            .is_some_and(|id| *id == agents::activity::undone(&self.parent))
        {
            self.sheet.focus.take()
        } else {
            None
        }
    }
    fn follow_due(&self) -> bool {
        self.refresh_at
            .is_some_and(|at| at <= std::time::Instant::now())
            || (self.snapshot)() != self.saved
    }
    fn focus_return(&self) -> Option<NodeId> {
        self.sheet.focus.clone()
    }
    fn handle_escape(&mut self) -> Vec<PageEffect> {
        if self.sheet.tree.is_some() {
            return self.close_sheet();
        }
        while let Some(node) = self.drafts.latest() {
            match self.escape(&node) {
                Ok(Some(node)) => {
                    let mut effects = vec![PageEffect::Realize, PageEffect::RefreshControl(node)];
                    effects.extend(self.unsaved.taken_back());
                    return effects;
                }
                Ok(None) => {}
                Err(err) => {
                    return vec![PageEffect::Realize, PageEffect::ShowError(err.to_string())];
                }
            }
        }
        vec![PageEffect::PassEscape]
    }

    /// The session changed on its own: the tree follows its confirmed model. The change
    /// running behind the integration strip is kept as it is.
    fn session_changed(&mut self) -> Vec<PageEffect> {
        let now = (self.snapshot)();
        if now == self.saved
            && !self
                .refresh_at
                .is_some_and(|at| at <= std::time::Instant::now())
        {
            return Vec::new();
        }
        self.sheet.focus = None;
        self.apply_snapshot(now);
        realized(self.rebuild())
    }

    /// The words come from the model of the session, which speaks the new language.
    fn retext(&mut self, _localizer: &Rc<Localizer>) -> bool {
        self.read_session();
        self.rebuild().is_ok()
    }

    /// The window runs the change the person confirmed: the strip reports it and turns its
    /// buttons off.
    fn integration_started(&mut self) -> Vec<PageEffect> {
        self.running = true;
        self.outcome = None;
        realized(self.rebuild())
    }

    /// The running integration change ended with `result`: the strip reports how it ended and
    /// the page reads the integration again.
    fn integration_finished(&mut self, result: &IntegrationResult) -> Vec<PageEffect> {
        self.running = false;
        self.read_session();
        self.outcome = Some(integration_outcome(result, &self.model.localizer()));
        realized(self.rebuild())
    }
}

/// Contributes the AI agents section with an [`AgentsPageState`].
pub struct AgentsSection;

impl SectionContribution for AgentsSection {
    fn section(&self) -> SectionId {
        agents::SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(AgentsPageState::new(content, snapshot)?))
    }
}
