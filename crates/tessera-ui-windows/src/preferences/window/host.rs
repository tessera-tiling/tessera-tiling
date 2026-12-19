// SPDX-License-Identifier: GPL-3.0-or-later
//! The window host, the page renderer and the platform seam the coordinator drives.

use super::*;

impl WindowPicker for OwnerPicker {
    fn begin(&self, done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError> {
        *self.pending.borrow_mut() = Some(done);
        let receiver = self.channel.borrow().begin_pick();
        (self.wait)(receiver);
        Ok(())
    }

    fn cancel(&self) {
        *self.pending.borrow_mut() = None;
        self.channel.borrow().cancel_pick();
    }
}

/// Immediate-mode [`PageRenderer`] for WinUI: stores the latest core page tree for the next
/// `windows-reactor` `view()` pass and records single-control refresh requests.
#[derive(Default)]
pub struct WinUiRenderer {
    pub(super) tree: Option<Tree>,
    pub(super) refreshed: Vec<NodeId>,
    pub(super) revision: u64,
}

impl WinUiRenderer {
    /// The last tree rendered by the controller.
    #[must_use]
    pub const fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// Monotonic counter incremented on every `render` or `refresh`.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Nodes explicitly refreshed since the last call.
    pub fn take_refreshed(&mut self) -> Vec<NodeId> {
        std::mem::take(&mut self.refreshed)
    }

    /// Clears the rendered tree (when the window closes).
    pub fn clear(&mut self) {
        self.tree = None;
        self.refreshed.clear();
    }
}

impl PageRenderer for WinUiRenderer {
    fn render(&mut self, tree: &Tree) -> Result<(), RealizeError> {
        self.tree = Some(tree.clone());
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    fn refresh(&mut self, node: &NodeId) {
        self.refreshed.push(node.clone());
        self.revision = self.revision.wrapping_add(1);
    }
}

/// Native command sink notified after [`WinUiHost`] records each [`WindowCommand`].
pub type NativeSink = Box<dyn FnMut(WindowCommand)>;

/// The Windows side of the window contract: obeys every [`WindowCommand`] from
/// [`WindowController`], mirrors observable window state for the contract kit and `view()`, and
/// forwards commands to the native sink.
#[derive(Default)]
pub struct WinUiHost {
    pub(super) native: Option<NativeSink>,
    pub(super) visible: bool,
    pub(super) section: Option<SectionId>,
    pub(super) toast: bool,
    pub(super) toast_lifetime: Option<Duration>,
    pub(super) question: bool,
    pub(super) question_gen: u64,
    pub(super) focused: Option<NodeId>,
    pub(super) focus_seq: u64,
    pub(super) announced: Option<tessera_ui::toolkit::component::TextRef>,
    pub(super) announce_seq: u64,
    pub(super) armed: Vec<TimerId>,
    pub(super) narrow: bool,
    pub(super) after_toast: bool,
}

impl WinUiHost {
    /// Creates a host forwarding every command to `native`.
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
    pub const fn question_gen(&self) -> u64 {
        self.question_gen
    }

    #[must_use]
    pub const fn focused(&self) -> Option<&NodeId> {
        self.focused.as_ref()
    }

    #[must_use]
    pub const fn focus_seq(&self) -> u64 {
        self.focus_seq
    }

    /// The last text the core asked the screen reader to say.
    #[must_use]
    pub const fn announced(&self) -> Option<&tessera_ui::toolkit::component::TextRef> {
        self.announced.as_ref()
    }

    /// Counts the announcements, so the window raises each one once.
    #[must_use]
    pub const fn announce_seq(&self) -> u64 {
        self.announce_seq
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

impl WindowHost for WinUiHost {
    fn apply(&mut self, command: WindowCommand) {
        let after_toast = std::mem::replace(&mut self.after_toast, false);
        match &command {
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
            WindowCommand::OpenQuestion(_) => {
                self.question = true;
                self.question_gen = self.question_gen.wrapping_add(1);
            }
            WindowCommand::CloseQuestion => self.question = false,
            WindowCommand::Focus(node) => {
                self.focused = Some(node.clone());
                self.focus_seq = self.focus_seq.wrapping_add(1);
            }
            WindowCommand::Form { narrow } => self.narrow = *narrow,
            WindowCommand::Announce(text) => {
                self.announced = Some(text.clone());
                self.announce_seq = self.announce_seq.wrapping_add(1);
            }
            WindowCommand::Render
            | WindowCommand::Refresh(_)
            | WindowCommand::ClearSearch
            | WindowCommand::Retext
            | WindowCommand::SetScheme
            | WindowCommand::Submit(_)
            | WindowCommand::Copy(_)
            | WindowCommand::OpenUrl(_)
            | WindowCommand::OpenPageTarget(..)
            | WindowCommand::ChooseFolder(..)
            | WindowCommand::RunIntegration(_)
            | WindowCommand::About(_) => {}
        }
        if let Some(native) = &mut self.native {
            native(command);
        }
    }
}

/// Copies text to the clipboard; returns `None` on success or `Some(reason)` on failure.
pub type CopyHandler = Rc<dyn Fn(&str) -> Option<String>>;

/// Opens a target; when `id` is `Some`, reports the outcome via [`WindowInput::PageTargetOpened`].
pub type OpenTargetHandler = Rc<dyn Fn(&OwnerChannel, Option<PageOpenId>, OpenTarget)>;

/// Platform callbacks injected into [`WinUiApp`] so the live WinUI component and host-neutral
/// tests share the exact same controller loop.
#[derive(Clone)]
pub struct WinUiPlatform {
    /// Arms a one-shot timer; when it fires, posts [`WindowInput::Timer`].
    pub arm_timer: Rc<dyn Fn(TimerId, Duration)>,
    /// Copies text to the clipboard; returns `None` on success or `Some(reason)` on failure.
    pub copy: CopyHandler,
    /// Opens a target; when `id` is `Some`, reports the outcome via [`WindowInput::PageTargetOpened`].
    pub open_target: OpenTargetHandler,
    /// Awaits a cross-thread change reply and calls [`WinUiApp::complete_change`].
    pub wait_change: WaitChange,
    /// Awaits a cross-thread pick outcome and calls [`WinUiApp::finish_pick`].
    pub wait_pick: WaitPick,
    /// Hook for native window commands (`Present`, `Close`, `CloseQuestion`, `SetScheme`, etc.).
    pub on_native: Rc<dyn Fn(&WindowCommand)>,
    /// The pages of the sections the extensions of the build add.
    pub sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
}
