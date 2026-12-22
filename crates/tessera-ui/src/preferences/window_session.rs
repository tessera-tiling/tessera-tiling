// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::rc::Rc;

use crate::extension::SectionContribution;
use crate::preferences::change_port::{ChangePort, Reply};
use tessera_i18n::Localizer;

use crate::preferences::edit::Edit as NodeEdit;

use crate::preferences::pages::notices::state::{NoticesRequest, NoticesState};
use crate::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, WindowPicker,
};
use crate::toolkit::component::{Level, TextRef, Tree, TreeNode};
use crate::toolkit::id::NodeId;

use crate::{Opener, UnsupportedOpener};

/// Model, catalog and notices shared by the pages of one window.
#[derive(Clone)]
pub struct WindowSession {
    /// The catalog the window speaks now; every clone observes language changes.
    spoken: Rc<RefCell<Rc<Localizer>>>,
    pub snapshot_provider: Rc<dyn Fn() -> PreferencesModel>,
    /// Reads the open windows the rule editors offer, each time a picker opens.
    pub open_windows: Rc<dyn Fn() -> OpenWindows>,
    /// The pick by click of the rule editors; `None` when the session cannot pick.
    pub click_picker: Option<Rc<dyn WindowPicker>>,
    /// Opens the links and folders the pages offer; a context built without one fails every
    /// request as unsupported.
    pub opener: Rc<dyn Opener>,
    /// The pages of the contributed sections; they take precedence over the core pages.
    pub sections: Rc<[std::sync::Arc<dyn SectionContribution>]>,
    on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    notices: Rc<RefCell<NoticesState>>,
}

/// A session that answers at once, as the providers that do not run a window controller have
/// it: the answer is the one [`WindowSession::emit`] gives.
impl ChangePort for WindowSession {
    fn submit(&self, change: PreferencesChange, reply: Reply) {
        reply(self.emit(change));
    }
}

impl WindowSession {
    /// Creates a session with the model and notices for this window.
    pub fn new(
        localizer: Rc<Localizer>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
        snapshot_provider: Rc<dyn Fn() -> PreferencesModel>,
        notices: NoticesState,
    ) -> Self {
        Self::sharing(
            localizer,
            on_change,
            snapshot_provider,
            Rc::new(RefCell::new(notices)),
        )
    }

    /// The context of [`new`](Self::new) over `notices` it shares: a rebuilt window keeps the
    /// notices (and the restart-pending state) of the one it replaces.
    pub fn sharing(
        localizer: Rc<Localizer>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
        snapshot_provider: Rc<dyn Fn() -> PreferencesModel>,
        notices: Rc<RefCell<NoticesState>>,
    ) -> Self {
        Self {
            spoken: Rc::new(RefCell::new(localizer)),
            snapshot_provider,
            open_windows: Rc::new(|| OpenWindows::Unsupported),
            click_picker: None,
            opener: Rc::new(UnsupportedOpener),
            sections: Rc::new([]),
            on_change,
            notices,
        }
    }

    /// Sets where the rule editors read the open windows from.
    pub fn with_open_windows(mut self, open_windows: Rc<dyn Fn() -> OpenWindows>) -> Self {
        self.open_windows = open_windows;

        self
    }

    /// Sets the pick by click the rule editors offer.
    pub fn with_click_picker(mut self, click_picker: Option<Rc<dyn WindowPicker>>) -> Self {
        self.click_picker = click_picker;

        self
    }

    /// Sets what opens the links and folders the pages offer.
    pub fn with_opener(mut self, opener: Rc<dyn Opener>) -> Self {
        self.opener = opener;

        self
    }

    /// Sets the contributions that open the pages of the contributed sections.
    pub fn with_sections(mut self, sections: Vec<std::sync::Arc<dyn SectionContribution>>) -> Self {
        self.sections = sections.into();

        self
    }

    /// The catalog the window speaks now. A window that never changed its language gets the
    /// `localizer` it was built with; every clone of the context sees the change of one.
    pub fn spoken(&self) -> Rc<Localizer> {
        Rc::clone(&self.spoken.borrow())
    }

    /// The window speaks `localizer` from now on, in every clone of this context: a language
    /// chosen under an open window. The parts redraw their texts; nothing is built again.
    pub fn set_localizer(&self, localizer: Rc<Localizer>) {
        *self.spoken.borrow_mut() = localizer;
    }

    /// The text of `id` in the catalog of the window.
    pub fn text(&self, id: &str) -> String {
        self.spoken().text(id)
    }

    /// The text of `id`, with its placeables filled from `args`.
    pub fn text_with(&self, id: &str, args: &tessera_i18n::FluentArgs<'_>) -> String {
        self.spoken().text_with(id, args)
    }

    /// Sends one change to the session and keeps what it came to in the notices: the saved
    /// notice, the refusal under the band, the write failure with its retry. Answers the
    /// session's own answer.
    pub fn emit(&self, change: PreferencesChange) -> Result<(), ChangeFailure> {
        let outcome = (self.on_change)(change.clone());
        let terms = (self.snapshot_provider)().general.terms;
        self.notices.borrow_mut().record(&change, &outcome, terms);

        outcome
    }

    /// The notices this session records into, shared with a
    /// [`WindowController`](super::window_controller::WindowController) over the same window.
    pub fn shared_notices(&self) -> Rc<RefCell<NoticesState>> {
        Rc::clone(&self.notices)
    }

    /// Floats `text` over the window as a notice of `level`.
    pub fn say(&self, level: Level, text: TextRef) {
        self.notices.borrow_mut().say(level, text);
    }

    /// Tells the reader `text` without drawing it: what an input of a page came to.
    pub fn announce(&self, text: TextRef) {
        self.notices.borrow_mut().announce(text);
    }

    /// The node that tells the reader what was announced or what a retry answered; `None`
    /// while nothing was.
    pub fn voice(&self) -> Option<TreeNode> {
        self.notices.borrow().voice()
    }

    /// The toast goes: the window calls it when the
    /// [`lifetime`](crate::preferences::pages::notices::lifetime) of the toast ends.
    pub fn expire_toast(&self) {
        self.notices.borrow_mut().expire();
    }

    /// The toast on the window; `None` when there is none.
    pub fn toast(&self) -> Option<TreeNode> {
        self.notices.borrow().toast()
    }

    /// The failure band of the page; `None` while it has no line.
    pub fn band(&self) -> Option<TreeNode> {
        self.notices.borrow().band()
    }

    /// `page` with the failure band under its description: the tree of the page shown
    /// ([`with_band`](crate::preferences::pages::notices::with_band)).
    pub fn with_band(&self, page: &Tree) -> Tree {
        crate::preferences::pages::notices::with_band(page, &self.notices.borrow())
    }

    /// What the reader hears after a retry, in the words of the catalog; `None` when the last
    /// change was not a retry.
    pub fn announcement(&self) -> Option<String> {
        self.notices
            .borrow()
            .announcement()
            .map(|text| text.resolve(&self.spoken()))
    }

    /// The input of the reader on a node of the notices: the press of the band's button sends
    /// the refused or unsaved change again, or opens the permissions page. Answers whether
    /// `node` belongs to the notices.
    pub fn on_notice_event(&self, node: &NodeId, input: NodeEdit) -> bool {
        // Outside the borrow: sending the change again records its answer in the notices.
        let request = self.notices.borrow_mut().on_event(node, input);
        match request {
            None => false,
            Some(NoticesRequest::Resend(change)) => {
                let _ = self.emit(change);
                true
            }
            Some(NoticesRequest::OpenPermissions) => true,
        }
    }

    /// Reads the pending layout suggestion the session holds into the band. A window calls this
    /// when it opens and each time it reads the session again; a repeat changes nothing.
    pub fn offer_layout_suggestion(&self) {
        let model = (self.snapshot_provider)();
        self.notices
            .borrow_mut()
            .offer_layout_suggestion(&model.layout_suggestions);
    }
}
