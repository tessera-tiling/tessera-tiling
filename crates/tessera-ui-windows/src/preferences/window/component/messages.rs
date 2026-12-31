// SPDX-License-Identifier: GPL-3.0-or-later
//! How the window handles a reactor message, an external ask and a key of the shortcut recorder: each becomes a neutral input of the core.

use super::*;
use tessera_ui::preferences::navigation::{SearchPresentation, result_to_open};
use tessera_ui::preferences::pages::areas::drop_edit;
use tessera_ui::toolkit::component::NodeState;

fn focus_left() -> Option<Typing> {
    tessera_ui::toolkit::input::box_act(tessera_ui::toolkit::input::BoxKey::FocusLeft, true)
        .map(Typing::from)
}

impl PreferencesWindow {
    fn edit(&mut self, node: NodeId, edit: Edit) {
        // Entering or leaving the recorder is not a new attempt at a chord.
        if node.name() != Some("recorder") || matches!(edit, Edit::Text(_)) {
            self.speech.get_mut().edited = Some(node.clone());
        }
        self.app.post(WindowInput::Edit(node, edit));
    }

    /// What the capture of the recorder `id` reported goes to the core.
    fn recorder_input(&mut self, id: NodeId, report: Report) {
        let page = self.app.page_tree();
        let recording = page.as_ref().and_then(super::recording_recorder);
        match report.into_input(id, recording.as_ref()) {
            Some(WindowInput::Edit(node, edit)) => self.edit(node, edit),
            Some(input) => self.app.post(input),
            None => {}
        }
    }

    /// The text in the box of a stepper stays in the window until it counts or a step starts
    /// from it; the core reads it then.
    fn typing(&mut self, id: NodeId, typing: Typing) {
        let page = self.app.page_tree();
        let Some(NodeState::Number(number)) = page
            .as_ref()
            .and_then(|page| page.nodes().find(|node| node.id == id))
            .map(|node| &node.state)
        else {
            self.typed = None;
            return;
        };
        let shown = number.shown_text();
        let typed = self
            .typed
            .take()
            .filter(|(target, _)| *target == id)
            .map(|(_, text)| text);
        let edit = match typing {
            Typing::Text(text) => {
                self.typed = (text != shown).then_some((id, text));
                return;
            }
            Typing::Drop => return,
            Typing::Keep => Edit::Text(typed.unwrap_or(shown)),
            Typing::Step(by) => Edit::Step {
                by,
                typed: typed.unwrap_or(shown),
            },
            Typing::Key(tessera_ui::toolkit::input::BoxAct::Drop, _) => return,
            Typing::Key(tessera_ui::toolkit::input::BoxAct::Keep, text) => Edit::Text(text),
            Typing::Key(tessera_ui::toolkit::input::BoxAct::Step(by), typed) => {
                Edit::Step { by, typed }
            }
        };
        self.handle_message(Message::Control(id, edit));
    }

    pub(super) fn handle_message(&mut self, message: Message) {
        match message {
            #[cfg(test)]
            Message::ReadFocusProbe(reply) => {
                let _ = reply.send(self.page_item.request_focus());
            }
            #[cfg(test)]
            Message::ReadPage(reply) => {
                let _ = reply.send(self.app.page_tree());
            }
            #[cfg(test)]
            Message::ReadDialog(reply) => {
                let _ = reply.send(self.app.page_dialog().map(|tree| tree.root().clone()));
            }
            Message::Hold(id, pointer, active) => {
                let (mut over, mut focused) = self
                    .held_notice
                    .take()
                    .filter(|(old, _, _)| old == &id)
                    .map_or((false, false), |(_, a, b)| (a, b));
                if pointer {
                    over = active;
                } else {
                    focused = active;
                }
                self.app.hold_notice(id.clone(), over || focused);
                self.held_notice = Some((id, over, focused));
            }
            Message::Undo => {
                // A notice that goes away with the focus may report no blur.
                let shown = self.app.notices().toast().map(|toast| toast.id);
                let button_focused = self
                    .held_notice
                    .as_ref()
                    .is_some_and(|(id, _, focused)| *focused && shown.as_ref() == Some(id));
                self.app.post(WindowInput::UndoKey { button_focused });
            }
            Message::FieldFocus(on) => {
                self.field_focus = on;
                if !on
                    && let Some((id, _)) = self.typed.clone()
                    && let Some(typing) = focus_left()
                {
                    self.typing(id, typing);
                }
            }
            Message::Typing(id, typing) => self.typing(id, typing),
            Message::WindowWidth(width) => {
                self.width = width;
                self.app.post(WindowInput::Width(width));
            }

            Message::Section(Some(slug)) => {
                if let Some(section) = SectionId::from_id(&slug)
                    && section != self.app.shown()
                {
                    self.app.post(WindowInput::SectionPicked(section));
                }
            }
            Message::Section(None) => {}
            // The narrow selector's options are the core's sections, keyed by their slug: a
            // pick opens that page as a sidebar row does.
            Message::Control(node, Edit::Choice(index))
                if node == tessera_ui::preferences::pages::nav::selector_id() =>
            {
                let slug = self.app.shell_tree().get(&node).and_then(|selector| {
                    selector.options.get(index).map(|option| option.key.clone())
                });
                self.handle_message(Message::Section(slug));
            }
            Message::Search(text) => {
                // The report of a pressed line can come after the press: the query stays shown.
                if self.app.search_note().as_ref() == Some(&text) {
                    let pressed = std::mem::take(&mut self.note_pressed);
                    self.marked = (!pressed).then_some(text);
                    return;
                }
                self.note_pressed = false;
                // An arrow in the list writes the result into the field: the query stays.
                let marked =
                    SearchPresentation::marked(&self.app.search_suggestions(), &text, |hit| {
                        &hit.label
                    });
                if marked.is_some() {
                    self.marked = Some(text);
                    return;
                }
                self.marked = None;
                if self.app.search_text_edits_query(&text, marked) {
                    self.app.post(WindowInput::Search(text));
                }
            }
            Message::FocusSearch => self.pending.focus_search.set(true),
            Message::SearchSubmitted(text) => {
                // "Showing 8 of 12" is a line of the native list and no result: it opens nothing.
                if self.app.search_note().as_ref() == Some(&text) {
                    self.note_pressed = self.marked.take().as_ref() != Some(&text);
                    return;
                }
                let mut hits = self.app.search_suggestions();
                let marked = SearchPresentation::marked(&hits, &text, |hit| &hit.label);
                // Return can come before the report of the last typed letters.
                if self.app.search_text_edits_query(&text, marked) {
                    self.app.post(WindowInput::Search(text));
                    hits = self.app.search_suggestions();
                }
                if let Some(hit) = result_to_open(&hits, marked).cloned() {
                    self.app.post(WindowInput::SearchHit {
                        section: hit.section,
                        anchor: hit.anchor,
                    });
                }
            }
            Message::Control(node, edit) => {
                if self.welcome {
                    use tessera_ui::preferences::welcome;
                    if let Some(state) = self.app.model().welcome
                        && let Some(welcome::Action::Change(c)) = welcome::event(state, &node, edit)
                    {
                        self.app.submit(c);
                    }
                } else {
                    self.edit(node, edit);
                }
            }
            Message::Drop(card, dragged) => {
                if let Some((node, edit)) = self.app.page_tree().and_then(|root| {
                    let tree = Tree::new(root).ok()?;
                    drop_edit(&dragged, &card, tree.nodes())
                }) {
                    self.edit(node, edit);
                }
            }
            Message::Reorder(node, onto) => {
                self.app.post(WindowInput::Drop { node, onto });
            }
            Message::Order(node, arrow) => {
                self.app.order(node, arrow);
            }
            Message::RecorderStep(id, report) => {
                if let Some(report) = report {
                    self.recorder_input(id, report);
                }
            }
            Message::FocusPage(seq) => {
                if self.app.host().focus_seq() == seq {
                    let app = Rc::clone(&self.app);
                    if !self
                        .page_item
                        .request_focus_result(move |_| app.land_focus(seq))
                    {
                        self.app.land_focus(seq);
                    }
                }
            }
            Message::FocusNav => {
                if self.app.has_modal() {
                    return;
                }
                // The row holds the focus of this generation: a later focus in the page is the
                // reader's own (a pop-up opening, a click), not one to reclaim.
                if let Some(item) = self.nav_item.borrow().clone()
                    && item.request_focus()
                {
                    self.pending.nav_placed.set(self.app.host().focus_seq());
                }
            }
            Message::ReclaimNav => {
                // The reclaim also fires on the recorder button's own GotFocus, before its Invoke
                // starts recording: yanking back to the row eats the first chord the core records.
                let recorder_shown = self
                    .app
                    .page_tree()
                    .as_ref()
                    .is_some_and(super::page_has_recorder);
                if recorder_shown || self.app.has_modal() {
                    return;
                }
                let seq = self.app.host().focus_seq();
                let wants_row = self.app.host().focused().is_some_and(|id| {
                    SectionId::all().iter().any(|section| {
                        tessera_ui::preferences::pages::shell::nav_item_id(*section) == *id
                    })
                });
                if wants_row
                    && self.pending.nav_placed.get() != seq
                    && let Some(item) = self.nav_item.borrow().clone()
                    && item.request_focus()
                {
                    self.pending.nav_placed.set(seq);
                }
            }
            Message::ShellChord(event) => {
                let Some(id) = self
                    .app
                    .page_tree()
                    .as_ref()
                    .and_then(super::recording_recorder)
                else {
                    return;
                };
                let transition = self.recording.borrow_mut().step(&id, &event);
                if let Some(report) = report_of(transition, &event) {
                    self.recorder_input(id, report);
                }
            }
            Message::Timer(id) => {
                self.timers.retain(|(armed, _)| *armed != id);
                self.app.post(WindowInput::Timer(id));
            }
            Message::ChangeReplied(id, response) => {
                self.app.complete_change(id, *response);
            }
            Message::PickEnded(outcome) => {
                if matches!(outcome, ClickPickOutcome::Picked(_)) {
                    self.pick_seq = self.pick_seq.wrapping_add(1);
                }
                self.app.finish_pick(outcome);
            }
            Message::TargetOpened(id, outcome) => {
                self.app.post(WindowInput::PageTargetOpened(id, outcome));
            }
            Message::QuestionClosed(generation, result) => {
                if generation != self.app.host().question_gen() || !self.app.host().question_open()
                {
                    return;
                }
                if let Some(ask) = self.external_ask.take() {
                    let _ = ask.reply.send(ask.question.node_of(result));
                    self.app.post(WindowInput::QuestionClosed);
                    return;
                }
                if result == ContentDialogResult::Primary
                    && let Some(tree) = self.app.question()
                    && let Some(confirm) = ConfirmDialog::of(tree.root(), &self.app.localizer())
                {
                    self.app
                        .post(WindowInput::Edit(confirm.node_of(result), Edit::Press));
                    return;
                }
                self.app.post(WindowInput::QuestionClosed);
            }
            Message::PageDialogClosed(generation) => {
                if generation == self.page_dialog_gen && self.app.page_dialog().is_some() {
                    self.app.post(WindowInput::Escape);
                }
            }
            Message::Remote(RemoteEvent::Scheme(choice)) => {
                self.scheme = choice;
                self.app.post(WindowInput::SchemeChanged);
            }
            Message::Remote(RemoteEvent::AskFrom {
                request,
                focus_return,
            }) => {
                self.app.post(WindowInput::Ask {
                    request,
                    focus_return,
                });
            }
            Message::Remote(RemoteEvent::Accent | RemoteEvent::Scale) => {
                self.app.post(WindowInput::ModelChanged);
            }
            Message::Remote(RemoteEvent::Open {
                page,
                model,
                open_windows,
                channel,
            }) => {
                if !self.secondary
                    && let Some(window) = preferences_window()
                {
                    apply_preferences_size(window, false);
                }
                let shown = tessera_ui::preferences::welcome::opened(model.welcome);
                self.welcome = shown.is_some();
                self.app.open_page(page, *model, open_windows, channel);
                if let Some(change) = shown {
                    self.app.submit(change);
                }
            }
            Message::Remote(RemoteEvent::Reload {
                model,
                open_windows,
                channel,
            }) => {
                self.app.reload(*model, open_windows, channel);
            }
            Message::Remote(RemoteEvent::Follow {
                model,
                open_windows,
                channel,
            }) => {
                self.app.follow(*model, open_windows, channel);
            }
            Message::Remote(RemoteEvent::Ask { question, reply }) => {
                self.handle_external_ask(question, reply);
            }
            Message::Remote(RemoteEvent::Closed) => {
                if self.secondary && !self.welcome {
                    return;
                }
                if self.welcome {
                    self.welcome = false;
                    self.app.submit(PreferencesChange::PressWelcome(
                        tessera_ui::preferences::WelcomePress::Closed,
                    ));
                    self.pending.close.set(true);
                }
                self.timers.clear();
                if let Some(ask) = self.external_ask.take() {
                    let _ = ask.reply.send(ask.question.cancel.0);
                }
                self.app.post(WindowInput::Closed);
            }
        }
    }

    pub(super) fn handle_external_ask(&mut self, question: ConfirmDialog, reply: Sender<NodeId>) {
        use tessera_ui::preferences::pages::dialogs::external_question_may_open;
        if !external_question_may_open(self.external_ask.is_some(), self.app.host().question_open())
        {
            let _ = reply.send(question.cancel.0);
            return;
        }
        self.external_ask = Some(ExternalAsk { question, reply });
        self.app.post(WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_loss_forwards_edited_text_as_neutral_keep() {
        assert_eq!(focus_left(), Some(Typing::Keep));
    }
}
