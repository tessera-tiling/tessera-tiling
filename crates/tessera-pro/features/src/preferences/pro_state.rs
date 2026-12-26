// SPDX-License-Identifier: Elastic-2.0
//! The state machine of the Pro page: the text typed in the key field, the answer to the last
//! activation, the pending Remove confirmation, and what each input of the page asks for. A
//! library realizes the tree and carries out the effects; it keeps no value and decides no rule.

use std::rc::Rc;

use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::{OpenError, OpenTarget};

use super::pro::{self, KeyDraft};
use crate::access::SeatRequest;

/// What an input of the page asks the window for.
#[derive(Clone, Debug, PartialEq)]
pub enum ProEffect {
    /// Bring the peers to the rebuilt tree.
    Realize,
    /// Open this address in the system default browser.
    Open(String),
    /// Send this change through the window's `OnChange`; the answer to an activation comes back
    /// through [`ProPageState::activation_answered`].
    Change(PreferencesChange),
}

/// The Pro page of one window.
pub struct ProPageState {
    parent: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    draft: KeyDraft,
    /// The issuer has not answered the last activation or release yet.
    waiting: bool,
    open_failure: Option<String>,
    tree: Tree,
}

impl ProPageState {
    /// The page under `parent`, reading the session through `snapshot`.
    #[must_use]
    pub fn new(parent: NodeId, snapshot: Rc<dyn Fn() -> PreferencesModel>) -> Self {
        let draft = KeyDraft::default();
        let tree = Self::build(&parent, &snapshot(), &draft, None);
        // A refusal from before the page opened was the answer to another page.
        let waiting = pro::waiting(&super::access(&snapshot()));
        Self {
            parent,
            snapshot,
            draft,
            waiting,
            open_failure: None,
            tree,
        }
    }

    fn build(
        parent: &NodeId,
        model: &PreferencesModel,
        draft: &KeyDraft,
        open_failure: Option<&str>,
    ) -> Tree {
        Tree::of(pro::page_with_feedback(parent, model, draft, open_failure))
    }

    fn rebuild(&mut self) -> Vec<ProEffect> {
        self.tree = Self::build(
            &self.parent,
            &(self.snapshot)(),
            &self.draft,
            self.open_failure.as_deref(),
        );
        vec![ProEffect::Realize]
    }

    /// The id of the page node.
    #[must_use]
    pub fn page_id(&self) -> NodeId {
        pro::page_id(&self.parent)
    }

    /// The field the reader corrects after a refusal: a refused key keeps its text for
    /// another try, so the answer puts the focus back in the key field.
    #[must_use]
    pub fn focus_return(&self) -> Option<NodeId> {
        self.draft
            .error
            .is_some()
            .then(|| pro::key_field_id(&self.page_id()))
    }

    /// The tree to realize.
    #[must_use]
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    #[must_use]
    pub const fn section(&self) -> SectionId {
        pro::SECTION
    }

    /// What the reader did to `node`.
    pub fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<ProEffect>> {
        let page = self.page_id();
        Some(match input {
            Edit::Text(text) if *node == pro::key_field_id(&page) => {
                // The field keeps its own caret and text; the state keeps a copy to send.
                self.draft.text = text;
                if self.draft.error.take().is_some() || self.draft.confirm_installation {
                    self.draft.confirm_installation = false;
                    return Some(self.rebuild());
                }
                Vec::new()
            }
            Edit::Press
                if *node == pro::confirm_installation_id(&page)
                    && self.draft.confirm_installation =>
            {
                self.draft.confirm_installation = false;
                vec![ProEffect::Change(PreferencesChange::ConfirmInstallation(
                    self.draft.text.trim().to_owned(),
                ))]
            }
            Edit::Press if *node == pro::activate_id(&page) => {
                let key = self.draft.text.trim();
                if key.is_empty() {
                    return Some(Vec::new());
                }
                vec![ProEffect::Change(PreferencesChange::ActivateLicense(
                    key.to_owned(),
                ))]
            }
            Edit::Press if *node == pro::remove_id(&page) => {
                self.draft.confirm_remove = true;
                self.rebuild()
            }
            Edit::Press if *node == pro::remove_confirm_id(&page) => {
                self.draft.confirm_remove = false;
                vec![ProEffect::Change(PreferencesChange::RemoveLicense)]
            }
            Edit::Press if *node == pro::deactivate_id(&page) => {
                self.draft.confirm_deactivate = true;
                self.rebuild()
            }
            Edit::Press if *node == pro::deactivate_confirm_id(&page) => {
                self.draft.confirm_deactivate = false;
                vec![ProEffect::Change(PreferencesChange::DeactivateSeat)]
            }
            Edit::Press => vec![ProEffect::Open(
                pro::action_of(&page, node)?.url().to_owned(),
            )],
            _ => return None,
        })
    }

    /// The session answered the activation of the pasted key, the release of the seat or the
    /// removal of the key: a success empties the field; a refusal keeps the text and shows why.
    pub fn activation_answered(&mut self, answer: Result<(), String>) -> Vec<ProEffect> {
        match answer {
            Ok(()) => self.draft = KeyDraft::default(),
            Err(error) => self.draft.error = Some(error),
        }
        self.rebuild()
    }

    /// Reads where the request to the issuer stands: it waits, or its answer is here.
    fn request_moved(&mut self) -> Vec<ProEffect> {
        let access = super::access(&(self.snapshot)());
        self.waiting = pro::waiting(&access);
        if self.waiting {
            return self.rebuild();
        }
        if access.request() == Some(&SeatRequest::ConfirmInstallation) {
            self.draft.confirm_installation = true;
            return self.rebuild();
        }
        self.activation_answered(match access.request() {
            Some(SeatRequest::Refused(reason)) => Err(reason.clone()),
            _ => Ok(()),
        })
    }

    fn url_opened(&mut self, outcome: Result<(), OpenError>) -> Vec<ProEffect> {
        let failure = outcome.err().map(|error| error.to_string());
        if self.open_failure == failure {
            return Vec::new();
        }
        self.open_failure = failure;
        self.rebuild()
    }

    /// The session changed: read it again.
    pub fn session_changed(&mut self) -> Vec<ProEffect> {
        if self.waiting || pro::waiting(&super::access(&(self.snapshot)())) {
            return self.request_moved();
        }
        self.rebuild()
    }
}

impl ProPageState {
    fn page_effects(effects: Vec<ProEffect>) -> Vec<PageEffect> {
        effects
            .into_iter()
            .map(|effect| match effect {
                ProEffect::Realize => PageEffect::Realize,
                ProEffect::Open(url) => PageEffect::Open(OpenTarget::Url(url)),
                ProEffect::Change(change) => PageEffect::Submit(change),
            })
            .collect()
    }
}

impl PreferencesPage for ProPageState {
    fn section(&self) -> SectionId {
        pro::SECTION
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        Self::handle_event(self, node, input).map(Self::page_effects)
    }

    fn focus_return(&self) -> Option<NodeId> {
        Self::focus_return(self)
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        vec![PageEffect::PassEscape]
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        Self::page_effects(Self::session_changed(self))
    }

    fn target_opened(&mut self, outcome: Result<(), OpenError>) -> Vec<PageEffect> {
        Self::page_effects(self.url_opened(outcome))
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if !matches!(
            change,
            PreferencesChange::ActivateLicense(_)
                | PreferencesChange::ConfirmInstallation(_)
                | PreferencesChange::DeactivateSeat
                | PreferencesChange::RemoveLicense
        ) {
            return Vec::new();
        }
        Self::page_effects(match outcome {
            Ok(()) => self.request_moved(),
            Err(failure) => self.activation_answered(Err(failure.message().to_owned())),
        })
    }
}

/// Contributes the Pro section with a [`ProPageState`].
pub struct ProSection;

impl SectionContribution for ProSection {
    fn section(&self) -> SectionId {
        pro::SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(ProPageState::new(content, snapshot)))
    }
}
