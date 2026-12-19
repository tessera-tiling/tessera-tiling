// SPDX-License-Identifier: GPL-3.0-or-later
//! What the preferences window shows, as the core's `WindowController` commands it: the iced
//! host records each command here before it draws, and draws only from here.

use std::time::Duration;

use tessera_ui::SectionId;
use tessera_ui::preferences::window_controller::{TimerId, WindowCommand, WindowHost};
use tessera_ui::toolkit::id::NodeId;

/// The observable state of the iced preferences window.
#[derive(Debug, Default)]
pub struct WindowState {
    visible: bool,
    section: Option<SectionId>,
    toast: bool,
    toast_lifetime: Option<Duration>,
    question: bool,
    focused: Option<NodeId>,
    armed: Vec<TimerId>,
    narrow: bool,
    after_toast: bool,
}

impl WindowState {
    /// The sections of the section list, top to bottom, in the core's order.
    #[must_use]
    pub fn sidebar_order() -> &'static [SectionId] {
        SectionId::all()
    }

    /// Whether the window is on screen.
    #[must_use]
    pub const fn visible(&self) -> bool {
        self.visible
    }

    /// The section whose page is on screen; `None` on the permissions page.
    #[must_use]
    pub const fn section(&self) -> Option<SectionId> {
        self.section
    }

    /// Whether a toast floats over the page.
    #[must_use]
    pub const fn toast_shown(&self) -> bool {
        self.toast
    }

    /// How long the core keeps the last toast shown.
    #[must_use]
    pub const fn toast_lifetime(&self) -> Option<Duration> {
        self.toast_lifetime
    }

    /// Whether a question of the core is open.
    #[must_use]
    pub const fn question_open(&self) -> bool {
        self.question
    }

    /// The node the core gave keyboard focus.
    #[must_use]
    pub const fn focused(&self) -> Option<&NodeId> {
        self.focused.as_ref()
    }

    /// The timers armed and not yet fired, oldest first.
    #[must_use]
    pub fn armed(&self) -> &[TimerId] {
        &self.armed
    }

    /// Whether the window is in its narrow form: the section list folds into a pick list.
    #[must_use]
    pub const fn narrow(&self) -> bool {
        self.narrow
    }

    /// Keeps what `command` changes of the window.
    pub fn record(&mut self, command: &WindowCommand) {
        let after_toast = std::mem::replace(&mut self.after_toast, false);
        match command {
            WindowCommand::Present => self.visible = true,
            WindowCommand::Close => {
                self.visible = false;
                self.question = false;
                self.toast = false;
                self.armed.clear();
            }
            WindowCommand::Show(section) => self.section = Some(*section),
            WindowCommand::ShowPermissions => self.section = None,
            WindowCommand::ShowToast(_) => {
                self.toast = true;
                self.after_toast = true;
            }
            WindowCommand::HideToast => self.toast = false,
            WindowCommand::ArmTimer(id, after) => {
                if after_toast {
                    self.toast_lifetime = Some(*after);
                }
                self.armed.push(*id);
            }
            WindowCommand::OpenQuestion(_) => self.question = true,
            WindowCommand::CloseQuestion => self.question = false,
            WindowCommand::Focus(node) => self.focused = Some(node.clone()),
            WindowCommand::Form { narrow } => self.narrow = *narrow,
            _ => {}
        }
    }
}

impl WindowHost for WindowState {
    fn apply(&mut self, command: WindowCommand) {
        self.record(&command);
    }
}
