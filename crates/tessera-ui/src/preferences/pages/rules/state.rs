// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the Rules page and its editor: the rules the session holds, the
//! window the tester shows, which dialog is open with the form it edits, and the undo notice,
//! plus the trees built from all of it.
//!
//! It is the one place the input of the page and of the editor lands: a peer sends what the
//! user did to a node ([`UiEvent::Control`](crate::toolkit::event::UiEvent)), the state
//! decides the change, asks the session and builds the trees again. A library keeps no value of
//! its own and never reads a native control back.

use crate::view_model::{RuleEditor, RulesRequest, RulesSnapshot};
use std::rc::Rc;

use tessera_i18n::Localizer;

use super::{control_id, list_id, new_id, page_id, row_key, small_windows_controls};
use crate::preferences::capture;
use crate::preferences::edit::Edit;
use crate::preferences::pages::awaiting::{Awaiting, MoveQueue, MoveTo};
use crate::preferences::pages::driver::PageEffect;
use crate::preferences::pages::notices::toast;
use crate::preferences::pages::rule_editor::{self, EditorView};
use crate::preferences::pages::state::Escape;
use crate::preferences::pages::unsaved::UnsavedInputs;
use crate::preferences::rule_form::{RuleForm, RuleMatch};
use crate::preferences::{
    ChangeFailure, ClickPickOutcome, FloatCause, NumericField, PickStartError, PreferencesChange,
    PreferencesModel, RuleAsk, RuleBehavior, RuleCondition, RuleEffect, RuleRow, RuleSource,
    RulesState, Segment, floating_rule_fields,
};
use crate::toolkit::component::{Level, TextArg, TextRef, Tree};
use crate::toolkit::id::NodeId;

mod messages;
pub(in crate::preferences::pages) use messages::{Field, Message, RuleAction};
mod editing;
mod events;
mod moves;
use moves::AreaKey;
mod pick;

impl RuleEditor {
    fn view(&self, bullet: char) -> EditorView {
        EditorView {
            editing: self.position.is_some(),
            error: self.error.clone(),
            bullet,
            app_display: self.app_display.clone(),
        }
    }
}

/// The Rules page under the content of `window`, with the editor dialog above it.
pub struct RulesPageState {
    window: NodeId,
    state: RulesState,
    awaiting: Awaiting<Self>,
    moves: MoveQueue<AreaKey>,
    snapshot: RulesSnapshot,
    /// The model as the session last held it.
    saved: PreferencesModel,
    /// The model the page draws: `saved` with the values the session could not write.
    model: PreferencesModel,
    unsaved: UnsavedInputs,
    /// The window the tester shows, in the list the page offers; the first until picked.
    tested: Option<usize>,
    editor: Option<RuleEditor>,
    tree: Tree,
    bindings: super::super::state::Bindings<Message>,
    dialog: Option<Tree>,
    /// The place of the rule removed last, for the undo that brings it back.
    removed_at: Option<usize>,
    toast_revision: u64,
    /// The text typed into the small-window limit that is not a number in the bounds: the box
    /// shows it until the reader corrects it or leaves with Escape.
    threshold_draft: Option<String>,
    announcement: Option<TextRef>,
    focus_return: Option<NodeId>,
}

impl RulesPageState {
    /// The page over `state`, as the session's `snapshot` has the model.
    pub fn new(window: NodeId, state: RulesState, snapshot: RulesSnapshot) -> Self {
        let model = snapshot();
        let mut bindings = Default::default();
        Self {
            tree: build_page(&mut bindings, &window, &state, &model, None, None, None),
            bindings,
            window,
            state,
            awaiting: Awaiting::default(),
            moves: MoveQueue::default(),
            snapshot,
            saved: model.clone(),
            model,
            unsaved: UnsavedInputs::default(),
            tested: None,
            editor: None,
            dialog: None,
            removed_at: None,
            toast_revision: 0,
            threshold_draft: None,
            announcement: None,
            focus_return: None,
        }
    }

    /// The tree the library realizes: the page node with everything under it.
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The removal notice and its generation.
    pub fn toast_deadline(&self) -> Option<(u64, std::time::Duration)> {
        let id = page_id(&self.content()).keyed("toast", "removed");
        self.tree.get(&id).map(|node| {
            (
                self.toast_revision,
                crate::preferences::pages::notices::lifetime(node),
            )
        })
    }

    /// Expires the removal notice without restoring the rule.
    pub fn expire_toast(&mut self) {
        self.state.forget_undo();
        self.removed_at = None;
        self.rebuild();
    }

    /// How to change the order of the area rules, as one sentence in reading order: words and
    /// key caps. The tree's hint node carries the first words; a library that draws the keys
    /// as caps reads the whole sentence here.
    pub fn order_hint(&self) -> Vec<Segment> {
        self.state.order_hint()
    }

    /// The editor dialog while it is open: the tree of the dialog node, which the window
    /// shows over the page. The dialog goes away when this is `None`.
    pub const fn dialog(&self) -> Option<&Tree> {
        self.dialog.as_ref()
    }

    /// What assistive technology hears after the last input: the rule saved, removed, moved
    /// or brought back. The next input replaces it, so a library reads it right after
    /// [`on_event`](Self::on_event) and says it through the platform's announcement.
    pub const fn announcement(&self) -> Option<&TextRef> {
        self.announcement.as_ref()
    }

    /// The node of [`tree`](Self::tree) or of [`dialog`](Self::dialog) that takes the focus
    /// after the last input, when the input took it from the control the user used: the
    /// control that opened the editor after Cancel or Close; the row of the rule after Save,
    /// Remove, Undo or a move; the application field of the editor after a pick by click
    /// found a window. The next input replaces it. `None`: the focus stays where it is.
    pub const fn focus_return(&self) -> Option<&NodeId> {
        self.focus_return.as_ref()
    }

    /// The model the page draws, read from the session again. The window the tester shows
    /// stays as it is, and so does the editor, unless it edits a rule and the rules changed:
    /// then it closes, as its place no longer names that rule.
    pub fn session_changed(&mut self) {
        let before = self.state.rows();
        let saved = (self.snapshot)();
        self.model = self.unsaved.refresh(&mut self.saved, saved);
        self.state.refresh(self.model.clone());
        self.close_stale_editor(&before);
        self.close_saved_editor();
        self.rebuild();
    }

    /// Speaks the new language: the open editor and its draft stay, and both trees are built
    /// again with the texts the state words in `localizer`.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.state.set_localizer(localizer);
        self.rebuild();
    }

    /// Escape as the one neutral event: an open editor closes and its draft goes with it,
    /// nothing is saved, a pick by click that was running ends, and the focus goes to
    /// [`focus_return`](Self::focus_return) ([`Escape::Closed`]); with none open, the draft
    /// of the small-window limit goes and the answer names the box to refresh; with nothing
    /// to drop the answer is [`Escape::Pass`], and the window closes.
    pub fn on_escape(&mut self) -> Escape {
        self.announcement = None;
        self.focus_return = None;
        if self.editor.is_some() {
            self.focus_return = self.close_editor();
            self.rebuild();
            return Escape::Closed;
        }
        if self.threshold_draft.take().is_none() {
            return Escape::Pass;
        }
        self.rebuild();
        Escape::Refresh(self.small_windows_ids().1)
    }

    fn small_windows_ids(&self) -> (NodeId, NodeId) {
        small_windows_controls(&self.content())
    }

    /// What the user did to the node `node` of the page or of the editor. An input that does
    /// not fit the node, or a node the tree does not offer, changes nothing. The trees show
    /// the result; a change the session refused comes back as the failure, a value it could not
    /// write stays in its control, and the pick of a window comes back as the request the window
    /// must serve. A save the session refused stays in the editor, which says why.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        self.announcement = None;
        self.focus_return = None;
        let before = self.state.rows();
        let offered = self
            .tree
            .get(node)
            .or_else(|| self.dialog.as_ref().and_then(|dialog| dialog.get(node)))
            .is_some_and(|node| node.enabled);
        let asked = if offered {
            self.dispatch(node, input)
        } else {
            Vec::new()
        };
        let mut effects = self.finished(&before);
        effects.extend(asked);
        effects
    }

    /// The session answered a change this page asked for: the page shows what it came to.
    pub fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if let Some(then) = self.awaiting.answered(change) {
            return then(self, outcome.clone());
        }
        match self.unsaved.retried(change) {
            Some(node) => self.settle(change, &node, outcome),
            None => Vec::new(),
        }
    }

    /// Asks the session for the `change` of the control `node`, which holds a value.
    fn set(&mut self, node: NodeId, change: PreferencesChange) -> Vec<PageEffect> {
        let asked = change.clone();
        vec![self.awaiting.ask(change, move |page, outcome| {
            page.settle(&asked, &node, &outcome)
        })]
    }

    /// The page shows the value of `change` once the session took it, or could not write it;
    /// after a refusal it shows what the session holds.
    fn settle(
        &mut self,
        change: &PreferencesChange,
        node: &NodeId,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        self.unsaved.answered(node, change, outcome);
        match outcome {
            Err(failure) if !failure.is_not_saved() => self.session_changed(),
            _ => {
                if outcome.is_ok() {
                    capture::keep(&mut self.saved, change);
                }
                capture::keep(&mut self.model, change);
                self.state.show(change);
                self.rebuild();
            }
        }
        vec![PageEffect::Realize]
    }

    fn content(&self) -> NodeId {
        self.window.child("content")
    }

    fn rebuild(&mut self) {
        let pick = self
            .editor
            .as_ref()
            .and_then(|editor| editor.pick.clone().map(|pick| (editor.pick_level, pick)));
        self.bindings.0.clear();
        self.tree = build_page(
            &mut self.bindings,
            &self.window,
            &self.state,
            &self.model,
            self.tested,
            self.threshold_draft.as_deref(),
            pick,
        );
        self.dialog = self.editor.as_ref().and_then(|editor| {
            Tree::whole(rule_editor::build(
                &mut self.bindings,
                &self.window,
                &editor.form,
                &self.state,
                &editor.view(self.model.drawn.rules.reach_list_marker),
            ))
        });
        if self.dialog.is_none() && self.editor.is_some() {
            self.focus_return = self.close_editor();
            self.bindings.0.retain(|id, _| self.tree.get(id).is_some());
        }
    }
}

fn build_page(
    bindings: &mut super::Commands,
    window: &NodeId,
    state: &RulesState,
    model: &PreferencesModel,
    tested: Option<usize>,
    threshold_draft: Option<&str>,
    pick: Option<(Level, TextRef)>,
) -> Tree {
    let content = window.child("content");
    let mut page = super::build(bindings, &content, state, model, tested, threshold_draft);
    // What the pick by click says is a toast over the window, as the removal of a rule is.
    if let Some((level, text)) = pick {
        page = page.with_child(toast(&page_id(&content), "pick", level, text, None));
    }
    Tree::of(page)
}

/// The node of the row at `place` of `rows`, on the page `page`.
fn row_node(page: &NodeId, rows: &[RuleRow], place: usize) -> NodeId {
    list_id(page, rows[place].source).keyed("row", row_key(rows, place))
}

/// What a refused save tells: that it failed, and the reason when the session gave one.
fn save_failed(reason: &str) -> TextRef {
    if reason.trim().is_empty() {
        TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED)
    } else {
        TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED_REASON)
            .arg("reason", TextArg::Data(reason.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use tessera_settings::Settings;

    use super::*;
    use crate::preferences::OpenWindows;
    use crate::toolkit::id::Surface;

    /// The page hands the window the sentence of the order hint, so a window keeps no second
    /// rules state just to ask for it.
    #[test]
    fn the_page_hands_out_the_order_hint_of_its_state() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let model = PreferencesModel::from_config(Settings::default(), &localizer);
        let state = RulesState::new(
            model.clone(),
            Rc::clone(&localizer),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let page = RulesPageState::new(
            NodeId::root(Surface::Preferences).child("window"),
            state,
            Box::new(move || model.clone()),
        );

        let hint = page.order_hint();

        assert_eq!(
            hint.first(),
            Some(&Segment::Text(localizer.text("ui-rules-area-hint")))
        );
        assert!(hint.contains(&Segment::Key("↑".to_owned())));
        assert!(hint.contains(&Segment::Key("↓".to_owned())));
    }
}
