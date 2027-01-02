// SPDX-License-Identifier: GPL-3.0-or-later
//! Native preferences window built with `objc2-app-kit`: a sidebar that mirrors the shared
//! section table of `tessera-ui`, a detail pane for the page of the section shown, and a
//! permissions page that shows the macOS Accessibility grant (see
//! [`crate::preferences::permission`]).
//!
//! The window decides nothing. The core [`WindowController`] holds the section, the page, the
//! questions, the toast, the timers and the Escape layers; this file is its [`WindowHost`]: it
//! carries out each [`WindowCommand`] with AppKit views and reports what the reader did as a
//! [`WindowInput`]. The page body is the tree the core's page declares, realized by
//! [`PageView`](crate::preferences::render::PageView).
//!
//! Real-session smoke on a Mac host is pending; the AppKit code builds and its unit tests run
//! natively on macOS.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::rc::Rc;

use tessera_ui::preferences::change_port::{ChangePort, Reply};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};

/// The anchor that opens the pane holding the window-control grant: Accessibility before macOS
/// 27.3, "System & App Protection Override" from 27.3 (verified on 27.3 build 26C60, see the
/// `fix-macos-27-permission-pane` design); one anchor serves both, only the texts differ.
const ACCESSIBILITY_PANE: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

/// What the window needs from the application: the model it shows now and
/// where an edit goes (it answers with the refusal, if any).
#[derive(Clone)]
pub struct PrefsHost {
    pub snapshot: Rc<dyn Fn() -> PreferencesModel>,
    pub on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
    /// The open windows the rule editor and the Session page offer, read when a picker opens.
    pub open_windows: Rc<dyn Fn() -> tessera_ui::preferences::OpenWindows>,
    /// The pick by click of the rule editor; `None` when the session cannot pick.
    pub click_picker: Option<Rc<dyn tessera_ui::preferences::WindowPicker>>,
    /// A work-area width that stands in for the main screen's (native tests only set it).
    pub work_area_width: Rc<std::cell::Cell<Option<u32>>>,
    pub(crate) pasteboard: crate::PasteboardTarget,
    /// What opens the links and System Settings panes the window offers.
    pub opener: Rc<dyn tessera_ui::Opener>,
    /// The pages of the sections the extensions of the build add.
    pub sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    /// The Accessibility grant the permissions page shows and asks for.
    pub permission: crate::preferences::permission::SystemPermission,
}

/// Same-thread adapter to the session's change handler: answers at once through [`ChangePort`].
impl ChangePort for PrefsHost {
    fn submit(&self, change: PreferencesChange, reply: Reply) {
        reply((self.on_change)(change));
    }
}

mod plan;

#[cfg(target_os = "macos")]
use plan::{Listing, listing_of_model, shell_tree};
#[cfg(target_os = "macos")]
use plan::{header_switch, organization_line};

#[cfg(target_os = "macos")]
pub use imp::harness::MacHarness;
#[cfg(all(target_os = "macos", debug_assertions))]
pub use imp::take_page_refits_for_test;
#[cfg(target_os = "macos")]
pub(crate) use imp::{
    App, arrange_first, can_undo, fixed_width, follow_undo, history_input, order_key, undo_key,
    work_area_width,
};
#[cfg(target_os = "macos")]
pub use imp::{ShellFacts, mark_stale_for_test, shell_for_test};
#[cfg(target_os = "macos")]
pub use imp::{folder_choice_for_test, folder_panel_for_test, folder_path_for_test};

#[cfg(target_os = "macos")]
mod imp;

#[cfg(test)]
mod tests;
