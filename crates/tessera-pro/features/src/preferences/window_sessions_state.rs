// SPDX-License-Identifier: Elastic-2.0
//! The state machine of the Window sessions page: the typed name, the open Rename
//! field, the pending Delete confirmation, the answer to the last change, and what each
//! input of the page asks for. A library realizes the tree and carries out the effects.

use std::rc::Rc;

use tessera_ui::extension::{SectionContribution, contributed_change, contributed_of};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::NodeId;

use super::window_sessions::{self as page, SessionsDraft};
use super::window_sessions_pane::WindowSessionChange;

/// What an input of the page asks the window for.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowSessionsEffect {
    /// Bring the peers to the rebuilt tree.
    Realize,
    /// Show this section.
    Navigate(SectionId),
    /// Send this change through the window's `OnChange`; its answer comes back through
    /// [`WindowSessionsPageState::change_answered`].
    Change(PreferencesChange),
}

/// The Window sessions page of one window.
pub struct WindowSessionsPageState {
    parent: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    draft: SessionsDraft,
    tree: Tree,
}

impl WindowSessionsPageState {
    /// The page under `parent`, reading the session through `snapshot`.
    #[must_use]
    pub fn new(parent: NodeId, snapshot: Rc<dyn Fn() -> PreferencesModel>) -> Self {
        let draft = SessionsDraft::default();
        let tree = Self::build(&parent, &snapshot(), &draft);
        Self {
            parent,
            snapshot,
            draft,
            tree,
        }
    }

    fn build(parent: &NodeId, model: &PreferencesModel, draft: &SessionsDraft) -> Tree {
        Tree::new(page::page(parent, model, draft))
            .expect("the window sessions page ids are unique")
    }

    fn rebuild(&mut self) -> Vec<WindowSessionsEffect> {
        self.tree = Self::build(&self.parent, &(self.snapshot)(), &self.draft);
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
    pub fn handle_event(&mut self, node: &NodeId, input: Edit) -> Vec<WindowSessionsEffect> {
        let id = self.page_id();
        let model = (self.snapshot)();
        let unlocked = page::unlocked(&model);
        let sessions = page::state(&model).sessions;
        let of = |button| page::session_of(&id, node, &sessions, button).map(str::to_owned);
        let change = |change| vec![WindowSessionsEffect::Change(change)];
        match input {
            Edit::Press if *node == page::go_pro_id(&id) => {
                vec![WindowSessionsEffect::Navigate(super::pro::SECTION)]
            }
            Edit::Press => {
                if let Some(name) = of(page::delete_id) {
                    self.draft.deleting = Some(name);
                    return self.rebuild();
                }
                if let Some(name) = of(page::delete_confirm_id) {
                    self.draft.deleting = None;
                    return change(sessions_change(&WindowSessionChange::Delete(name)));
                }
                if !unlocked {
                    return Vec::new();
                }
                if *node == page::save_id(&id) {
                    let name = self.draft.name.trim();
                    if name.is_empty() {
                        return Vec::new();
                    }
                    return change(sessions_change(&WindowSessionChange::Save(name.to_owned())));
                }
                if let Some(name) = of(page::restore_id) {
                    return change(sessions_change(&WindowSessionChange::Restore(name)));
                }
                if let Some(name) = of(page::rename_id) {
                    self.draft.renaming = Some((name.clone(), name));
                    return self.rebuild();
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
                        return self.rebuild();
                    }
                    return change(sessions_change(&WindowSessionChange::Rename { from, to }));
                }
                Vec::new()
            }
            // The fields keep their own caret and text; the state keeps a copy to send.
            Edit::Text(text) if *node == page::name_field_id(&id) => {
                self.draft.name = text;
                Vec::new()
            }
            Edit::Text(text) => {
                if let Some((from, typed)) = self.draft.renaming.as_mut()
                    && *node == page::rename_field_id(&id, from)
                {
                    *typed = text;
                }
                Vec::new()
            }
            Edit::Toggle(on) if *node == page::launch_id(&id) && unlocked => {
                change(PreferencesChange::SetWindowSessionsLaunch(on))
            }
            _ => Vec::new(),
        }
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
                    Some(WindowSessionChange::Save(_)) => self.draft.name.clear(),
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
        self.rebuild()
    }
}

impl WindowSessionsPageState {
    fn page_effects(effects: Vec<WindowSessionsEffect>) -> Vec<PageEffect> {
        effects
            .into_iter()
            .map(|effect| match effect {
                WindowSessionsEffect::Realize => PageEffect::Realize,
                WindowSessionsEffect::Navigate(section) => PageEffect::Navigate(section),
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

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        Self::page_effects(Self::handle_event(self, node, input))
    }

    /// Closes an open Rename field or a waiting Delete confirmation first.
    fn handle_escape(&mut self) -> Vec<PageEffect> {
        let renaming = self.draft.renaming.take().is_some();
        let deleting = self.draft.deleting.take().is_some();
        if !renaming && !deleting {
            return vec![PageEffect::PassEscape];
        }
        Self::page_effects(self.rebuild())
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        Self::page_effects(Self::session_changed(self))
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if !matches!(change, PreferencesChange::SetWindowSessionsLaunch(_))
            && contributed_of::<WindowSessionChange>(change, page::SECTION).is_none()
        {
            return Vec::new();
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
