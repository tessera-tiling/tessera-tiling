// SPDX-License-Identifier: Elastic-2.0
//! The state machine of the Window sessions page: the typed name, the open Rename
//! field, the pending Delete confirmation, the answer to the last change, and what each
//! input of the page asks for. A library realizes the tree and carries out the effects.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::extension::{SectionContribution, contributed_change, contributed_of};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::recorder::{RecordingEdit, record_on};
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::pages::unsaved::UnsavedInputs;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{Level, Live, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::NodeId;

use super::window_sessions::{self as page, SessionsDraft};
use super::window_sessions_pane::WindowSessionChange;

/// What an input of the page asks the window for.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowSessionsEffect {
    /// Bring the peers to the rebuilt tree.
    Realize,
    /// Send this change through the window's `OnChange`; its answer comes back through
    /// [`WindowSessionsPageState::change_answered`].
    Change(PreferencesChange),
}

/// The Window sessions page of one window.
pub struct WindowSessionsPageState {
    parent: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    /// What the session held when it last changed.
    saved: PreferencesModel,
    unsaved: UnsavedInputs,
    draft: SessionsDraft,
    refusal: Option<TextRef>,
    /// The recorder Escape stopped, or the field Rename opened; the next input clears it.
    focus: Option<NodeId>,
    tree: Tree,
}

impl WindowSessionsPageState {
    /// The page under `parent`, reading the session through `snapshot`.
    #[must_use]
    pub fn new(parent: NodeId, snapshot: Rc<dyn Fn() -> PreferencesModel>) -> Self {
        let draft = SessionsDraft::default();
        let saved = snapshot();
        let tree = Self::build(&parent, &saved, &draft, None);
        Self {
            parent,
            snapshot,
            saved,
            unsaved: UnsavedInputs::default(),
            draft,
            refusal: None,
            focus: None,
            tree,
        }
    }

    fn build(
        parent: &NodeId,
        model: &PreferencesModel,
        draft: &SessionsDraft,
        refusal: Option<TextRef>,
    ) -> Tree {
        let mut root = page::page(parent, model, draft);
        if let Some(reason) = refusal {
            root.children.push(
                TreeNode::new(root.id.child("shortcut-refusal"), NodeKind::Note)
                    .with_text(reason)
                    .with_level(Level::Failure)
                    .with_live(Live::Polite),
            );
        }
        Tree::of(root)
    }

    fn rebuild(&mut self) -> Vec<WindowSessionsEffect> {
        let mut model = (self.snapshot)();
        self.unsaved.apply(&mut model);
        self.tree = Self::build(&self.parent, &model, &self.draft, self.refusal.clone());
        vec![WindowSessionsEffect::Realize]
    }

    /// The id of the page node.
    #[must_use]
    pub fn page_id(&self) -> NodeId {
        page::page_id(&self.parent)
    }

    /// The tree to realize.
    #[must_use]
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    #[must_use]
    pub const fn section(&self) -> SectionId {
        page::SECTION
    }

    /// What the reader did to `node`.
    pub fn handle_event(
        &mut self,
        node: &NodeId,
        input: Edit,
    ) -> Option<Vec<WindowSessionsEffect>> {
        self.focus = None;
        let id = self.page_id();
        let model = (self.snapshot)();
        if !page::SECTION.offered(&model) {
            return None;
        }
        let pane = page::state(&model);
        let sessions = &pane.sessions;
        let of = |button| page::session_of(&id, node, sessions, button).map(str::to_owned);
        let change = |change| vec![WindowSessionsEffect::Change(change)];
        if matches!(input, Edit::Toggle(_) | Edit::Text(_))
            && let Some(name) = of(page::key_id)
        {
            match record_on(
                &mut self.draft.recording,
                &name,
                input,
                model.general.terms.modifier_names,
            ) {
                RecordingEdit::Unchanged => {
                    return Some(Vec::new());
                }
                RecordingEdit::Toggled => self.refusal = None,
                RecordingEdit::Refused(reason) => self.refusal = Some(reason),
                RecordingEdit::Accepted(keys) => {
                    self.refusal = None;
                    self.rebuild();
                    return Some(change(sessions_change(&WindowSessionChange::Shortcut {
                        name,
                        keys,
                    })));
                }
            }
            return Some(self.rebuild());
        }
        Some(match input {
            Edit::Press => {
                if let Some(name) = of(page::delete_id) {
                    self.draft.deleting = Some(name);
                    return Some(self.rebuild());
                }
                if let Some(name) = of(page::delete_confirm_id) {
                    self.draft.deleting = None;
                    return Some(change(sessions_change(&WindowSessionChange::Delete(name))));
                }
                if *node == page::cancel_id(&id) && pane.restoring {
                    return Some(change(sessions_change(&WindowSessionChange::Cancel)));
                }
                if *node == page::choose_id(&id) && !pane.windows.is_empty() {
                    self.draft.picks = Some(pane.windows);
                    return Some(self.rebuild());
                }
                if *node == page::dismiss_id(&id) {
                    self.draft.picks = None;
                    return Some(self.rebuild());
                }
                if let Some(name) = of(page::remove_id) {
                    return Some(change(sessions_change(&WindowSessionChange::Shortcut {
                        name,
                        keys: String::new(),
                    })));
                }
                if *node == page::save_id(&id) {
                    let name = self.draft.name.trim();
                    if name.is_empty() {
                        return Some(Vec::new());
                    }
                    let windows: Vec<_> = self.draft.selected(&pane).collect();
                    if windows.is_empty() {
                        return Some(Vec::new());
                    }
                    return Some(change(sessions_change(&WindowSessionChange::Save {
                        name: name.to_owned(),
                        windows,
                        replace: sessions.iter().any(|s| s.name == name),
                    })));
                }
                if let Some(name) = of(page::restore_id) {
                    return Some(change(sessions_change(&WindowSessionChange::Restore(name))));
                }
                if let Some(name) = of(page::rename_id) {
                    self.focus = Some(page::rename_field_id(&id, &name));
                    self.draft.renaming = Some((name.clone(), name));
                    return Some(self.rebuild());
                }
                if let Some(from) = of(page::rename_confirm_id) {
                    let to = self
                        .draft
                        .renaming
                        .as_ref()
                        .map(|(_, typed)| typed.trim().to_owned())
                        .unwrap_or_default();
                    if to.is_empty() || to == from {
                        self.draft.renaming = None;
                        return Some(self.rebuild());
                    }
                    return Some(change(sessions_change(&WindowSessionChange::Rename {
                        from,
                        to,
                    })));
                }
                return None;
            }
            // The fields keep their own caret and text; the state keeps a copy to send.
            Edit::Text(text) if *node == page::name_field_id(&id) => {
                self.draft.name = text;
                self.rebuild()
            }
            Edit::Toggle(checked) if *node != page::launch_id(&id) => {
                if let Some((key, label)) = pane
                    .windows
                    .iter()
                    .find(|(key, _)| *node == page::pick_id(&id, *key))
                    && let Some(picks) = self.draft.picks.as_mut()
                {
                    picks.retain(|(k, _)| k != key);
                    if checked {
                        picks.push((*key, label.clone()));
                    }
                    return Some(self.rebuild());
                }
                Vec::new()
            }
            Edit::Text(text) => {
                if let Some((from, typed)) = self.draft.renaming.as_mut()
                    && *node == page::rename_field_id(&id, from)
                {
                    *typed = text;
                } else {
                    return None;
                }
                Vec::new()
            }
            Edit::Toggle(on) if *node == page::launch_id(&id) => {
                change(PreferencesChange::SetWindowSessionsLaunch(on))
            }
            _ => return None,
        })
    }

    /// The session answered a change of the page: a refusal shows why until the next answer; a
    /// saved session empties the name field, and a renamed one closes the Rename field.
    pub fn change_answered(
        &mut self,
        change: &PreferencesChange,
        answer: Result<(), String>,
    ) -> Vec<WindowSessionsEffect> {
        match answer {
            Ok(()) => {
                self.draft.failure = None;
                match contributed_of::<WindowSessionChange>(change, page::SECTION) {
                    Some(WindowSessionChange::Save { .. }) => {
                        self.draft.name.clear();
                        self.draft.picks = None;
                    }
                    Some(WindowSessionChange::Rename { .. }) => self.draft.renaming = None,
                    _ => {}
                }
            }
            Err(reason) => self.draft.failure = Some(reason),
        }
        self.rebuild()
    }

    /// The session changed: read it again.
    pub fn session_changed(&mut self) -> Vec<WindowSessionsEffect> {
        self.read_session();
        self.rebuild()
    }

    /// Reads the session again: a value it could not write stays while its setting does.
    fn read_session(&mut self) {
        let now = (self.snapshot)();
        self.unsaved.follow(&self.saved, &now);
        self.saved = now;
    }
}

impl WindowSessionsPageState {
    fn page_effects(effects: Vec<WindowSessionsEffect>) -> Vec<PageEffect> {
        effects
            .into_iter()
            .map(|effect| match effect {
                WindowSessionsEffect::Realize => PageEffect::Realize,

                WindowSessionsEffect::Change(change) => PageEffect::Submit(change),
            })
            .collect()
    }
}

impl PreferencesPage for WindowSessionsPageState {
    fn section(&self) -> SectionId {
        page::SECTION
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        Self::handle_event(self, node, input).map(Self::page_effects)
    }

    fn focus_return(&self) -> Option<NodeId> {
        self.focus.clone()
    }

    fn leave(&mut self) {
        if self.draft.recording.take().is_some() {
            self.refusal = None;
            self.rebuild();
        }
    }

    /// Closes an open Rename field or a waiting Delete confirmation first.
    fn handle_escape(&mut self) -> Vec<PageEffect> {
        self.focus = None;
        if let Some(name) = self.draft.recording.take() {
            self.refusal = None;
            self.focus = Some(page::key_id(&self.page_id(), &name));
            return Self::page_effects(self.rebuild());
        }
        let renaming = self.draft.renaming.take().is_some();
        let deleting = self.draft.deleting.take().is_some();
        if self.draft.picks.take().is_none() && !renaming && !deleting {
            return vec![PageEffect::PassEscape];
        }
        Self::page_effects(self.rebuild())
    }

    /// The words come from the model of the session, which speaks the new language.
    fn retext(&mut self, _localizer: &Rc<Localizer>) -> bool {
        Self::session_changed(self);
        true
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        Self::page_effects(Self::session_changed(self))
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        self.focus = None;
        if !matches!(change, PreferencesChange::SetWindowSessionsLaunch(_))
            && contributed_of::<WindowSessionChange>(change, page::SECTION).is_none()
        {
            return Vec::new();
        }
        if matches!(change, PreferencesChange::SetWindowSessionsLaunch(_)) {
            self.read_session();
            let launch = page::launch_id(&self.page_id());
            self.unsaved.answered(&launch, change, outcome);
        }
        let answer = outcome
            .as_ref()
            .copied()
            .map_err(|failure| failure.message().to_owned());
        Self::page_effects(Self::change_answered(self, change, answer))
    }
}

/// Contributes the Window sessions section with a [`WindowSessionsPageState`].
pub struct WindowSessionsSection;

impl SectionContribution for WindowSessionsSection {
    fn section(&self) -> SectionId {
        page::SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(WindowSessionsPageState::new(content, snapshot)))
    }
}

/// `change` as the page sends it; the page shows the answer itself.
fn sessions_change(change: &WindowSessionChange) -> PreferencesChange {
    contributed_change(page::SECTION, change, true)
}
