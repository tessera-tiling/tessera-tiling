// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening, navigating, leaving and closing the window and its pages.

use super::*;

impl WindowController {
    pub(super) fn open(&mut self, page: Option<&str>, host: &mut dyn WindowHost) {
        let fresh = !self.open;
        self.follow_session();
        if fresh {
            // A window the reader closed opens fresh: on the opening page, search emptied.
            // A question asked before it opens holds the phase, which is stale all the same.
            if self.phase.take_stale() || self.phase.is_stale() {
                self.shell.reopen();
            }
            self.search.clear();
            self.focus = None;
            self.open = true;
        }
        let before = self.shell.selected_nav_row();
        if let Some(slug) = page {
            self.shell.open_page(slug);
        } else if fresh {
            // Opens only while it is listed: nothing works until the reader has seen it.
            self.shell.open_page(crate::PERMISSIONS_PAGE);
        }
        if page.is_some() {
            // A page that is not offered may lead back to the one on the screen.
            self.resolve_current();
        }
        host.apply(WindowCommand::Present);
        // The page on the screen stays as it is: built again it would lose its drafts and dialog.
        if fresh || self.shell.selected_nav_row() != before {
            self.show_current(host);
        }
        // Who asks for About is sent to its problems, also when About is on the screen. An open
        // question keeps the keyboard.
        if page == Some(SectionId::About.id())
            && !self.phase.sheet_open()
            && let Some(current) = self.page()
        {
            let tree = current.tree();
            let heading = tree.root().id.keyed("group", "warnings");
            if tree.get(&heading).is_some_and(|node| {
                node.children.iter().any(|card| {
                    card.children.iter().any(|row| {
                        row.children
                            .iter()
                            .any(|node| node.kind == crate::toolkit::component::NodeKind::Button)
                    })
                })
            }) {
                self.focus = Some(heading.clone());
                host.apply(WindowCommand::Focus(heading));
            }
        }
    }

    pub(super) fn dismiss_dialog(&mut self) {
        if let Some(dialogs) = &mut self.dialogs
            && let Some(generation) = dialogs.generation()
        {
            dialogs.dismiss(generation);
        }
    }

    pub(super) fn closed(&mut self) {
        self.open = false;
        self.history = history::History::default();
        // Their answers belong to this window, so the next one does not hear them.
        self.expired
            .extend(self.waiting.drain(..).map(|(_, change)| change));
        self.resend.clear();
        self.edited.clear();
        self.page_sheet = false;
        self.questions.clear();
        self.dismiss_dialog();
        self.retext_pending = false;
        self.phase = WindowPhase::Stale;
        self.leave_page();
        self.page = None;
        self.left.clear();
        self.page_toast = None;
        self.copying = None;
        self.pending_open = None;
        self.folder_owner_closed();
        self.notices.borrow_mut().close();
        if self.toast.take().is_some() {
            self.notices.borrow_mut().expire();
        }
    }

    /// Tells the band what the session holds now, so it offers no change that no longer fits.
    pub(super) fn follow_session(&mut self) {
        let Some(now) = self.snapshot() else { return };
        let mut notices = self.notices.borrow_mut();
        if let Some(before) = &self.seen {
            notices.follow(before, &now);
        } else {
            notices.follow_configuration(&now);
        }
        notices.offer_layout_suggestion(&now.layout_suggestions);
        notices.offer_swap(&now.swap_offer, &now.swap_undo);
        self.seen = Some(now);
    }

    pub(super) fn navigate(&mut self, section: SectionId, host: &mut dyn WindowHost) {
        self.shell.select(section);
        self.show_current(host);
    }

    /// Tells the page shown that it goes away, so it ends what it armed outside itself.
    pub(super) fn leave_page(&mut self) {
        self.invalidate_folder_choice();
        if let Some(page) = self.page.as_deref_mut() {
            page.leave();
        }
    }

    /// The native owner is going away. Forget its chooser before dismissal can
    /// deliver a reply, without returning focus to a control on the old window.
    pub fn folder_owner_closed(&mut self) {
        self.pending_folder = None;
    }

    pub(super) fn invalidate_folder_choice(&mut self) {
        if let Some((_, action)) = &mut self.pending_folder {
            *action = None;
        }
    }

    pub(super) fn reopen_page(&mut self) {
        self.leave_page();
        self.pending_open = None;
        self.page_toast = None;
        if std::mem::take(&mut self.page_sheet) {
            self.phase.sheet_closed();
        }
        let shown = self.shell.shown();
        if let Some(page) = self.page.take().filter(|page| page.section() != shown) {
            self.left.retain(|kept| kept.section() != page.section());
            self.left.push(page);
        }
        self.page = if self.shell.permission_open() {
            None
        } else if let Some(at) = self.left.iter().position(|kept| kept.section() == shown) {
            let mut page = self.left.swap_remove(at);
            // The page shows the session as it is now; its drafts stay.
            page.session_changed();
            Some(page)
        } else {
            self.pages.as_ref().and_then(|pages| pages.open(shown).ok())
        };
    }

    pub(super) fn resolve_current(&self) -> bool {
        if self.shell.permission_open() {
            return false;
        }
        let wanted = self.shell.shown();
        let Some(pages) = &self.pages else {
            return false;
        };
        let offered = pages.resolve(wanted);
        if offered == wanted {
            return false;
        }
        self.shell.select(offered);
        true
    }

    pub(super) fn show_current(&mut self, host: &mut dyn WindowHost) {
        self.resolve_current();
        self.show_resolved(host);
    }

    pub(super) fn show_resolved(&mut self, host: &mut dyn WindowHost) {
        self.reopen_page();
        if self.shell.permission_open() {
            host.apply(WindowCommand::ShowPermissions);
        } else {
            host.apply(WindowCommand::Show(self.shell.shown()));
        }
        let row = self.shell.selected_nav_row();
        self.focus = Some(row.clone());
        host.apply(WindowCommand::Focus(row));
    }

    pub(super) fn with_page(
        &mut self,
        call: impl FnOnce(&mut (dyn PreferencesPage + 'static)) -> Vec<PageEffect>,
    ) -> Vec<PageEffect> {
        self.page.as_deref_mut().map(call).unwrap_or_default()
    }

    pub(super) fn retext(&mut self, host: &mut dyn WindowHost) {
        // A left page speaks the new language too and keeps its drafts; one that cannot opens
        // anew when the reader comes back.
        let localizer = Rc::clone(&self.localizer);
        self.left.retain_mut(|page| page.retext(&localizer));
        if !self
            .page
            .as_deref_mut()
            .is_some_and(|page| page.retext(&self.localizer))
        {
            self.reopen_page();
        }
        host.apply(WindowCommand::Retext);
        if let Some(node) = self.focus.clone() {
            host.apply(WindowCommand::Focus(node));
        }
    }
}
