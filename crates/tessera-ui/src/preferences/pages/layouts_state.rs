// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the Layouts page: the cycle and the card shown, the model the page
//! draws, the refusals under the gallery and the table, the generic rows the section adds
//! ([`RowsState`]) and the tree built from all of it.
//!
//! It is the one place the input of the page lands: a peer sends what the user did to a node
//! ([`UiEvent::Control`](crate::toolkit::event::UiEvent)), the state decides the change (a
//! step of the cycle, a layout in a cell of "Where to use", a switch, a main pane value), asks
//! the session and builds the tree again. A library keeps no value of its own, reads no
//! control back and keeps no policy of the page: a row dropped on another place, or moved by Alt
//! plus an arrow, is a [`move_layout`](LayoutsPageState::move_layout), a click on the card a press
//! on the card.

use std::borrow::Cow;
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use self::answers::refused;
use super::awaiting::Awaiting;
use super::cards;
use super::dialogs::DialogRequest;
use super::driver::PageEffect;
use super::layouts::{
    self, Bindings, CycleMove, Message, Refusals, cell_change, detail_id, gallery_id,
    outside_cycle, page_id,
};
use super::rows::RowsError;
use super::state::{Drafts, Escape, RowsState, Snapshot};
use super::unsaved::UnsavedInputs;
use crate::SectionId;
use crate::preferences::edit::Edit;
use crate::preferences::{
    ChangeFailure, CycleAsk, CycleEdit, CycleState, LAYOUT_ENTRIES, PreferencesChange,
    PreferencesModel, layout_message,
};
use crate::toolkit::component::{Look, NodeState, TextArg, TextRef, Tree};
use crate::toolkit::id::NodeId;
use crate::toolkit::input::{CopyRequest, control_change, stepped};
use crate::toolkit::profile::Profile;
use crate::view_model::PreferencesDraft;
use crate::view_model::pages::layouts::use_place;

mod answers;
mod moves;

/// The session's confirmed model, shared by the page and its generic rows.
type SharedSnapshot = Rc<dyn Fn() -> PreferencesDraft>;

/// The Layouts page under `content`, with the state it shows. `P` is the profile of the
/// library: it decides, as for every page of generic rows, radios or a pop-up.
pub struct LayoutsPageState<P: Profile> {
    content: NodeId,
    localizer: Rc<Localizer>,
    awaiting: Awaiting<Self>,
    snapshot: SharedSnapshot,
    draft: PreferencesDraft,
    cycle: CycleState,
    rows: RowsState<P>,
    /// The input the user gave each control of the cards and the session has not taken yet.
    unsaved: UnsavedInputs,
    /// The controls of the page the user gave an input, for Escape.
    drafts: Drafts,
    refusals: Refusals,
    tree: Tree,
    bindings: Bindings,
    announcement: Option<TextRef>,
    focus_return: Option<NodeId>,
    dialog: Option<DialogRequest>,
    copy: Option<CopyRequest>,
}

impl<P: Profile> LayoutsPageState<P> {
    /// The page as the session's `snapshot` has it, in the language of `localizer`.
    pub fn new(
        content: NodeId,
        localizer: Rc<Localizer>,
        snapshot: Snapshot,
    ) -> Result<Self, RowsError> {
        let snapshot: SharedSnapshot = Rc::from(snapshot);
        let rows = rows_state(&content, &localizer, &snapshot)?;
        let draft = snapshot();
        let model = &draft.model.preferences;
        let cycle = CycleState::new(model, &localizer);
        let refusals = Refusals::default();
        let unsaved = UnsavedInputs::default();
        let (tree, bindings) = build(&content, &cycle, model, &refusals, &rows, &unsaved);
        Ok(Self {
            tree,
            bindings,
            content,
            localizer,
            awaiting: Awaiting::default(),
            snapshot,
            draft,
            cycle,
            rows,
            unsaved,
            drafts: Drafts::default(),
            refusals,
            announcement: None,
            focus_return: None,
            dialog: None,
            copy: None,
        })
    }

    /// The tree the library realizes: the page node with everything under it.
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// What assistive technology hears after the last input: the layout that moved and the
    /// place it now holds, the layout added to the cycle, or the layout put in use. The next
    /// input replaces it, so a library reads it right after [`on_event`](Self::on_event) and
    /// says it through the platform's announcement.
    pub const fn announcement(&self) -> Option<&TextRef> {
        self.announcement.as_ref()
    }

    /// The node of [`tree`](Self::tree) that takes the focus after the last input: the card
    /// the cycle edit leaves selected (the one that moved, the one that took the place of a
    /// card taken out, the one added, the one put in use). The next input replaces it. `None`:
    /// the focus stays where it is.
    pub const fn focus_return(&self) -> Option<&NodeId> {
        self.focus_return.as_ref()
    }

    /// What the last input asks the window to open: the sheet "Add to the cycle", after the
    /// add button was pressed. The next input replaces it. The window opens it with
    /// [`DialogsState`](super::dialogs::DialogsState) and hands the layout the sheet answers
    /// with ([`DialogResult::Add`](super::dialogs::DialogResult)) to [`Self::add_layout`].
    pub const fn dialog_request(&self) -> Option<&DialogRequest> {
        self.dialog.as_ref()
    }

    /// The text the last input asked the window to copy to the clipboard, if any.
    pub const fn copy_request(&self) -> Option<&CopyRequest> {
        self.copy.as_ref()
    }

    /// What the user took back since the last call, for the band of the window.
    pub(super) fn taken_back(&mut self) -> impl Iterator<Item = PageEffect> + use<P> {
        self.unsaved.taken_back().chain(self.rows.taken_back())
    }

    /// Escape on the page: the latest control that holds a draft drops it, with the reason
    /// under its row for one of the generic rows, and the answer is the node the library
    /// refreshes. With no draft left the answer is [`Escape::Pass`], and the window closes.
    pub fn on_escape(&mut self) -> Escape {
        self.announcement = None;
        self.focus_return = None;
        let page = page_id(&self.content);
        let Some(node) = self.drafts.latest_held(|node| {
            self.unsaved.shown(node) || self.rows.holds(&layouts::setting_of(&page, node))
        }) else {
            return Escape::Pass;
        };
        if !self.unsaved.take_back(&node, &self.draft.model.preferences) {
            self.rows
                .escape(&layouts::setting_of(&page, &node))
                .expect("the Layouts section has no control without a title, checked by new");
        }
        self.rebuild();
        Escape::Refresh(node)
    }

    /// The model the page draws, read from the session again. The cycle, the card shown and
    /// the refusals stay as they are. A value the session could not write gives way when its
    /// setting is no longer the one it was asked over.
    pub fn session_changed(&mut self) {
        let before = std::mem::replace(&mut self.draft, (self.snapshot)());
        let (before, now) = (&before.model.preferences, &self.draft.model.preferences);
        self.unsaved.follow(before, now);
        self.cycle.follow(
            &self.unsaved.over(&self.draft).model.preferences,
            &self.localizer,
        );
        self.rows
            .session_changed()
            .expect("the Layouts section has no control without a title, checked by new");
        self.rebuild();
    }

    /// Speaks the new language: the cycle, the card shown and the refusals stay; the generic
    /// rows are drawn again in `localizer` (what a refusal under one of them said goes).
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.localizer = localizer;
        self.rows = rows_state(&self.content, &self.localizer, &self.snapshot)
            .expect("the Layouts section has no control without a title, checked by new");
        self.session_changed();
    }

    /// The search result names `anchor`: the Layouts page has no closed folds, so every row is
    /// already visible and nothing needs to open.
    pub const fn reveal(&mut self, _anchor: &str) -> bool {
        false
    }

    /// What the user did to the node `node` of the page. An input that does not fit the node,
    /// or a node the tree does not offer, changes nothing. A change goes to the session as a
    /// [`PageEffect::Submit`], and the page shows what it came to in
    /// [`change_answered`](Self::change_answered). A change the session rejected on a part of
    /// the page itself stays out and its reason shows in the line under that part (the
    /// gallery, the table, the folder). A failure of a setting of the generic rows asks the
    /// library to show the confirmed value again ([`PageEffect::RefreshControl`]); a value the
    /// session could not write is the window's band to say.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        self.announcement = None;
        self.focus_return = None;
        self.dialog = None;
        self.copy = None;
        let offered = self.tree.get(node).filter(|target| target.enabled);
        let step = matches!(input, Edit::Step { .. });
        let input = offered.map(|target| stepped(target, input));
        // The tree does not change when a step comes to the number in use, but the box can hold
        // another number.
        let stale = step
            && matches!(
                (&input, offered.map(|target| &target.state)),
                (Some(Edit::Number(to)), Some(NodeState::Number(number))) if *to == number.value
            );
        let asked = match input {
            Some(input) => self.dispatch(node, input),
            None => Vec::new(),
        };
        self.session_changed();
        let mut effects = vec![PageEffect::Realize];
        effects.extend(asked);
        if stale {
            effects.push(PageEffect::RefreshControl(node.clone()));
        }
        effects
    }

    /// What a page shows when it heard the answer of the session: the model read again and the
    /// tree built again.
    fn finished(&mut self) -> Vec<PageEffect> {
        self.session_changed();
        vec![PageEffect::Realize]
    }

    pub(crate) fn has_message(&self, node: &NodeId) -> bool {
        self.bindings.0.contains_key(node)
            || self
                .tree
                .get(node)
                .is_some_and(|target| target.opens.is_some() || node.key("row").is_some())
            || self
                .rows
                .tree()
                .get(&layouts::setting_of(&page_id(&self.content), node))
                .is_some()
    }

    fn dispatch(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let page = page_id(&self.content);
        let setting = layouts::setting_of(&page, node);
        if self.rows.tree().get(&setting).is_some() && setting != page {
            self.drafts.track(node, true);
            return self.on_setting(&setting, input);
        }
        if input == Edit::Press
            && let Some(section) = self.tree.get(node).and_then(|target| target.opens)
        {
            return vec![PageEffect::Navigate(section)];
        }
        let Some(message) = self.bindings.0.get(node).copied() else {
            return if node.key("row").is_some() {
                self.on_control(node, input)
            } else {
                Vec::new()
            };
        };
        let press = input == Edit::Press;
        match message {
            Message::Show(place) => {
                if press {
                    self.cycle.show(place);
                }
            }
            Message::Sample => {
                if let Edit::Number(count) = input {
                    self.cycle.set_sample_windows(count);
                }
            }
            Message::Add => {
                if press {
                    let model = &self.draft.model.preferences;
                    self.dialog = Some(DialogRequest::AddToCycle {
                        custom: super::layouts::custom_visible(model),
                        outside: outside_cycle(&self.cycle),
                        drawn: Box::new(model.drawn),
                    });
                }
            }
            Message::Use => {
                if press {
                    return self.use_shown();
                }
            }
            Message::Remove => {
                if press && let Some(place) = self.cycle.shown_position() {
                    return self.remove_card(place);
                }
            }
            Message::Move => {
                if let Edit::Choice(index) = input
                    && let Some(place) = self.cycle.shown_position()
                    && let Some((_, to)) =
                        CycleMove::offered(place, self.cycle.cycle().len()).get(index)
                {
                    return self.move_card(place, *to);
                }
            }
            Message::Cell(row, column) => {
                if let Edit::Choice(index) = input {
                    return self.set_cell(node, row, column, index);
                }
            }
            Message::Folder => {
                if press {
                    return self.open_folder();
                }
            }
            Message::Cli(command) => {
                if press {
                    self.refusals.cli_command = command;
                }
            }
            Message::Copy => {
                if press {
                    self.copy = Some(CopyRequest {
                        text: self.refusals.cli_command.command().to_owned(),
                        confirmation: tessera_i18n::ids::UI_LAYOUTS_CLI_COPIED,
                    });
                }
            }
            Message::Control => return self.on_control(node, input),
        }
        Vec::new()
    }

    /// A control of the generic rows of the section, `setting` in the rows: the rows say why
    /// they refused a typed value; a value the session refused makes the library show the
    /// confirmed value of the control again.
    fn on_setting(&mut self, setting: &NodeId, input: Edit) -> Vec<PageEffect> {
        let page = page_id(&self.content);
        self.rows
            .on_control(setting, input)
            .expect("the Layouts section has no control without a title, checked by new")
            .into_iter()
            .map(|effect| match effect {
                PageEffect::RefreshControl(control) => {
                    PageEffect::RefreshControl(layouts::placed(&page, &control))
                }
                other => other,
            })
            .collect()
    }

    /// The button that opens the folder of the reader's own layouts: the line under it says why
    /// the session refused.
    fn open_folder(&mut self) -> Vec<PageEffect> {
        self.refusals.folder = None;
        vec![self.awaiting.ask(
            PreferencesChange::OpenCustomLayoutsFolder,
            |state, outcome| {
                if let Err(failure) = outcome
                    && !failure.is_not_saved()
                {
                    state.refusals.folder = Some(refused(&failure));
                }
                state.finished()
            },
        )]
    }

    /// A control of the page itself, a switch of "Where to use" or a main pane value: the
    /// rule that reads the input of any row reads it, and the line under the gallery (the
    /// main pane) or the table (the switches) says why it refused.
    fn on_control(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let gallery = node.is_under(&detail_id(&page_id(&self.content)));
        self.refuse(gallery, None);
        let Some(target) = self.tree.get(node) else {
            return Vec::new();
        };
        // The slider of a size stops at its steps. A knob that did not move changes nothing.
        let input = match (&target.state, input) {
            (NodeState::Number(number), Edit::Number(value)) if target.look == Look::KnobLine => {
                let step = number.step_toward(value);
                if value == number.knob_value() || step == number.value {
                    return vec![PageEffect::RefreshControl(node.clone())];
                }
                Edit::Number(step)
            }
            (_, input) => input,
        };
        match control_change(
            target,
            input.clone(),
            &self.shown().model.preferences,
            &self.localizer,
        ) {
            None => Vec::new(),
            Some(Err(field)) => {
                self.refuse(gallery, Some(TextRef::new(field.message)));
                Vec::new()
            }
            Some(Ok(change)) => {
                self.unsaved.keep(target, input);
                self.send(change, node)
            }
        }
    }

    /// The layout the option `index` of the choice `node` names, as the tree declared it.
    fn chosen(&self, node: &NodeId, index: usize) -> Option<tessera_core::layout::LayoutId> {
        let key = &self.tree.get(node)?.options.get(index)?.key;
        LAYOUT_ENTRIES
            .iter()
            .find(|entry| entry.action == *key)
            .map(|entry| entry.id)
    }

    fn set_cell(
        &mut self,
        node: &NodeId,
        row: usize,
        column: usize,
        index: usize,
    ) -> Vec<PageEffect> {
        self.refuse(false, None);
        let Some(layout) = self.chosen(node, index) else {
            return Vec::new();
        };
        let (Some(change), Some(cell)) = (
            cell_change(&self.shown().model.preferences, row, column, layout),
            self.tree.get(node),
        ) else {
            return Vec::new();
        };
        self.unsaved.keep(cell, Edit::Choice(index));
        self.send(change, node)
    }

    fn remove_card(&mut self, place: usize) -> Vec<PageEffect> {
        self.refuse(true, None);
        let layout = self.cycle.cycle().get(place).copied();
        let step = self.cycle.remove_at(place);
        self.cycle_step(step, move |state, edit, failure| {
            if let Some(layout) = layout
                && failure.is_none()
                && edit.error.is_none()
                && !state.cycle.cycle().contains(&layout)
            {
                state.announcement = Some(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_REMOVED).arg(
                    "layout",
                    TextArg::Text(TextRef::new(layout_message(layout))),
                ));
            }
        })
    }

    /// Puts `layout`, the answer of the sheet "Add to the cycle"
    /// ([`DialogResult::Add`](super::dialogs::DialogResult)), at the end of the cycle.
    pub fn add_layout(&mut self, layout: LayoutId) -> Vec<PageEffect> {
        self.announcement = None;
        self.focus_return = None;
        self.dialog = None;
        let asked = self.add(layout);
        self.session_changed();
        let mut effects = vec![PageEffect::Realize];
        effects.extend(asked);
        effects
    }

    fn add(&mut self, layout: LayoutId) -> Vec<PageEffect> {
        self.refuse(true, None);
        let step = self.cycle.add(layout);
        self.cycle_step(step, move |state, edit, failure| {
            if failure.is_none() && edit.select.is_some() {
                state.announcement = Some(
                    TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ADDED)
                        .arg("name", TextArg::Text(TextRef::new(layout_message(layout)))),
                );
            }
        })
    }

    fn use_shown(&mut self) -> Vec<PageEffect> {
        self.refuse(true, None);
        let layout = self.cycle.shown();
        let place = use_place(&self.shown().model.preferences);
        let step = self.cycle.use_shown();
        self.cycle_step(step, move |state, edit, failure| {
            state.focus_return = state
                .cycle
                .shown_position()
                .or(edit.select)
                .and_then(|at| state.card_at(at));
            if failure.is_none() {
                state.announcement = Some(
                    TextRef::new(tessera_i18n::ids::UI_LAYOUTS_USED_NOTICE)
                        .arg(
                            "layout",
                            TextArg::Text(TextRef::new(layout_message(layout))),
                        )
                        .arg("place", place),
                );
            }
        })
    }

    /// Asks the session for the cycle edit `step` and, once it answered, brings the cycle to
    /// what the session took (or back to what it was) and runs `after` with the edit and the
    /// failure. An edit with nothing to ask is over at once.
    fn cycle_step(
        &mut self,
        step: Result<CycleAsk, CycleEdit>,
        after: impl FnOnce(&mut Self, &CycleEdit, Option<&ChangeFailure>) + 'static,
    ) -> Vec<PageEffect> {
        match step {
            Err(edit) => {
                self.focus_card(&edit);
                after(self, &edit, None);
                Vec::new()
            }
            Ok(ask) => {
                let change = self.on_shown_monitor(ask.change.clone());
                vec![self.awaiting.ask(change, move |state, outcome| {
                    let (edit, failure) = match outcome {
                        Ok(()) => (state.cycle.accept(&ask), None),
                        Err(failure) => (ask.refused(&failure), Some(failure)),
                    };
                    state.focus_card(&edit);
                    if let Some(failure) = &failure
                        && !failure.is_not_saved()
                    {
                        state.refuse(true, Some(refused(failure)));
                    }
                    after(state, &edit, failure.as_ref());
                    state.finished()
                })]
            }
        }
    }

    /// The card at `place` of the cycle.
    fn card_at(&self, place: usize) -> Option<NodeId> {
        let layout = self.cycle.cycle().get(place)?;
        Some(cards::card_id(
            &gallery_id(&page_id(&self.content)),
            layout.key(),
        ))
    }

    fn focus_card(&mut self, edit: &CycleEdit) {
        self.focus_return = edit.select.and_then(|at| self.card_at(at));
    }

    fn rebuild(&mut self) {
        (self.tree, self.bindings) = build(
            &self.content,
            &self.cycle,
            &self.shown().model.preferences,
            &self.refusals,
            &self.rows,
            &self.unsaved,
        );
    }

    /// What the page shows: the session's own model with the values it could not write.
    fn shown(&self) -> Cow<'_, PreferencesDraft> {
        self.unsaved.over(&self.draft)
    }
}

/// The generic rows of the Layouts section, under the page.
fn rows_state<P: Profile>(
    content: &NodeId,
    localizer: &Rc<Localizer>,
    snapshot: &SharedSnapshot,
) -> Result<RowsState<P>, RowsError> {
    let snapshot = Rc::clone(snapshot);
    RowsState::new(
        page_id(content),
        SectionId::Layouts,
        Rc::clone(localizer),
        Box::new(move || snapshot()),
    )
}

fn build<P: Profile>(
    content: &NodeId,
    cycle: &CycleState,
    model: &PreferencesModel,
    refusals: &Refusals,
    rows: &RowsState<P>,
    unsaved: &UnsavedInputs,
) -> (Tree, Bindings) {
    let settings = rows
        .tree()
        .get(&page_id(content))
        .map(|root| root.children.clone())
        .unwrap_or_default();
    let mut bindings = Bindings::default();
    let mut page = layouts::bound_page(content, cycle, model, refusals, settings, &mut bindings);
    unsaved.place(&mut page);
    let tree = Tree::of(page);
    (tree, bindings)
}
