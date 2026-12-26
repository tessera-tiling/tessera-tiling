// SPDX-License-Identifier: GPL-3.0-or-later
//! Accessibility permission: the model of its state and the panel that shows it.
//!
//! The Accessibility permission (macOS TCC): its one OS call, and the core's page state beside it.
//!
//! Tessera cannot move another app's window without the user's Accessibility grant, and the
//! grant can be withdrawn at any time. The state machine, the poll rule and the listing rule
//! are `tessera-ui`'s ([`PermissionPageState`]); this module only holds that state
//! beside the host's own call, `AXIsProcessTrusted*`, which sits behind [`PermissionProbe`].

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]
// The single `AXIsProcessTrusted` FFI call lives here.
#![allow(unsafe_code)]

#[allow(unsafe_code)]
pub mod view;

use std::cell::RefCell;
use std::rc::Rc;

pub use tessera_ui::preferences::pages::permission::PermissionState;
use tessera_ui::preferences::pages::permission::{PermissionPageState, PermissionProbe};
use tessera_ui::toolkit::id::{NodeId, Surface};
pub use tessera_ui_platform_macos::permission::{SystemProbe, accessibility_trusted};

/// The window node, under which the content of the page hangs.
pub fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// The node the page hangs under, as the window holds its pages.
pub fn content_id() -> NodeId {
    window_id().child("content")
}

/// The grant the preferences page shows and asks for: the core's page state beside the host's
/// own call. It decides nothing: whether a request means anything, where the grant stands
/// after an answer and whether the sidebar lists the page are the core's.
pub struct Grant {
    page: PermissionPageState,
    probe: Rc<dyn PermissionProbe>,
}

impl Grant {
    pub(crate) fn set_waiting(&mut self, waiting: bool) {
        self.page.set_waiting(waiting);
    }
    /// The grant as `probe` reports it now.
    fn new(probe: Rc<dyn PermissionProbe>) -> Self {
        let mut grant = Self {
            page: PermissionPageState::new(&content_id()),
            probe,
        };
        grant.refresh();
        grant
    }

    /// The page state the core declares: the tree it shows and where the grant stands.
    pub fn page(&self) -> &PermissionPageState {
        &self.page
    }

    /// Names the Settings pane the page tells the user to open.
    pub fn set_pane(&mut self, pane: tessera_ui::preferences::pages::permission::PermissionPane) {
        self.page.set_pane(pane);
    }

    /// Whether windows are organized, which the page says once the grant stands; `true` when it
    /// moved.
    pub fn set_tiling(&mut self, tiling: bool) -> bool {
        self.page.set_tiling(tiling)
    }

    /// Where the grant stands.
    pub fn state(&self) -> PermissionState {
        self.page.state()
    }

    /// Whether the sidebar lists the page (the core's rule).
    pub fn listed(&self) -> bool {
        self.page.listed()
    }

    /// Reads the grant again, never prompting; `true` when the core's state moved.
    pub fn refresh(&mut self) -> bool {
        self.page.observe(self.probe.is_trusted())
    }

    /// The user asked for access: the core says whether that can change anything, the host
    /// asks the system to prompt, and the core takes the answer; `true` when its state moved.
    pub fn request(&mut self) -> bool {
        self.state().can_request() && self.page.observe(self.probe.is_trusted_prompting())
    }

    /// One press of a "Give permission…" button outside the page, as the core orders it.
    pub fn ask(&mut self, open_settings: impl FnOnce()) {
        self.page.ask(&*self.probe, open_settings);
    }
}

/// The one grant the preferences page shows and asks for, shared by the host and the
/// windows it opens so a withdrawn grant stays `Revoked` across a rebuild.
pub type SystemPermission = Rc<RefCell<Grant>>;

/// The grant as the process has it now.
pub fn system_permission() -> SystemPermission {
    permission_with(Rc::new(SystemProbe))
}

/// The grant as `probe` reports it: the seam that lets a test never reach the OS call.
pub fn permission_with(probe: Rc<dyn PermissionProbe>) -> SystemPermission {
    Rc::new(RefCell::new(Grant::new(probe)))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    struct FakeProbe {
        trusted: Cell<bool>,
        prompts: Cell<u32>,
    }

    impl PermissionProbe for FakeProbe {
        fn is_trusted(&self) -> bool {
            self.trusted.get()
        }
        fn is_trusted_prompting(&self) -> bool {
            self.prompts.set(self.prompts.get() + 1);
            self.trusted.get()
        }
    }

    fn fake(trusted: bool) -> Rc<FakeProbe> {
        Rc::new(FakeProbe {
            trusted: Cell::new(trusted),
            prompts: Cell::new(0),
        })
    }

    #[test]
    fn starts_denied_when_untrusted_and_granted_when_trusted() {
        assert_eq!(
            permission_with(fake(false)).borrow().state(),
            PermissionState::Denied
        );
        assert_eq!(
            permission_with(fake(true)).borrow().state(),
            PermissionState::Granted
        );
    }

    #[test]
    fn a_refused_prompt_leaves_the_state_denied() {
        let probe = fake(false);
        let permission = permission_with(probe.clone());
        assert!(!permission.borrow_mut().request());
        assert_eq!(probe.prompts.get(), 1);
        assert_eq!(permission.borrow().state(), PermissionState::Denied);
    }

    #[test]
    fn a_press_outside_the_page_prompts_once_and_opens_the_settings() {
        let probe = fake(false);
        let permission = permission_with(probe.clone());
        let panes = Cell::new(0);
        for press in 1..=2 {
            permission.borrow_mut().ask(|| panes.set(panes.get() + 1));
            assert_eq!((probe.prompts.get(), panes.get()), (1, press));
            assert!(permission.borrow().page().asked());
        }
        probe.trusted.set(true);
        permission.borrow_mut().refresh();
        assert!(!permission.borrow().page().asked());
    }

    #[test]
    fn the_injected_pane_reaches_the_page_text() {
        use tessera_ui::preferences::pages::permission::PermissionPane;

        fn has_text(node: &tessera_ui::toolkit::component::TreeNode, id: &str) -> bool {
            node.text.as_ref().is_some_and(|text| text.id == id)
                || node.children.iter().any(|child| has_text(child, id))
        }
        let permission = permission_with(fake(false));
        let step =
            |p: &SystemPermission| has_text(&p.borrow().page().tree(), "ui-permission-step-2");
        assert!(step(&permission));
        permission
            .borrow_mut()
            .set_pane(PermissionPane::AppProtectionOverride);
        assert!(!step(&permission));
        assert!(has_text(
            &permission.borrow().page().tree(),
            "ui-permission-step-2-override"
        ));
    }
}
