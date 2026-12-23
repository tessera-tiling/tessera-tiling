// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the settings pages: the model each page draws, the screen state
//! `rows()` does not read from it and the tree built from both. It is the one place the input
//! of a page lands: a peer sends what the user did to a node
//! ([`UiEvent::Control`](crate::toolkit::event::UiEvent)), the state decides the change, asks
//! the session and builds the tree again. A library keeps no value of its own and never reads
//! a native control back.
//!
//! The screen state is what the model does not carry: the margins that edit one distance per
//! side. What a page shows and the model already carries (which sample the notice preview
//! draws) is answered here too, so a library asks one object and keeps no rule of its own.

use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::rc::Rc;

use crate::view_model::SettingsRequest;
use tessera_i18n::Localizer;

use super::application;
use super::awaiting::Awaiting;
use super::driver::{Follow, PageEffect};
use super::mouse;
use super::previews;
use super::rows::RowsError;
use super::spacing;
use super::state::{Drafts, Escape, EscapeError, Snapshot};
use super::unsaved::UnsavedInputs;
use crate::preferences::edit::{self, Edit, action_of};
use crate::preferences::navigation::SectionId;
use crate::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use crate::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use crate::toolkit::fold::FoldState;
use crate::toolkit::id::NodeId;
use crate::toolkit::input::control_change;
use crate::toolkit::profile::Profile;
use crate::view_model::{PreferencesDraft, PreferencesPage, notification_overlay_rows_shown};

mod inputs;
mod status;

/// The sections whose page is a [`SettingsState`] page, in the order the window lists them: the
/// one place that says which pages the generic settings path realizes. The lib
/// iterates this; it keeps no list of its own.
const SETTINGS_SECTIONS: [SectionId; 3] =
    [SectionId::Application, SectionId::Spacing, SectionId::Mouse];

/// The sections whose page is a [`SettingsState`] page, in the window's order (see
/// [`SETTINGS_SECTIONS`]).
#[must_use]
pub const fn sections() -> &'static [SectionId] {
    &SETTINGS_SECTIONS
}

/// The state of one settings page under `parent`, with the tree it shows.
pub struct SettingsState<P: Profile> {
    parent: NodeId,
    section: SectionId,
    localizer: Rc<Localizer>,
    awaiting: Awaiting<Self>,
    snapshot: Snapshot,
    draft: PreferencesDraft,
    /// Whether the margins edit one distance per side: a state of the screen, not a setting.
    sides: bool,
    /// Open/closed state of collapsible subgroups.
    folds: FoldState,
    /// Whether the session saved a look since the page opened: the look takes effect at the
    /// next start, so the page offers the relaunch.
    look_saved: bool,
    /// The text of the refusal under the row of each control id.
    refusals: BTreeMap<String, TextRef>,
    /// The input the user gave each control and the session has not taken yet.
    unsaved: UnsavedInputs,
    /// The controls that hold a draft, for Escape.
    drafts: Drafts,
    /// The change the state sent to the session and the answer of the session, for the window
    /// to record in its notices: the band of a failed save and the toast of a saved one.
    sent: Option<(PreferencesChange, Result<(), ChangeFailure>)>,
    tree: Tree,
    profile: PhantomData<P>,
}

impl<P: Profile> SettingsState<P> {
    /// The section this page shows.
    #[must_use]
    pub const fn section(&self) -> SectionId {
        self.section
    }

    /// What the page reads again while it is on screen: the Mouse page follows the session (the
    /// focus-follows-mouse shortcut); the others change only when the user edits them.
    #[must_use]
    pub const fn follows(&self) -> Follow {
        match self.section {
            SectionId::Mouse => Follow::Session,
            _ => Follow::Nothing,
        }
    }

    /// The page `section` under `parent`, as the session's `snapshot` has it. The margins open
    /// on one distance per side when the saved values differ, so the page shows the fields
    /// that hold them.
    pub fn new(
        parent: NodeId,
        section: SectionId,
        localizer: Rc<Localizer>,
        snapshot: Snapshot,
    ) -> Result<Self, RowsError> {
        let draft = snapshot();
        let sides = edit::sides_start_on(&draft.model.preferences);
        let state = Self {
            tree: Tree::new(empty_page(&parent, section)).expect("one node is a tree"),
            parent,
            section,
            localizer,
            awaiting: Awaiting::default(),
            snapshot,
            draft,
            sides,
            folds: FoldState::default(),
            look_saved: false,
            refusals: BTreeMap::new(),
            unsaved: UnsavedInputs::default(),
            drafts: Drafts::default(),
            sent: None,
            profile: PhantomData,
        };
        let mut state = state;
        state.rebuild()?;
        Ok(state)
    }

    /// The tree the library realizes: the page node with everything under it.
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// A search result names `anchor`: the closed folds above it open and the page is built
    /// again, so the control has a node. `false` when no closed fold holds it.
    pub fn reveal(&mut self, anchor: &str) -> bool {
        self.folds.open_for_anchor(&self.tree, anchor) && self.rebuild().is_ok()
    }

    /// What the user did to the node `node` of the page. An input that does not fit the node
    /// changes nothing. An input the control refuses puts its reason under the row (the value
    /// typed stays in the control) and asks the session nothing. A valid input asks the
    /// session, and the tree shows its confirmed model once it answers. A session that refuses
    /// the change keeps the failure under the row that asked for it, so the page shows it and
    /// no library shows it a second time. A value the session could not write stays in its
    /// control, for the retry the window's band offers.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Result<Vec<PageEffect>, RowsError> {
        self.bound_event(node, input).map(Option::unwrap_or_default)
    }
    pub(super) fn bound_event(
        &mut self,
        node: &NodeId,
        input: Edit,
    ) -> Result<Option<Vec<PageEffect>>, RowsError> {
        let Some(asked) = self.dispatch(node, input) else {
            return Ok(None);
        };
        self.settled(node)?;
        let mut effects = vec![PageEffect::Realize];
        effects.extend(asked);
        Ok(Some(effects))
    }

    /// The session answered a change: one this page asked for, or the retry of one it could not
    /// write. The page shows what it came to.
    pub fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        match self.awaiting.answered(change) {
            Some(then) => then(self, outcome.clone()),
            None => match self.unsaved.retried(change) {
                Some(node) => self.settle(change, &node, outcome.clone()),
                None => Vec::new(),
            },
        }
    }

    /// The session changed on its own: the tree follows its confirmed model. A value the session
    /// could not write gives way when its setting is no longer the one it was asked over.
    pub fn session_changed(&mut self) -> Result<(), RowsError> {
        self.follow_session();
        self.rebuild()
    }

    fn follow_session(&mut self) {
        let before = std::mem::replace(&mut self.draft, (self.snapshot)());
        self.sides |= edit::sides_start_on(&self.draft.model.preferences);
        let (before, now) = (&before.model.preferences, &self.draft.model.preferences);
        self.unsaved.follow(before, now);
    }

    /// Speaks the new language: the tree is drawn again in `localizer`; the unsaved values, the
    /// refusals and the folds stay.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) -> Result<(), RowsError> {
        self.localizer = localizer;
        self.rebuild()
    }

    fn dispatch(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        if let Some(effects) = self.sides_input(node, &input) {
            return Some(effects);
        }
        if input == Edit::Press
            && self
                .tree
                .get(node)
                .is_some_and(|target| target.kind == NodeKind::Fold)
        {
            let open = self.tree.get(node).is_some_and(|target| {
                target.state == crate::toolkit::component::NodeState::Checked(true)
            });
            self.folds.toggle(node, open);
            return Some(Vec::new());
        }
        if let (Edit::Press, Some(section)) =
            (&input, self.tree.get(node).and_then(|target| target.opens))
        {
            return Some(vec![PageEffect::Settings(SettingsRequest::OpenSection(
                section,
            ))]);
        }
        self.row_input(node, input)
    }

    /// What the user took back since the last call, for the band of the window.
    pub(super) fn taken_back(&mut self) -> impl Iterator<Item = PageEffect> + use<P> {
        self.unsaved.taken_back()
    }

    /// Escape on the control `node`: its draft and the reason under its row are dropped, and
    /// nothing reaches the session. The answer is the node the library refreshes so the control
    /// shows the confirmed value again; `None` when the row held no draft.
    fn escape(&mut self, node: &NodeId) -> Result<Option<NodeId>, RowsError> {
        let Some(id) = node.key("row") else {
            return Ok(None);
        };
        let dropped = self.unsaved.take_back(node, &self.draft.model.preferences)
            | self.refusals.remove(id).is_some();
        if !dropped {
            return Ok(None);
        }
        self.rebuild()?;
        Ok(Some(node.clone()))
    }

    /// Escape on the page: the latest control that holds a draft drops it, and the answer is
    /// the node the library refreshes. With no draft left the answer is [`Escape::Pass`], and
    /// the window closes.
    pub fn on_escape(&mut self) -> Result<Escape, EscapeError> {
        while let Some(node) = self.drafts.latest() {
            if let Some(node) = self.escape(&node)? {
                return Ok(Escape::Refresh(node));
            }
        }
        Ok(Escape::Pass)
    }

    fn rebuild(&mut self) -> Result<(), RowsError> {
        let shown = self.unsaved.over(&self.draft);
        let mut page = shown
            .pages(&self.localizer)
            .into_iter()
            .find(|page| page.section == self.section);
        if let Some(page) = page.as_mut().filter(|_| self.look_saved) {
            application::offer_relaunch(page, &self.localizer);
        }
        let node = match page.as_ref() {
            Some(page) => self.page(page, &shown.model.preferences)?,
            None => empty_page(&self.parent, self.section),
        };
        let mut node = super::shell::headed(node, self.section, &shown.model.preferences, None);
        self.unsaved.place(&mut node);
        super::state::place_refusals(&mut node, &self.refusals, &|reason| reason.clone());
        self.tree = Tree::new(node).expect("the nodes of the page are unique and nested under it");
        Ok(())
    }

    fn page(
        &self,
        page: &PreferencesPage,
        model: &PreferencesModel,
    ) -> Result<TreeNode, RowsError> {
        match self.section {
            SectionId::Application => application::page::<P>(&self.parent, page),
            SectionId::Spacing => spacing::page_with_folds::<P>(
                &self.parent,
                page,
                self.sides,
                previews::spacing_of(model),
                &model.drawn,
                &self.folds,
            ),
            SectionId::Mouse => mouse::page::<P>(&self.parent, page, model),
            _ => Ok(empty_page(&self.parent, self.section)),
        }
    }
}

/// The page node of `section` under `content`, with nothing on it: what a section the session
/// does not offer shows.
pub(crate) fn empty_page(content: &NodeId, section: SectionId) -> TreeNode {
    TreeNode::new(content.keyed("page", section.id()), NodeKind::Group)
}
