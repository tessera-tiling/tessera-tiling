// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the Shortcuts page: the commands the session offers, the filter, the
//! search, what was refused last, whether the base combinations are open, what a screen reader
//! hears after the last input and where the focus goes, plus the tree built from all of it.
//!
//! It is the one place the input of the page lands: a peer sends what the user did to a node
//! ([`UiEvent::Control`](crate::toolkit::event::UiEvent)), the state decides the change, asks
//! the session and builds the tree again. The keys of a recording in flight stay in the peer of
//! the recorder until it sends the combination; the page only learns that a recorder listens
//! ([`Edit::Toggle`] on its node), so Escape while it does is answered here. A library keeps no
//! value of its own and never reads a native control back.

use crate::view_model::{ReservedChord, ShortcutsSnapshot, ShortcutsState};
use std::rc::Rc;

use tessera_i18n::{BASE_KEYS, Localizer};

use super::super::dialogs::{CheatSheetEntry, DialogRequest};
use super::{
    BASES_ANCHOR, Bindings, Message, SEARCH_ANCHOR, anchor_command, base_key_anchor, base_key_id,
    bound_page, chip_id, command_anchor, command_text, filter_key, keycap_titles_on, page_id,
    search_id,
};
use crate::preferences::edit::Edit;
use crate::preferences::pages::awaiting::Awaiting;
use crate::preferences::pages::driver::PageEffect;
use crate::preferences::pages::state::Escape;
use crate::preferences::pages::unsaved::UnsavedInputs;
use crate::preferences::sections::{
    CommandShortcutRow, ShortcutFilter, base_tick_change, describe_command_shortcuts,
    shortcut_change, shortcut_filter_choices,
};
use crate::preferences::shortcuts::chord;
use crate::preferences::{
    BASE_GROUP_COUNT, ChangeFailure, ModifierGroupError, PreferencesChange, PreferencesModel,
    ShortcutsPaneModel, combination_label, parse_shortcut,
};
use crate::toolkit::component::{TextArg, TextRef, Tree};
use crate::toolkit::id::NodeId;

mod bases;
mod events;
mod search;
mod speech;

/// The Shortcuts page under `parent`, with the state it shows.
pub struct ShortcutsPageState {
    parent: NodeId,
    localizer: Rc<Localizer>,
    awaiting: Awaiting<Self>,
    snapshot: ShortcutsSnapshot,
    /// The model as the session last held it.
    saved: PreferencesModel,
    /// The model the page draws: `saved` with the values the session could not write.
    model: PreferencesModel,
    unsaved: UnsavedInputs,
    rows: Vec<CommandShortcutRow>,
    state: ShortcutsState,
    tree: Tree,
    bindings: Bindings,
    announcement: Option<TextRef>,
    reserved: ReservedChord,
    focus_return: Option<NodeId>,
    dialog: Option<DialogRequest>,
    registering: bool,
}

impl ShortcutsPageState {
    /// The page as the session's `snapshot` has it, in the language of `localizer` (the search
    /// looks through the names it gives the commands).
    pub fn new(parent: NodeId, localizer: Rc<Localizer>, snapshot: ShortcutsSnapshot) -> Self {
        let model = snapshot();
        let rows = describe_command_shortcuts(&localizer, &model);
        let state = ShortcutsState::default();
        let (tree, bindings) = build(&parent, &model, &rows, &state);
        Self {
            parent,
            localizer,
            awaiting: Awaiting::default(),
            snapshot,
            saved: model.clone(),
            model,
            unsaved: UnsavedInputs::default(),
            rows,
            state,
            tree,
            bindings,
            announcement: None,
            reserved: Box::new(|_| false),
            focus_return: None,
            dialog: None,
            registering: false,
        }
    }

    /// The page that refuses, under the row and before it asks the session, a combination the
    /// platform keeps for itself (`reserved` gets it normalized, as the session would). Without
    /// this nothing is reserved. Turning a command off is never refused.
    #[must_use]
    pub fn with_reserved(mut self, reserved: ReservedChord) -> Self {
        self.reserved = reserved;
        self
    }

    /// The tree the library realizes: the page node with everything under it.
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// What a screen reader hears after the last input: the combination a command now has, or
    /// that it is off, as the session confirmed it (a combination refused or not saved is never
    /// announced as the shortcut). A row the reload marked with a conflict says its label and who holds
    /// the combination. An input that leaves the page without a command says the two texts of
    /// the empty group, as two sentences. The next input replaces it, so a library reads it
    /// right after [`on_event`](Self::on_event) and says it through the platform's
    /// announcement.
    pub const fn announcement(&self) -> Option<&TextRef> {
        self.announcement.as_ref()
    }

    /// The node of [`tree`](Self::tree) that takes the focus after the last input: the
    /// recorder of the row it ended (a recording ends with a combination, a refused one
    /// too, and so does the menu choice). The next input replaces it. `None`: the focus stays
    /// where it is.
    pub const fn focus_return(&self) -> Option<&NodeId> {
        self.focus_return.as_ref()
    }

    /// What the last input asks the window to open: the shortcuts cheat sheet, after the
    /// "Cheat sheet" header button was pressed.
    pub const fn dialog_request(&self) -> Option<&DialogRequest> {
        self.dialog.as_ref()
    }

    /// The commands and the model, read from the session again. The filter, the search and
    /// what was refused last stay as they are.
    pub fn session_changed(&mut self) {
        self.reload();
        if self.registering
            && crate::preferences::sections::shown_collisions(&self.model).is_empty()
        {
            self.registering = false;
            self.announcement = Some(crate::preferences::problems::label("ui-problem-registered"));
        }
        self.rebuild();
    }

    /// Escape on the page: a recorder that listens stops, and the answer is that recorder, so
    /// the library shows the confirmed combination again (the refusal under its row goes
    /// too). Without a recording, a combination the grammar refused drops with the reason
    /// under its row, then a search text is dropped; the answer is the node the library
    /// refreshes, so it shows the core value again. With nothing left the answer is
    /// [`Escape::Pass`], and the window closes.
    pub fn on_escape(&mut self) -> Escape {
        if let Some(command) = self.state.recording.take()
            && let Some(recorder) = self.recorder(&command)
        {
            if self
                .state
                .refused
                .as_ref()
                .is_some_and(|(refused, _)| *refused == command)
            {
                self.state.refused = None;
            }
            self.rebuild();
            return Escape::Refresh(recorder);
        }
        while let Some((command, _)) = self.state.refused.take() {
            if let Some(recorder) = self.recorder(&command) {
                self.rebuild();
                return Escape::Refresh(recorder);
            }
        }
        if self.state.query.is_empty() {
            return Escape::Pass;
        }
        self.state.query.clear();
        self.rebuild();
        Escape::Refresh(search_id(&page_id(&self.parent)))
    }

    /// Speaks the new language: the commands are named again in `localizer` (the search looks
    /// through those names); the filter, the search and what was refused last stay.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.localizer = localizer;
        self.session_changed();
    }

    /// The About warning asked for the Conflicts tab: the filter shows only the rows
    /// whose combination collides, and a search that could hide them is cleared.
    pub fn show_conflicts(&mut self) {
        self.state.filter = ShortcutFilter::Conflicts;
        self.state.query.clear();
        self.rebuild();
    }

    /// What the user did to the node `node` of the page. An input that does not fit the node,
    /// or a node the tree does not offer, changes nothing. A combination the grammar refuses
    /// is said under its row; a change the session refused comes back as the failure, for the
    /// window's feedback band, and the tree shows the confirmed combination, or the one the
    /// session could not write.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        self.announcement = None;
        self.focus_return = None;
        self.dialog = None;
        let offered = self.tree.get(node).is_some_and(|node| node.enabled);
        let asked = if offered {
            self.dispatch(node, input)
        } else {
            Vec::new()
        };
        self.rebuild();
        self.announce_empty();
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
        if matches!(change, PreferencesChange::RegisterShortcuts) && outcome.is_ok() {
            self.registering = true;
            self.session_changed();
            return vec![PageEffect::Realize];
        }
        if let Some(then) = self.awaiting.answered(change) {
            return then(self, outcome.clone());
        }
        let Some(node) = self.unsaved.retried(change) else {
            return Vec::new();
        };
        self.unsaved.answered(&node, change, outcome);
        self.session_changed();
        vec![PageEffect::Realize]
    }

    pub(crate) fn has_message(&self, node: &NodeId) -> bool {
        self.bindings.0.contains_key(node)
    }

    fn rebuild(&mut self) {
        (self.tree, self.bindings) = build(&self.parent, &self.model, &self.rows, &self.state);
    }
}

fn build(
    parent: &NodeId,
    model: &PreferencesModel,
    rows: &[CommandShortcutRow],
    state: &ShortcutsState,
) -> (Tree, Bindings) {
    let mut bindings = Bindings::default();
    let tree = Tree::new(bound_page(parent, model, rows, state, &mut bindings))
        .expect("the nodes of the page are unique and nested under it");
    bindings.0.retain(|id, _| tree.get(id).is_some());
    (tree, bindings)
}

/// Why the keys ticked do not make base combination `group`.
fn base_error(group: u8, error: &ModifierGroupError) -> TextRef {
    let number = TextArg::Count(i64::from(group));
    match error {
        ModifierGroupError::Empty => {
            TextRef::new(tessera_i18n::ids::ERROR_UI_MODIFIER_GROUP_EMPTY).arg("number", number)
        }
        ModifierGroupError::InUse(count) => {
            TextRef::new(tessera_i18n::ids::ERROR_UI_MODIFIER_GROUP_IN_USE)
                .arg("number", number)
                .arg(
                    "count",
                    TextArg::Count(i64::try_from(*count).unwrap_or(i64::MAX)),
                )
        }
        // A name outside the four keys cannot be ticked; it is as unusable as shift alone.
        ModifierGroupError::ShiftOnly | ModifierGroupError::UnknownModifier(_) => {
            TextRef::new(tessera_i18n::ids::ERROR_UI_MODIFIER_GROUP_SHIFT_ONLY)
        }
    }
}
