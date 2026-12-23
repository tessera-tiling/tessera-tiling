// SPDX-License-Identifier: Elastic-2.0
//! The state machine of the Sync page. The confirmed session owns the folder;
//! the window delegates selection to the native chooser.

use std::path::PathBuf;
use std::rc::Rc;

use tessera_ui::extension::{SectionContribution, contributed_change, contributed_of};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::NodeId;

use super::sync;
use super::sync_pane::{SyncAccess, SyncChange};

/// What an input of the page asks the window for.
#[derive(Clone, Debug, PartialEq)]
pub enum SyncEffect {
    /// Bring the peers to the rebuilt tree.
    Realize,
    /// Send this change through the window's `OnChange`.
    Change(PreferencesChange),
    /// Show this section.
    Navigate(SectionId),
    /// Open the chooser at the configured folder, if there is one.
    ChooseFolder {
        action: NodeId,
        initial: Option<PathBuf>,
    },
}

/// The Sync page of one window.
pub struct SyncPageState {
    parent: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    tree: Tree,
}

impl SyncPageState {
    /// The page under `parent`, reading the session through `snapshot`.
    #[must_use]
    pub fn new(parent: NodeId, snapshot: Rc<dyn Fn() -> PreferencesModel>) -> Self {
        let tree = Self::build(&parent, &snapshot());
        Self {
            parent,
            snapshot,
            tree,
        }
    }

    fn build(parent: &NodeId, model: &PreferencesModel) -> Tree {
        Tree::new(sync::page(parent, model)).expect("the sync page ids are unique")
    }

    /// The id of the page node.
    #[must_use]
    pub fn page_id(&self) -> NodeId {
        sync::page_id(&self.parent)
    }

    /// The tree to realize.
    #[must_use]
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    #[must_use]
    pub const fn section(&self) -> SectionId {
        sync::SECTION
    }

    /// What the reader did to `node`. Only turning sync off works while it is locked.
    pub fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<SyncEffect>> {
        if self.tree.get(node).is_some_and(|control| !control.enabled) {
            return Some(Vec::new());
        }
        let page = self.page_id();
        let model = sync::state(&(self.snapshot)());
        let available = model.access == SyncAccess::Available;
        let change = match input {
            Edit::Press if let Some(section) = self.tree.get(node).and_then(|node| node.opens) => {
                return Some(vec![SyncEffect::Navigate(section)]);
            }
            Edit::Press if *node == sync::disable_id(&page) => SyncChange::Disable,
            Edit::Press if !available => {
                return (*node == sync::choose_id(&page)
                    || *node == sync::now_id(&page)
                    || sync::conflict_of(&page, &model, node).is_some())
                .then(Vec::new);
            }
            Edit::Press if *node == sync::choose_id(&page) => {
                return Some(vec![SyncEffect::ChooseFolder {
                    action: node.clone(),
                    initial: model.folder.map(PathBuf::from),
                }]);
            }
            Edit::Press if *node == sync::now_id(&page) => SyncChange::Now,
            Edit::Press if *node == sync::close_restored_id(&page) => SyncChange::CloseRestored,
            Edit::Press => match sync::conflict_of(&page, &model, node) {
                Some((key, take_remote)) => SyncChange::Resolve { key, take_remote },
                None => return None,
            },
            _ => return None,
        };
        Some(vec![SyncEffect::Change(sync_change(&change))])
    }

    /// Read the confirmed folder and status from the current session.
    pub fn session_changed(&mut self) -> Vec<SyncEffect> {
        self.tree = Self::build(&self.parent, &(self.snapshot)());
        vec![SyncEffect::Realize]
    }
}

impl PreferencesPage for SyncPageState {
    fn section(&self) -> SectionId {
        sync::SECTION
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        Self::handle_event(self, node, input).map(page_effects)
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        vec![PageEffect::PassEscape]
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        page_effects(Self::session_changed(self))
    }

    fn folder_chosen(&mut self, folder: String) -> Vec<PageEffect> {
        vec![PageEffect::Submit(sync_change(&SyncChange::SetFolder(
            folder,
        )))]
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if outcome.is_ok()
            && matches!(
                contributed_of::<SyncChange>(change, sync::SECTION),
                Some(SyncChange::SetFolder(_) | SyncChange::Disable)
            )
        {
            page_effects(Self::session_changed(self))
        } else {
            Vec::new()
        }
    }
}

/// The change the window sends for `change`; the window answers it.
fn sync_change(change: &SyncChange) -> PreferencesChange {
    contributed_change(sync::SECTION, change, false)
}

fn page_effects(effects: Vec<SyncEffect>) -> Vec<PageEffect> {
    effects
        .into_iter()
        .map(|effect| match effect {
            SyncEffect::Realize => PageEffect::Realize,
            SyncEffect::Change(change) => PageEffect::Submit(change),
            SyncEffect::Navigate(section) => PageEffect::Navigate(section),
            SyncEffect::ChooseFolder { action, initial } => {
                PageEffect::ChooseFolder { action, initial }
            }
        })
        .collect()
}

/// Contributes the Sync section with a [`SyncPageState`].
pub struct SyncSection;

impl SectionContribution for SyncSection {
    fn section(&self) -> SectionId {
        sync::SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(SyncPageState::new(content, snapshot)))
    }
}
