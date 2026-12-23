// SPDX-License-Identifier: GPL-3.0-or-later
//! Which secondary surface of the Preferences window is open, and the tree of that
//! one. At most one is open. A page or the tray asks the window with a [`DialogRequest`]; the
//! window passes it to [`DialogsState::open`]; a peer sends what the user did to a node
//! ([`UiEvent::Control`](crate::toolkit::event::UiEvent)) and [`DialogsState::on_event`]
//! answers. A library keeps no state of its own: it realizes [`DialogsState::tree`] and removes
//! the dialog by id when that is `None`.
//!
//! The rules of the questions are not copied: the restore question follows
//! [`ResetLayoutsConfirmation`] and the consent question follows [`IntegrationFlow`]. The
//! change an integration runs is the window's work; the page that offers the integration
//! keeps whether one runs.

use super::{
    add_to_cycle, button, confirm_button_id, consent, default_button, reset_layouts, sheet,
    sheet_id, shortcuts_cheat_sheet, window_id,
};
use crate::integration::{
    Confirmed, FlowRefusal, IntegrationAction, IntegrationFlow, IntegrationStatus,
};
use crate::preferences::edit::Edit;
use crate::preferences::{PreferencesChange, ResetLayoutsConfirmation};
use crate::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::id::NodeId;
use crate::toolkit::input::CopyRequest;
use tessera_core::layout::LayoutId;

/// One entry in the keyboard shortcuts cheat sheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheatSheetEntry {
    pub section: tessera_i18n::Message,
    pub label: String,
    pub keycaps: Vec<String>,
}

/// What a page or the tray asks the window to open.
#[derive(Clone, Debug, PartialEq)]
pub enum DialogRequest {
    RestorePage {
        body: crate::toolkit::component::TextRef,
        count: usize,
    },
    FileWarnings(Vec<String>),
    /// The request that opens the layout-reset confirmation.
    ResetLayouts,
    /// The consent question of one integration change, on the status the session reports.
    Consent {
        action: IntegrationAction,
        status: IntegrationStatus,
    },
    /// The sheet that adds one of the layouts `outside` the cycle to it.
    AddToCycle {
        outside: Vec<LayoutId>,
        /// The drawn values the layout pictures of the sheet are drawn with.
        drawn: Box<DrawnValues>,
    },
    /// The keyboard shortcuts cheat sheet grouped by section with keycaps and a Markdown copy button.
    ShortcutsCheatSheet {
        entries: Vec<CheatSheetEntry>,
        markdown: String,
    },
}

/// Why [`DialogsState::open`] opened nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum DialogRefusal {
    /// Another one is open.
    #[error("dialog-busy")]
    Busy,
    /// The integration flow does not offer the change.
    #[error("dialog-flow-refused: {0:?}")]
    Flow(FlowRefusal),
}

/// What an event did to the open dialog.
#[derive(Debug)]
pub enum DialogResult {
    RestorePage,
    /// The event does not fit the dialog: nothing changed.
    Unchanged,
    /// The user answered no, or closed the sheet: the dialog is gone and nothing changed.
    Closed,
    /// The user confirmed the restore: the window sends the change to the session and says
    /// [`RESET_LAYOUTS_DONE_ID`](crate::preferences::RESET_LAYOUTS_DONE_ID) once it is applied.
    Submit(PreferencesChange),
    /// The user confirmed an integration change: the window runs it. Only one confirm
    /// mints it.
    Run(Confirmed),
    /// The user chose a layout in the add sheet: the caller adds it to the cycle.
    Add(LayoutId),
}

/// Names one opening of a dialog. A native surface keeps the generation it was opened with, so a
/// close it reports late can only close that dialog, never a later one opened in its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogGeneration(u64);

impl std::fmt::Display for DialogGeneration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The state of the secondary surfaces under the Preferences window.
pub struct DialogsState {
    window: NodeId,
    reset: ResetLayoutsConfirmation,
    integration: IntegrationFlow,
    open: Option<Open>,
    copy: Option<CopyRequest>,
    last_generation: u64,
}

struct Open {
    request: DialogRequest,
    generation: DialogGeneration,
    tree: Tree,
}

impl Default for DialogsState {
    fn default() -> Self {
        Self::new()
    }
}

impl DialogsState {
    /// No dialog open.
    #[must_use]
    pub fn new() -> Self {
        Self {
            window: window_id(),
            reset: ResetLayoutsConfirmation::default(),
            integration: IntegrationFlow::default(),
            open: None,
            copy: None,
            last_generation: 0,
        }
    }

    /// Opens the dialog `request` names. While one is open it refuses and changes nothing.
    pub fn open(&mut self, request: DialogRequest) -> Result<(), DialogRefusal> {
        if self.open.is_some() {
            return Err(DialogRefusal::Busy);
        }
        let node = match &request {
            DialogRequest::RestorePage { body, count } => {
                use crate::toolkit::component::{TextArg, TextRef};
                use tessera_i18n::ids::*;
                let mut q = super::question(
                    &self.window,
                    "restore-page",
                    super::QuestionContent {
                        title: TextRef::new(UI_RESTORE_PAGE),
                        body: body.clone(),
                        cancel: TextRef::new(UI_RESET_LAYOUTS_CANCEL),
                        confirm: TextRef::new(UI_RESTORE_CONFIRM)
                            .arg("count", TextArg::Count(*count as i64)),
                        destructive: false,
                    },
                );
                q.layout.scrolls = true;
                q.children[0].layout.scrolls = true;
                q.children[0].layout.max_height = Some(320);
                q
            }
            DialogRequest::FileWarnings(lines) => file_warnings(&self.window, lines),
            DialogRequest::ResetLayouts => {
                self.reset.request();
                reset_layouts(&self.window)
            }
            DialogRequest::Consent { action, status } => {
                self.integration
                    .request(*action, &status.state)
                    .map_err(DialogRefusal::Flow)?;
                consent(&self.window, *action, status)
            }
            DialogRequest::AddToCycle { outside, drawn } => {
                add_to_cycle(&self.window, outside, drawn)
            }
            DialogRequest::ShortcutsCheatSheet { entries, .. } => {
                shortcuts_cheat_sheet(&self.window, entries)
            }
        };
        let tree = Tree::new(node).expect("the nodes of a dialog are unique and nested under it");
        self.last_generation += 1;
        let generation = DialogGeneration(self.last_generation);
        self.open = Some(Open {
            request,
            tree,
            generation,
        });
        Ok(())
    }

    /// The node of the open dialog, `None` when nothing is open: the realizer then removes it.
    pub fn tree(&self) -> Option<&Tree> {
        self.open.as_ref().map(|open| &open.tree)
    }

    /// Whether a dialog is open.
    pub const fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The generation of the open dialog, `None` when nothing is open.
    pub fn generation(&self) -> Option<DialogGeneration> {
        self.open.as_ref().map(|open| open.generation)
    }

    /// Whether `node` belongs to the open dialog. A modal dialog takes all input, so a node it
    /// does not own answering means the native surface closed first.
    pub fn owns(&self, node: &NodeId) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.tree.get(node).is_some())
    }

    /// The native surface of `generation` was dismissed without a press on one of its buttons.
    /// Closes the dialog only while it is still that one: a late report for an earlier dialog
    /// changes nothing.
    pub fn dismiss(&mut self, generation: DialogGeneration) {
        if self.generation() == Some(generation) {
            self.close();
        }
    }

    /// The text the last input asked the window to copy to the clipboard, if any.
    pub const fn copy_request(&self) -> Option<&CopyRequest> {
        self.copy.as_ref()
    }

    /// What the user did to the node `node` of the open dialog. Only a press on one of its
    /// buttons or cards does anything; every other node or edit changes nothing. A confirmed
    /// restore is [`DialogResult::Submit`]: the window sends the change, and the dialog is
    /// already gone, since the user had answered.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> DialogResult {
        self.copy = None;
        let Some(open) = &self.open else {
            return DialogResult::Unchanged;
        };
        let id = open.tree.root().id.clone();
        if input != Edit::Press || open.tree.get(node).is_none() {
            return DialogResult::Unchanged;
        }
        if default_button(open.tree.root()).as_ref() == Some(node) {
            self.close();
            return DialogResult::Closed;
        }
        if *node == super::confirm_button_id(&id) {
            return self.confirm();
        }
        if *node == super::cheat_sheet_copy_button(&self.window)
            && let DialogRequest::ShortcutsCheatSheet { markdown, .. } = &open.request
        {
            self.copy = Some(CopyRequest {
                text: markdown.clone(),
                confirmation: tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET_COPIED,
            });
            return DialogResult::Unchanged;
        }
        let chosen = match &open.request {
            DialogRequest::AddToCycle { outside, .. } => outside
                .iter()
                .copied()
                .find(|&layout| *node == super::catalog_card_id(&id, layout)),
            _ => None,
        };
        chosen.map_or(DialogResult::Unchanged, |layout| {
            self.close();
            DialogResult::Add(layout)
        })
    }

    fn confirm(&mut self) -> DialogResult {
        let Some(open) = self.open.take() else {
            return DialogResult::Unchanged;
        };
        match open.request {
            DialogRequest::RestorePage { .. } => DialogResult::RestorePage,
            DialogRequest::FileWarnings(_) => {
                DialogResult::Submit(PreferencesChange::ReloadConfiguration)
            }
            DialogRequest::ResetLayouts => self
                .reset
                .confirm()
                .map_or(DialogResult::Unchanged, DialogResult::Submit),
            DialogRequest::Consent { .. } => {
                let confirmed = self.integration.confirm();
                // The change runs in the window, and the page of the integration reports it.
                self.integration.finish();
                confirmed.map_or(DialogResult::Unchanged, DialogResult::Run)
            }
            DialogRequest::AddToCycle { .. } | DialogRequest::ShortcutsCheatSheet { .. } => {
                DialogResult::Unchanged
            }
        }
    }

    fn close(&mut self) {
        self.open = None;
        self.reset.cancel();
        self.integration.cancel();
    }
}

/// The settings of the file that were ignored: their names and a safe reason, never the value a
/// line of the file holds.
pub fn file_warnings(window: &NodeId, lines: &[String]) -> TreeNode {
    use crate::preferences::problems::label;
    let id = sheet_id(window, "file-warnings");
    let entries = lines.iter().enumerate().map(|(index, line)| {
        TreeNode::new(id.keyed("entry", index.to_string()), NodeKind::Note)
            .with_text(TextRef::verbatim(line.clone()))
    });
    sheet(
        window,
        "file-warnings",
        label("ui-problem-file"),
        entries.chain([button(confirm_button_id(&id), label("ui-problem-reread"))]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> DialogsState {
        DialogsState::new()
    }

    #[test]
    fn stale_dismissal_does_not_close_a_reopened_dialog() {
        let mut dialogs = state();
        dialogs
            .open(DialogRequest::ResetLayouts)
            .expect("first open");
        let first = dialogs.generation().expect("open dialog has a generation");
        dialogs.dismiss(first);

        dialogs
            .open(DialogRequest::ResetLayouts)
            .expect("reopen after dismissal");
        let second = dialogs
            .generation()
            .expect("reopened dialog has a generation");
        assert_ne!(first, second);

        dialogs.dismiss(first);
        assert!(
            dialogs.is_open(),
            "a close for the earlier dialog must not close this one"
        );

        dialogs.dismiss(second);
        assert!(!dialogs.is_open());
    }
}
