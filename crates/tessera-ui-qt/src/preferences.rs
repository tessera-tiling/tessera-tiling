// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window: its pages, navigation and pictures.
//!
//! The Qt side of the window contract: [`QtHost`] obeys every [`WindowCommand`] the core
//! [`WindowController`](tessera_ui::preferences::window_controller::WindowController) sends. It
//! keeps the view state the window shows (what is on screen, which timer is armed) and hands each
//! command to the native sink, which drives the QML window.

pub mod app;
pub mod navigation;
pub mod pages {
    //! One module per page: what the Qt window reads of it, beside the bridge that exposes it.

    pub mod about;
    pub mod areas;
    pub mod layouts;
    pub mod settings;
}
pub mod pictures;
pub mod shell;
pub mod toast;
pub mod widgets;
pub mod window;

use std::time::Duration;

use tessera_ui::SectionId;
use tessera_ui::preferences::window_controller::{TimerId, WindowCommand, WindowHost};
use tessera_ui::toolkit::id::NodeId;

/// What the QML window does with one command (set by the window's composition root).
pub type NativeSink = Box<dyn FnMut(WindowCommand)>;

/// The window as the reader sees it, followed command by command.
#[derive(Default)]
pub struct QtHost {
    native: Option<NativeSink>,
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

impl QtHost {
    #[must_use]
    pub fn new(native: NativeSink) -> Self {
        Self {
            native: Some(native),
            ..Self::default()
        }
    }

    #[must_use]
    pub const fn visible(&self) -> bool {
        self.visible
    }

    #[must_use]
    pub const fn section(&self) -> Option<SectionId> {
        self.section
    }

    #[must_use]
    pub const fn toast_shown(&self) -> bool {
        self.toast
    }

    #[must_use]
    pub const fn toast_lifetime(&self) -> Option<Duration> {
        self.toast_lifetime
    }

    #[must_use]
    pub const fn question_open(&self) -> bool {
        self.question
    }

    #[must_use]
    pub const fn focused(&self) -> Option<&NodeId> {
        self.focused.as_ref()
    }

    #[must_use]
    pub fn armed(&self) -> &[TimerId] {
        &self.armed
    }

    #[must_use]
    pub const fn narrow(&self) -> bool {
        self.narrow
    }
}

impl WindowHost for QtHost {
    fn apply(&mut self, command: WindowCommand) {
        let after_toast = std::mem::take(&mut self.after_toast);
        match &command {
            WindowCommand::Present => self.visible = true,
            WindowCommand::Close => {
                self.visible = false;
                self.question = false;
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
        if let Some(native) = &mut self.native {
            native(command);
        }
    }
}
