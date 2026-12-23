// SPDX-License-Identifier: Elastic-2.0
//! The state machine of the Profiles page: what each input asks the session for. The page keeps
//! no draft; the profile in force is the session's, read again after every answer.

use std::rc::Rc;

use tessera_ui::extension::{SectionContribution, contributed_change, contributed_of, page_state};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::NodeId;

use super::profiles;
use super::profiles_pane::{ProfileChange, ProfilesPaneModel};

/// The change that uses the profile `name`, or Automatic for `None`.
fn use_profile(name: Option<String>) -> PreferencesChange {
    contributed_change(profiles::SECTION, &ProfileChange::Use(name), false)
}

/// The Profiles page of one window.
pub struct ProfilesPageState {
    parent: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    tree: Tree,
}

impl ProfilesPageState {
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
        Tree::new(profiles::page(parent, model)).expect("the profiles page ids are unique")
    }

    fn rebuild(&mut self) -> Vec<PageEffect> {
        self.tree = Self::build(&self.parent, &(self.snapshot)());
        vec![PageEffect::Realize]
    }

    /// The change the reader asked for with `node`, if any. Turning Automatic off keeps the
    /// profile in force by choosing it by hand; with none in force there is nothing to keep.
    fn change_of(&self, node: &NodeId, input: &Edit) -> Option<PreferencesChange> {
        let page = profiles::page_id(&self.parent);
        match input {
            Edit::Toggle(true) if *node == profiles::automatic_id(&page) => Some(use_profile(None)),
            Edit::Toggle(false) if *node == profiles::automatic_id(&page) => {
                page_state::<ProfilesPaneModel>(&(self.snapshot)(), profiles::SECTION)
                    .active
                    .map(|name| use_profile(Some(name)))
            }
            Edit::Press if *node == profiles::open_config_id(&page) => {
                Some(PreferencesChange::OpenConfigFolder)
            }
            Edit::Press => node
                .key("profile")
                .filter(|name| *node == profiles::use_id(&page, name))
                .map(|name| use_profile(Some(name.to_owned()))),
            _ => None,
        }
    }
}

impl PreferencesPage for ProfilesPageState {
    fn section(&self) -> SectionId {
        profiles::SECTION
    }

    fn tree(&self) -> &Tree {
        &self.tree
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        let page = profiles::page_id(&self.parent);
        if matches!(input, Edit::Press) && *node == profiles::requires_pro_id(&page) {
            return Some(vec![PageEffect::Navigate(super::pro::SECTION)]);
        }
        Some(match self.change_of(node, &input) {
            Some(change) => vec![PageEffect::Submit(change)],
            // A switch the session did not follow goes back to the value it shows.
            None if *node == profiles::automatic_id(&page) && matches!(input, Edit::Toggle(_)) => {
                let mut effects = self.rebuild();
                effects.push(PageEffect::RefreshControl(node.clone()));
                effects
            }
            None => return None,
        })
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        vec![PageEffect::PassEscape]
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        self.rebuild()
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        _outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if contributed_of::<ProfileChange>(change, profiles::SECTION).is_some() {
            return self.rebuild();
        }
        Vec::new()
    }
}

/// Contributes the Profiles section with a [`ProfilesPageState`].
pub struct ProfilesSection;

impl SectionContribution for ProfilesSection {
    fn section(&self) -> SectionId {
        profiles::SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(ProfilesPageState::new(content, snapshot)))
    }
}
