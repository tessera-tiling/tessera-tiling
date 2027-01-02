// SPDX-License-Identifier: GPL-3.0-or-later
//! The timers of the window: toasts that float, wait and expire.

use super::*;

impl WindowController {
    pub(super) fn timer(&mut self, id: TimerId, host: &mut dyn WindowHost) {
        if self.history.join == Some(id) {
            self.history.join = None;
        } else if self.toast == Some(id) {
            self.toast = None;
            self.notices.borrow_mut().expire();
            host.apply(WindowCommand::HideToast);
        } else if self.page_toast.is_some_and(|toast| toast.timer == Some(id)) {
            self.page_toast = None;
            let effects = self.with_page(|page| page.expire_toast());
            self.run(effects, host);
        } else if let Some(at) = self.waiting.iter().position(|(timer, _)| *timer == id) {
            // Silence: the change failed, and its answer, if it still comes, is dropped.
            let change = self.waiting[at].1.clone();
            let failure = ChangeFailure::no_answer(&self.localizer);
            self.dispatch(
                WindowInput::ChangeAnswered(change.clone(), Err(failure)),
                host,
            );
            self.expired.push(change);
        }
    }

    pub(super) fn next_timer(&mut self) -> TimerId {
        self.timers += 1;
        TimerId(self.timers)
    }

    pub(super) fn float_new_toast(&mut self, before: Option<TreeNode>, host: &mut dyn WindowHost) {
        let Some(toast) = self.notices.borrow().toast() else {
            return;
        };
        if before.as_ref().is_some_and(|old| old.id == toast.id) {
            return;
        }
        let id = self.next_timer();
        self.toast = Some(id);
        let after = lifetime(&toast);
        host.apply(WindowCommand::ShowToast(Box::new(toast)));
        host.apply(WindowCommand::ArmTimer(id, after));
    }

    /// Arms the timer of the page's own notice when its revision is new.
    pub(super) fn arm_page_toast(&mut self, host: &mut dyn WindowHost) {
        let Some((revision, after)) = self.page.as_ref().and_then(|page| page.toast_deadline())
        else {
            self.page_toast = None;
            return;
        };
        if self
            .page_toast
            .is_some_and(|toast| toast.revision == revision)
        {
            return;
        }
        let id = self.next_timer();
        if self.page_action().is_some() {
            self.history.join = None;
            if self
                .notices()
                .toast()
                .is_some_and(|n| !n.children.is_empty())
            {
                self.notices.borrow_mut().expire();
                self.toast = None;
                host.apply(WindowCommand::HideToast);
            }
        }
        self.page_toast = Some(PageToast {
            id: PageToastId(id),
            revision,
            duration: after,
            timer: Some(id),
        });
        host.apply(WindowCommand::ArmTimer(id, after));
    }

    pub(super) fn hold_page_toast(
        &mut self,
        id: PageToastId,
        held: bool,
        host: &mut dyn WindowHost,
    ) {
        let Some(mut toast) = self.page_toast.filter(|toast| toast.id == id) else {
            return;
        };
        match (held, toast.timer) {
            (true, Some(_)) => toast.timer = None,
            (false, None) => {
                let next = self.next_timer();
                toast.timer = Some(next);
                host.apply(WindowCommand::ArmTimer(next, toast.duration));
            }
            _ => return,
        }
        self.page_toast = Some(toast);
    }
}
