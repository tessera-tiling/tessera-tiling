// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the rows of one Preferences page: the confirmed model, the refusals
//! under the rows and the tree built from both. It is the one place the input of a row lands:
//! a peer sends what the user did, the state decides the change, asks the session and builds
//! the tree again; the library realizes that tree and never reads its control back.

pub use crate::view_model::pages::Escape;
use std::collections::{BTreeMap, HashMap};
use std::marker::PhantomData;
use std::rc::Rc;

use tessera_i18n::Localizer;

use super::awaiting::Awaiting;
use super::driver::PageEffect;
use super::rows::{RowsError, refusal, rows};
use super::unsaved::UnsavedInputs;
use crate::preferences::edit::Edit;
use crate::preferences::navigation::SectionId;
use crate::preferences::{ChangeFailure, PreferencesChange};
use crate::toolkit::component::{NodeKind, NodeState, TextRef, Tree, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::input::control_change;
use crate::toolkit::profile::Profile;
use crate::view_model::PreferencesDraft;

/// Reads the session's confirmed model.
pub type Snapshot = Box<dyn Fn() -> PreferencesDraft>;

/// The answer to Escape when the page dropped a draft but could not build its rows again: the
/// library acts on `escape` as on any answer and shows `error` in its feedback band.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{error}")]
pub struct EscapeError {
    pub escape: Escape,
    pub error: RowsError,
}

impl From<RowsError> for EscapeError {
    /// The page keeps the Escape, so the window stays open to show the error.
    fn from(error: RowsError) -> Self {
        Self {
            escape: Escape::Closed,
            error,
        }
    }
}

/// The message of each control of a page, recorded while the page is built.
pub(super) struct Bindings<M>(pub(super) HashMap<NodeId, M>);

impl<M> Default for Bindings<M> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<M> Bindings<M> {
    pub(super) fn control(&mut self, id: NodeId, kind: NodeKind, message: M) -> TreeNode {
        self.0.insert(id.clone(), message);
        TreeNode::new(id, kind)
    }
}

/// The controls of a page that hold a draft, the latest last: Escape drops that one first.
#[derive(Default)]
pub struct Drafts(Vec<NodeId>);

impl Drafts {
    /// The control `node` holds a draft (`held`) or no longer does.
    pub fn track(&mut self, node: &NodeId, held: bool) {
        self.0.retain(|tracked| tracked != node);
        if held {
            self.0.push(node.clone());
        }
    }

    /// The control whose draft Escape drops next.
    pub fn latest(&mut self) -> Option<NodeId> {
        self.0.pop()
    }

    /// The latest control that still holds a draft, as `held` says.
    pub fn latest_held(&mut self, held: impl Fn(&NodeId) -> bool) -> Option<NodeId> {
        let at = self.0.iter().rposition(held)?;
        Some(self.0.remove(at))
    }
}

/// The rows of the page `section` under `parent`, with the state they show.
pub struct RowsState<P: Profile> {
    parent: NodeId,
    section: SectionId,
    localizer: Rc<Localizer>,
    awaiting: Awaiting<Self>,
    snapshot: Snapshot,
    draft: PreferencesDraft,
    /// The catalog id of the refusal under the row of each control id.
    refusals: BTreeMap<String, tessera_i18n::Message>,
    /// The input the user gave each control and the session has not taken yet.
    unsaved: UnsavedInputs,
    drafts: Drafts,
    tree: Tree,
    profile: PhantomData<P>,
}

impl<P: Profile> RowsState<P> {
    /// The rows of `section` as the session's `snapshot` has them.
    pub fn new(
        parent: NodeId,
        section: SectionId,
        localizer: Rc<Localizer>,
        snapshot: Snapshot,
    ) -> Result<Self, RowsError> {
        let draft = snapshot();
        let tree = build::<P>(
            &parent,
            section,
            &draft,
            &localizer,
            &BTreeMap::new(),
            &UnsavedInputs::default(),
        )?;
        Ok(Self {
            parent,
            section,
            localizer,
            awaiting: Awaiting::default(),
            snapshot,
            draft,
            refusals: BTreeMap::new(),
            unsaved: UnsavedInputs::default(),
            drafts: Drafts::default(),
            tree,
            profile: PhantomData,
        })
    }

    /// The tree the library realizes: a [`NodeKind::Page`] at `parent` holding the rows.
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// What the user did to the control `node`. An input that does not fit it changes nothing.
    /// An input the control refuses puts its reason under the row, keeps the text typed in
    /// the control, and asks the session nothing. A valid input clears that reason and goes
    /// to the session as a [`PageEffect::Submit`]: the row keeps the text typed until the
    /// answer comes back through [`change_answered`](Self::change_answered), and the tree
    /// then shows the session's confirmed model. A value the session could not write stays in
    /// its control, for the retry the window's band offers.
    pub fn on_control(&mut self, node: &NodeId, input: Edit) -> Result<Vec<PageEffect>, RowsError> {
        let (Some(target), Some(id)) = (self.tree.get(node), node.key("row")) else {
            return Ok(Vec::new());
        };
        let id = id.to_owned();
        let Some(answer) = control_change(
            target,
            input.clone(),
            &self.unsaved.over(&self.draft).model.preferences,
            &self.localizer,
        ) else {
            return Ok(Vec::new());
        };
        // A refused text stays to be corrected, in place of a value that waits for its retry; any
        // other refused input goes back.
        if answer.is_err() && matches!(input, Edit::Text(_)) {
            self.unsaved.take_back(node, &self.draft.model.preferences);
        }
        if answer.is_ok() || matches!(input, Edit::Text(_)) {
            self.unsaved.keep(target, input);
        }
        let change = match answer {
            Ok(change) => change,
            Err(error) => {
                self.refusals.insert(id, error.message);
                self.settled(node)?;
                let mut effects = vec![PageEffect::Realize];
                effects.extend(self.taken_back());
                return Ok(effects);
            }
        };
        self.refusals.remove(&id);
        self.settled(node)?;
        let (asked, node) = (change.clone(), node.clone());
        let ask = self.awaiting.ask(change, move |rows, outcome| {
            rows.settle(&asked, &node, outcome)
        });
        Ok(vec![PageEffect::Realize, ask])
    }

    /// The session answered a change: one this page asked for, or the retry of one it could not
    /// write. The rows show what it came to.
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

    /// What an answer of the session does to the row that asked: a value it could not write
    /// stays in the control, any other answer brings the control to the confirmed model.
    fn settle(
        &mut self,
        change: &PreferencesChange,
        node: &NodeId,
        outcome: Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        let mut refused = false;
        match outcome {
            Err(failure) if failure.is_not_saved() => self.unsaved.failed(node, change),
            answer => {
                self.unsaved.remove(node);
                self.follow_session();
                refused = answer.is_err();
            }
        }
        let mut effects = vec![match self.settled(node) {
            Ok(()) => PageEffect::Realize,
            Err(error) => PageEffect::ShowError(error.to_string()),
        }];
        if refused {
            effects.push(PageEffect::RefreshControl(node.clone()));
        }
        effects
    }

    /// Tracks the draft of the row of `node` and builds the tree again.
    fn settled(&mut self, node: &NodeId) -> Result<(), RowsError> {
        self.drafts.track(node, self.holds(node));
        self.rebuild()
    }

    /// Whether the control `node` holds a draft, or its row the reason it was refused for.
    pub(super) fn holds(&self, node: &NodeId) -> bool {
        self.unsaved.shown(node)
            || node
                .key("row")
                .is_some_and(|row| self.refusals.contains_key(row))
    }

    /// What the user took back since the last call, for the band of the window.
    pub(super) fn taken_back(&mut self) -> impl Iterator<Item = PageEffect> + use<P> {
        self.unsaved.taken_back()
    }

    /// Escape on the control `node`: its draft and the reason under its row are dropped, and
    /// nothing reaches the session. The answer is the node the library calls
    /// [`Realizer::refresh`](crate::toolkit::realize::Realizer::refresh) on, so the control
    /// shows the confirmed value again; `None` when the row held no draft, and Escape then
    /// leaves the page as it is.
    pub(crate) fn escape(&mut self, node: &NodeId) -> Result<Option<NodeId>, RowsError> {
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
    /// the node the library refreshes. With no draft left the answer is [`Escape::Pass`] and
    /// the page stays as it is.
    pub fn on_escape(&mut self) -> Result<Escape, EscapeError> {
        while let Some(node) = self.drafts.latest() {
            if let Some(node) = self.escape(&node)? {
                return Ok(Escape::Refresh(node));
            }
        }
        Ok(Escape::Pass)
    }

    /// The session changed on its own: the tree follows its confirmed model. A draft and the
    /// reason under its row stay, so a page the reader left and came back to shows them. A value
    /// the session could not write gives way when its setting is no longer the one it was asked
    /// over.
    pub fn session_changed(&mut self) -> Result<(), RowsError> {
        self.follow_session();
        self.rebuild()
    }

    fn follow_session(&mut self) {
        let before = std::mem::replace(&mut self.draft, (self.snapshot)());
        let (before, now) = (&before.model.preferences, &self.draft.model.preferences);
        self.unsaved.follow(before, now);
    }

    fn rebuild(&mut self) -> Result<(), RowsError> {
        self.tree = build::<P>(
            &self.parent,
            self.section,
            &self.draft,
            &self.localizer,
            &self.refusals,
            &self.unsaved,
        )?;
        Ok(())
    }
}

fn build<P: Profile>(
    parent: &NodeId,
    section: SectionId,
    draft: &PreferencesDraft,
    localizer: &Localizer,
    refusals: &BTreeMap<String, tessera_i18n::Message>,
    unsaved: &UnsavedInputs,
) -> Result<Tree, RowsError> {
    let mut nodes = match unsaved
        .over(draft)
        .pages(localizer)
        .into_iter()
        .find(|page| page.section == section)
    {
        Some(page) => rows::<P>(parent, &page)?,
        None => Vec::new(),
    };
    for node in &mut nodes {
        unsaved.place(node);
        place_refusals(node, refusals, &|reason| TextRef::new(*reason));
    }
    Ok(
        Tree::new(TreeNode::new(parent.clone(), NodeKind::Page).with_children(nodes))
            .expect("the rows are unique and nested under their parent"),
    )
}

/// The refusal of each row goes under the row it names, as `as_text` words it.
pub fn place_refusals<T>(
    node: &mut TreeNode,
    refusals: &BTreeMap<String, T>,
    as_text: &impl Fn(&T) -> TextRef,
) {
    for child in &mut node.children {
        place_refusals(child, refusals, as_text);
    }
    if node.kind == NodeKind::ListRow
        && let Some(reason) = node.id.key("row").and_then(|id| refusals.get(id))
    {
        let line = refusal(&node.id, as_text(reason));
        node.children.push(line);
    }
}

/// The text typed into a row and not confirmed goes where the tree shows it: the text of an
/// entry, the draft of a number box.
pub fn place_typed(node: &mut TreeNode, typed: &BTreeMap<String, String>) {
    for child in &mut node.children {
        place_typed(child, typed);
    }
    let Some(text) = node.id.key("row").and_then(|id| typed.get(id)) else {
        return;
    };
    match (&node.kind, &mut node.state) {
        (NodeKind::Entry, state) => *state = NodeState::Text(text.clone()),
        (NodeKind::Number, NodeState::Number(number)) => number.draft = Some(text.clone()),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_cannot_build_its_rows_again_keeps_the_escape_and_names_the_error() {
        let error = RowsError::Untitled {
            id: "layouts.min-width".to_owned(),
        };

        let answer = EscapeError::from(error.clone());

        assert_eq!(
            answer.escape,
            Escape::Closed,
            "the window stays open to show the error"
        );
        assert_eq!(answer.error, error);
    }
}
