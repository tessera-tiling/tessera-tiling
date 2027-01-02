// SPDX-License-Identifier: GPL-3.0-or-later
//! The window contract: a provider's Preferences window obeys the [`WindowController`] the same
//! way the headless [`ReferenceHost`] does. A provider test wraps its window in a
//! [`WindowHarness`] and calls [`assert_window_conforms`]; any step whose observable result
//! differs from the reference panics, naming the step.

use crate::SectionId;
use crate::preferences::PreferencesChange;
use crate::preferences::edit::Edit;
use crate::preferences::pages::dialogs::DialogRequest;
use crate::preferences::pages::shell::nav_item_id;
use crate::preferences::pages::shell_state::OPENING_PAGE;
use crate::preferences::window_controller::{
    TimerId, WindowCommand, WindowController, WindowHost, WindowInput,
};
use crate::toolkit::id::NodeId;
use tessera_i18n::Localizer;

/// What a test can see of a window, read from the native widgets of the provider.
pub trait WindowHarness: WindowHost {
    /// Whether the window is on screen.
    fn visible(&self) -> bool;
    /// The section whose page is on screen.
    fn section(&self) -> Option<SectionId>;
    /// Whether a toast floats over the window.
    fn toast_shown(&self) -> bool;
    /// Whether a question is open.
    fn question_open(&self) -> bool;
    /// The node that holds keyboard focus.
    fn focused(&self) -> Option<NodeId>;
    /// The timers armed and not yet fired, oldest first.
    fn armed(&self) -> Vec<TimerId>;
    /// Whether the window is in its narrow form.
    fn narrow(&self) -> bool;
    /// How long the provider keeps the last toast it showed.
    fn toast_lifetime(&self) -> Option<std::time::Duration>;
    /// The sections of the sidebar, top to bottom.
    fn sidebar_order(&self) -> Vec<SectionId>;
}

/// A headless host that keeps what each command asks, as a provider must show it.
#[derive(Debug, Default)]
pub struct ReferenceHost {
    /// Every command in order.
    pub commands: Vec<WindowCommand>,
    visible: bool,
    section: Option<SectionId>,
    toast: bool,
    questions: u32,
    focused: Option<NodeId>,
    armed: Vec<TimerId>,
    narrow: bool,
    toast_lifetime: Option<std::time::Duration>,
}

impl WindowHost for ReferenceHost {
    fn apply(&mut self, command: WindowCommand) {
        match &command {
            WindowCommand::Present => self.visible = true,
            WindowCommand::Close => {
                self.visible = false;
                self.questions = 0;
            }
            WindowCommand::Show(section) => self.section = Some(*section),
            WindowCommand::ShowPermissions => self.section = None,
            WindowCommand::ShowToast(_) => self.toast = true,
            WindowCommand::HideToast => self.toast = false,
            WindowCommand::ArmTimer(id, after) => {
                if matches!(self.commands.last(), Some(WindowCommand::ShowToast(_))) {
                    self.toast_lifetime = Some(*after);
                }
                self.armed.push(*id);
            }
            WindowCommand::OpenQuestion(_) => self.questions = 1,
            WindowCommand::CloseQuestion => self.questions = 0,
            WindowCommand::Focus(node) => self.focused = Some(node.clone()),
            WindowCommand::Form { narrow } => self.narrow = *narrow,
            WindowCommand::Render
            | WindowCommand::AskPermission
            | WindowCommand::ClearSearch
            | WindowCommand::Retext
            | WindowCommand::SetScheme
            | WindowCommand::Submit(_)
            | WindowCommand::Refresh(_)
            | WindowCommand::Copy(_)
            | WindowCommand::OpenUrl(_)
            | WindowCommand::OpenPageTarget(..)
            | WindowCommand::ChooseFolder(..)
            | WindowCommand::RunIntegration(_)
            | WindowCommand::About(_)
            | WindowCommand::Announce(_) => {}
        }
        self.commands.push(command);
    }
}

impl WindowHarness for ReferenceHost {
    fn visible(&self) -> bool {
        self.visible
    }
    fn section(&self) -> Option<SectionId> {
        self.section
    }
    fn toast_shown(&self) -> bool {
        self.toast
    }
    fn question_open(&self) -> bool {
        self.questions > 0
    }
    fn focused(&self) -> Option<NodeId> {
        self.focused.clone()
    }
    fn armed(&self) -> Vec<TimerId> {
        self.armed.clone()
    }
    fn narrow(&self) -> bool {
        self.narrow
    }
    fn toast_lifetime(&self) -> Option<std::time::Duration> {
        self.toast_lifetime
    }
    fn sidebar_order(&self) -> Vec<SectionId> {
        offered_sections()
    }
}

/// The sections the sidebar of a window lists when the session offers every gated feature, in
/// table order: a section the model does not offer (sync where it is unsupported) is absent.
fn offered_sections() -> Vec<SectionId> {
    let mut model = crate::preferences::PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = Default::default();
    crate::SectionId::all()
        .iter()
        .copied()
        .filter(|section| section.offered(&model))
        .collect()
}

fn step<H: WindowHarness>(
    name: &str,
    window: &mut WindowController,
    host: &mut H,
    input: WindowInput,
    check: impl FnOnce(&H) -> bool,
) {
    window.handle(input, host);
    assert!(
        check(host),
        "window contract: step `{name}` failed: sidebar {:?} (offered {:?}), visible {}, section {:?}, focused {:?}",
        host.sidebar_order(),
        offered_sections(),
        host.visible(),
        host.section(),
        host.focused()
    );
}

/// Runs the scripted window scenario on `host` driven by `window` (a fresh, closed controller):
/// open, switch section, narrow form, a saved change with its toast and expiry, a question,
/// Escape layering, close and reopen.
pub fn assert_window_conforms<H: WindowHarness>(window: &mut WindowController, host: &mut H) {
    step(
        "open",
        window,
        host,
        WindowInput::Open { page: None },
        |h| {
            assert!(
                h.sidebar_order() == offered_sections(),
                "window contract: step `open` failed: sidebar order"
            );
            h.visible()
                && h.section() == Some(OPENING_PAGE)
                && h.focused() == Some(nav_item_id(OPENING_PAGE))
        },
    );
    let other = *SectionId::all()
        .iter()
        .find(|section| **section != OPENING_PAGE)
        .expect("more than one section");
    step(
        "switch section",
        window,
        host,
        WindowInput::Edit(nav_item_id(other), Edit::Press),
        |h| h.section() == Some(other) && h.focused() == Some(nav_item_id(other)),
    );
    step("narrow form", window, host, WindowInput::Width(400), |h| {
        h.narrow()
    });
    step("wide form", window, host, WindowInput::Width(2000), |h| {
        !h.narrow()
    });
    step(
        "saved toast",
        window,
        host,
        WindowInput::ChangeAnswered(PreferencesChange::SetTilingEnabled(true), Ok(())),
        |h| {
            assert!(
                h.toast_shown(),
                "window contract: step `saved toast` failed: toast visibility"
            );
            assert!(
                !h.armed().is_empty(),
                "window contract: step `saved toast` failed: toast timer"
            );
            assert!(
                h.toast_lifetime() == Some(crate::preferences::pages::notices::TOAST_LIFETIME),
                "window contract: step `saved toast` failed: toast lifetime"
            );
            assert!(
                h.sidebar_order() == offered_sections(),
                "window contract: step `saved toast` failed: sidebar order"
            );
            true
        },
    );
    let timer = *host.armed().last().expect("a toast timer");
    step(
        "toast expiry",
        window,
        host,
        WindowInput::Timer(timer),
        |h| !h.toast_shown(),
    );
    step(
        "question",
        window,
        host,
        WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: Some(nav_item_id(other)),
        },
        H::question_open,
    );
    step(
        "escape closes the question",
        window,
        host,
        WindowInput::Escape,
        |h| !h.question_open() && h.visible() && h.focused() == Some(nav_item_id(other)),
    );
    step(
        "escape closes the window",
        window,
        host,
        WindowInput::Escape,
        |h| !h.visible(),
    );
    step(
        "reopen fresh",
        window,
        host,
        WindowInput::Open { page: None },
        |h| h.visible() && h.section() == Some(OPENING_PAGE),
    );
}
/// What the native desktop reports while Preferences is behind another window.
pub struct BackgroundProjection {
    pub section: Option<SectionId>,
    pub focused: Option<NodeId>,
    pub preferences_active: bool,
    pub other_active: bool,
}

/// A lost Pro page moves focus to Activate without bringing Preferences forward.
pub fn assert_pro_withdrawal_in_background(
    activate: SectionId,
    pro_page: SectionId,
    read: impl Fn() -> BackgroundProjection,
    withdraw: impl FnOnce(),
) {
    let before = read();
    assert_eq!(before.section, Some(pro_page));
    assert!(before.other_active && !before.preferences_active);
    withdraw();
    let after = read();
    assert_eq!(after.section, Some(activate));
    assert_eq!(after.focused, Some(nav_item_id(activate)));
    assert!(after.other_active && !after.preferences_active);
}

/// A provider whose window draws the Tiling switch in its header finds it by search: `search`
/// is the provider's own search, answering the anchors of its hits, best first. The core keeps
/// the header entry; a provider must not drop it.
pub fn assert_tiling_search_hits_header(
    search: impl Fn(&str) -> Vec<String>,
    localizer: &Localizer,
) {
    let tiling = crate::preferences::edit::ControlId::Tiling.id();
    let label = localizer.text(tessera_i18n::ids::UI_HEADER_TILING_SWITCH.as_str());
    let hits = search(&label);
    assert!(
        hits.iter().any(|anchor| anchor == tiling),
        "window contract: a search for {label:?} must offer the header Tiling switch; got {hits:?}"
    );
}
