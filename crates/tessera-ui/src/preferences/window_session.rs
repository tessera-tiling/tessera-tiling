// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::rc::Rc;

use crate::extension::SectionContribution;
use tessera_i18n::Localizer;

use crate::preferences::pages::notices::state::NoticesState;
use crate::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, WindowPicker,
};
use crate::toolkit::component::{Level, TextRef, TreeNode};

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
    /// The host sends controller submissions here and queues the answer.
    pub on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    notices: Rc<RefCell<NoticesState>>,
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
        notices
            .borrow_mut()
            .follow_configuration(&snapshot_provider());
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

    /// The toast on the window; `None` when there is none.
    pub fn toast(&self) -> Option<TreeNode> {
        self.notices.borrow().toast()
    }

    /// Reads the pending layout suggestion the session holds into the band. A window calls this
    /// when it opens and each time it reads the session again; a repeat changes nothing.
    pub fn offer_layout_suggestion(&self) {
        let model = (self.snapshot_provider)();
        self.notices.borrow_mut().follow_configuration(&model);
        self.notices
            .borrow_mut()
            .offer_layout_suggestion(&model.layout_suggestions);
    }
}
