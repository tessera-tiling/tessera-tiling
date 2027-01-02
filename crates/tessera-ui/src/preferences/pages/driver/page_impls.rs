// SPDX-License-Identifier: GPL-3.0-or-later
//! The PreferencesPage contract implemented by each page state.

use super::*;

impl<P: Profile> PreferencesPage for SettingsState<P> {
    fn section(&self) -> SectionId {
        self.section()
    }

    fn retext(&mut self, localizer: &Rc<Localizer>) -> bool {
        self.set_localizer(Rc::clone(localizer)).is_ok()
    }

    fn follows(&self) -> Follow {
        Self::follows(self)
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn reveal(&mut self, anchor: &str) -> Vec<PageEffect> {
        if Self::reveal(self, anchor) {
            vec![PageEffect::Realize]
        } else {
            Vec::new()
        }
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        self.bound_event(node, input).unwrap_or_else(|err| {
            Some(vec![
                PageEffect::Realize,
                PageEffect::ShowError(err.to_string()),
            ])
        })
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        Self::change_answered(self, change, outcome)
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        let mut effects = match self.on_escape() {
            Ok(Escape::Refresh(id)) => vec![PageEffect::Realize, PageEffect::RefreshControl(id)],
            Ok(Escape::Closed) => vec![PageEffect::Realize, PageEffect::CloseDialog],
            Ok(Escape::Pass) => vec![PageEffect::PassEscape],
            Err(err) => vec![PageEffect::Realize, PageEffect::ShowError(err.to_string())],
        };
        effects.extend(self.taken_back());
        effects
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        match Self::session_changed(self) {
            Ok(()) => vec![PageEffect::Realize],
            Err(err) => vec![PageEffect::ShowError(err.to_string())],
        }
    }
}

impl<P: Profile> PreferencesPage for LayoutsPageState<P> {
    fn section(&self) -> SectionId {
        SectionId::Layouts
    }

    fn move_item(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        self.move_layout(from, to)
    }

    fn move_item_by_key(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        self.move_layout_by_key(from, to)
    }

    fn retext(&mut self, localizer: &Rc<Localizer>) -> bool {
        self.set_localizer(Rc::clone(localizer));
        true
    }

    fn announcement(&self) -> Option<TextRef> {
        Self::announcement(self).cloned()
    }

    fn focus_return(&self) -> Option<NodeId> {
        Self::focus_return(self).cloned()
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        self.has_message(node).then(|| {
            let mut effects = self.on_event(node, input);
            if let Some(request) = self.dialog_request() {
                effects.push(PageEffect::Ask(request.clone()));
            }
            if let Some(copy) = self.copy_request() {
                effects.push(PageEffect::Copy(copy.clone()));
            }
            effects
        })
    }

    fn question_answered(&mut self, result: &DialogResult) -> Vec<PageEffect> {
        let DialogResult::Add(layout) = result else {
            return Vec::new();
        };
        self.add_layout(*layout)
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        Self::change_answered(self, change, outcome)
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        let mut effects = match self.on_escape() {
            Escape::Refresh(id) => vec![PageEffect::Realize, PageEffect::RefreshControl(id)],
            Escape::Closed => vec![PageEffect::Realize, PageEffect::CloseDialog],
            Escape::Pass => vec![PageEffect::PassEscape],
        };
        effects.extend(self.taken_back());
        effects
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        Self::session_changed(self);
        vec![PageEffect::Realize]
    }

    fn reorder(&self, node: &NodeId, arrow: OrderArrow) -> Option<(usize, usize)> {
        Self::reorder(self, node, arrow)
    }

    fn drop_onto(&self, node: &NodeId, onto: &NodeId) -> Option<(usize, usize)> {
        Self::drop_onto(self, node, onto)
    }
}

impl PreferencesPage for AreasPageState {
    fn integration_started(&mut self) -> Vec<PageEffect> {
        self.change.start_install(&self.model);
        PreferencesPage::session_changed(self)
    }
    fn integration_finished(
        &mut self,
        action: crate::IntegrationAction,
        result: &crate::IntegrationResult,
    ) -> Vec<PageEffect> {
        self.change.finish(action, result);
        PreferencesPage::session_changed(self)
    }
    fn section(&self) -> SectionId {
        SectionId::Session
    }

    /// The tree names its texts; the provider says them in the language of the window.
    fn retext(&mut self, _localizer: &Rc<Localizer>) -> bool {
        true
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        self.has_message(node).then(|| self.on_event(node, input))
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        Self::change_answered(self, change, outcome)
    }

    fn focus_return(&self) -> Option<NodeId> {
        Self::focus_return(self).cloned()
    }

    fn focused(&mut self, node: &NodeId) {
        Self::focused(self, node);
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        match self.on_escape() {
            Escape::Refresh(id) => vec![PageEffect::Realize, PageEffect::RefreshControl(id)],
            Escape::Closed => vec![PageEffect::Realize, PageEffect::CloseDialog],
            Escape::Pass => vec![PageEffect::PassEscape],
        }
    }

    fn toast_deadline(&self) -> Option<(u64, Duration)> {
        Self::toast_deadline(self)
    }

    fn expire_toast(&mut self) -> Vec<PageEffect> {
        Self::expire_toast(self);
        vec![PageEffect::Realize]
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        Self::session_changed(self);
        vec![PageEffect::Realize]
    }
}

impl PreferencesPage for RulesPageState {
    fn section(&self) -> SectionId {
        SectionId::Rules
    }

    fn retext(&mut self, localizer: &Rc<Localizer>) -> bool {
        self.set_localizer(Rc::clone(localizer));
        true
    }

    fn announcement(&self) -> Option<TextRef> {
        Self::announcement(self).cloned()
    }

    fn focus_return(&self) -> Option<NodeId> {
        Self::focus_return(self).cloned()
    }

    fn dialog(&self) -> Option<&Tree> {
        Self::dialog(self)
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        self.has_message(node).then(|| self.on_event(node, input))
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        Self::change_answered(self, change, outcome)
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        match self.on_escape() {
            Escape::Refresh(id) => vec![PageEffect::Realize, PageEffect::RefreshControl(id)],
            Escape::Closed => vec![PageEffect::Realize, PageEffect::CloseDialog],
            Escape::Pass => vec![PageEffect::PassEscape],
        }
    }

    fn draft_rule(&mut self, app: &str, title: &str) -> Vec<PageEffect> {
        self.open_new_rule(Some(app), (!title.is_empty()).then_some(title));
        vec![PageEffect::Realize]
    }

    fn move_item(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        self.move_rule_to(from, to)
    }

    fn move_item_by_key(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        self.move_rule_by_key(from, to)
    }

    fn reorder(&self, node: &NodeId, arrow: OrderArrow) -> Option<(usize, usize)> {
        Self::reorder(self, node, arrow)
    }

    fn drop_onto(&self, node: &NodeId, onto: &NodeId) -> Option<(usize, usize)> {
        Self::drop_onto(self, node, onto)
    }

    fn order_hint(&self) -> Vec<Segment> {
        Self::order_hint(self)
    }

    fn leave(&mut self) {
        Self::leave(self);
    }

    fn begin_pick(&mut self, done: Box<dyn FnOnce(ClickPickOutcome)>) -> Vec<PageEffect> {
        Self::begin_pick(self, done);
        vec![PageEffect::Realize]
    }

    fn pick_ended(&mut self, outcome: ClickPickOutcome) -> Vec<PageEffect> {
        Self::pick_ended(self, outcome);
        vec![PageEffect::Realize]
    }

    fn toast_deadline(&self) -> Option<(u64, Duration)> {
        Self::toast_deadline(self)
    }

    fn expire_toast(&mut self) -> Vec<PageEffect> {
        Self::expire_toast(self);
        vec![PageEffect::Realize]
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        Self::session_changed(self);
        vec![PageEffect::Realize]
    }
}

impl PreferencesPage for ShortcutsPageState {
    fn section(&self) -> SectionId {
        SectionId::Shortcuts
    }

    fn retext(&mut self, localizer: &Rc<Localizer>) -> bool {
        self.set_localizer(Rc::clone(localizer));
        true
    }

    fn announcement(&self) -> Option<TextRef> {
        Self::announcement(self).cloned()
    }

    fn focus_return(&self) -> Option<NodeId> {
        Self::focus_return(self).cloned()
    }

    fn reveal(&mut self, anchor: &str) -> Vec<PageEffect> {
        if Self::reveal(self, anchor) {
            vec![PageEffect::Realize]
        } else {
            Vec::new()
        }
    }

    fn tree(&self) -> &Tree {
        Self::tree(self)
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        self.has_message(node).then(|| self.on_event(node, input))
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        Self::change_answered(self, change, outcome)
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        match self.on_escape() {
            Escape::Refresh(id) => vec![PageEffect::Realize, PageEffect::RefreshControl(id)],
            Escape::Closed => vec![PageEffect::Realize, PageEffect::CloseDialog],
            Escape::Pass => vec![PageEffect::PassEscape],
        }
    }

    fn show_conflicts(&mut self) -> Vec<PageEffect> {
        Self::show_conflicts(self);
        vec![PageEffect::Realize]
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        Self::session_changed(self);
        vec![PageEffect::Realize]
    }
}
