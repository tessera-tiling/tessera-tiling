// SPDX-License-Identifier: GPL-3.0-or-later
//! ShellFacts: what the tests read back of the shell of the window.

use super::*;

/// A live view of the core's state of the open window, for the native runner: each question
/// asks the controller as it is now.
#[derive(Clone, Copy, Debug)]
pub struct ShellFacts(());

impl ShellFacts {
    pub(super) fn read<R>(f: impl FnOnce(&ShellState) -> R) -> R {
        with_shell(f).expect("the window of the process has a controller")
    }
    /// The section shown.
    pub fn shown(&self) -> SectionId {
        Self::read(ShellState::shown)
    }
    /// Whether the window is narrow.
    pub fn narrow(&self) -> bool {
        Self::read(ShellState::narrow)
    }
    /// Whether the permissions row is listed, and whether it is the selected one.
    pub fn permission_row(&self) -> Option<bool> {
        Self::read(ShellState::permission_row)
    }
    /// Whether the permissions page is the one open.
    pub fn permission_open(&self) -> bool {
        Self::read(ShellState::permission_open)
    }
    /// The sidebar row that is selected.
    pub fn selected_nav_row(&self) -> NodeId {
        Self::read(ShellState::selected_nav_row)
    }
    /// The row of the permissions page.
    pub fn permission_nav_row(&self) -> NodeId {
        Self::read(ShellState::permission_nav_row)
    }
    /// The page the window shows now, with the dialog the page holds.
    pub fn page_tree(&self) -> Option<Tree> {
        Self::page(|page| page.tree().cloned())
    }
    /// The native view of the node `id` of the page.
    pub fn page_view(&self, id: &NodeId) -> Option<Retained<NSView>> {
        Self::page(|page| page.view(id))
    }
    fn page<R>(f: impl FnOnce(&PageView) -> Option<R>) -> Option<R> {
        PREFS.with_borrow(|prefs| f(&prefs.as_ref()?.mounted.borrow().as_ref()?.view))
    }
}

/// The core's state of the open window, for the native runner; `None` without a window.
pub fn shell_for_test() -> Option<ShellFacts> {
    APP.with_borrow(Option::is_some).then_some(ShellFacts(()))
}

/// Tells the controller the language of the model changed, as a reload would, for the
/// native runner.
pub fn mark_stale_for_test() {
    if let Some(app) = APP.with_borrow(Clone::clone) {
        app.follow_language();
        app.post(WindowInput::ModelChanged);
    }
}
