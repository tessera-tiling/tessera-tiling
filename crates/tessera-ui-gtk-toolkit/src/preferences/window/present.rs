// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening the window: the services it runs over, presenting it, and the section and Escape entry points.

use super::*;
use tessera_ui::extension::SectionContribution;

/// What a preferences window is given besides its look: the source of its
/// model snapshot and the sink of its edits, plus the optional capabilities the
/// rule editors use. A new injected capability is a field here, not a new
/// positional parameter on every presentation function.
///
/// This is the host description of the window, as the macOS `PrefsHost` is: ports and data, no
/// decision. The optional services default to "none": the rule editors' picker says the list of
/// open windows is unsupported, and no pick by click is offered.
#[derive(Clone)]
pub struct PreferencesServices {
    pub(super) snapshot: Rc<dyn Fn() -> PreferencesModel>,
    pub(super) open_windows: Rc<dyn Fn() -> OpenWindows>,
    pub(super) click_picker: Option<Rc<dyn WindowPicker>>,
    pub(super) opener: Rc<dyn Opener>,
    pub(super) sections: Vec<std::sync::Arc<dyn SectionContribution>>,
    pub(super) on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
}

impl PreferencesServices {
    pub(crate) fn current(&self) -> PreferencesModel {
        (self.snapshot)()
    }
    /// Services with the model `snapshot` taken on every presentation and the
    /// `on_change` sink every accepted edit is reported to.
    pub fn new(
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    ) -> Self {
        Self {
            snapshot,
            open_windows: Rc::new(|| OpenWindows::Unsupported),
            click_picker: None,
            opener: Rc::new(UnsupportedOpener),
            sections: Vec::new(),
            on_change,
        }
    }

    /// The source the rule editors read the open windows from, each time their
    /// "Choose…" picker opens.
    #[must_use]
    pub fn with_open_windows(mut self, open_windows: Rc<dyn Fn() -> OpenWindows>) -> Self {
        self.open_windows = open_windows;
        self
    }

    /// The pick by click the rule editors offer beside "Choose…".
    #[must_use]
    pub fn with_click_picker(mut self, click_picker: Rc<dyn WindowPicker>) -> Self {
        self.click_picker = Some(click_picker);
        self
    }

    /// The port the links of the pages open through. Without it every link fails as
    /// unsupported.
    #[must_use]
    pub fn with_opener(mut self, opener: Rc<dyn Opener>) -> Self {
        self.opener = opener;
        self
    }

    /// The pages of the sections the extensions of the build add.
    #[must_use]
    pub fn with_sections(mut self, sections: Vec<std::sync::Arc<dyn SectionContribution>>) -> Self {
        self.sections = sections;
        self
    }

    /// The sink every accepted edit is reported to.
    pub(crate) fn on_change(&self) -> &Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>> {
        &self.on_change
    }
}

/// Same-thread adapter to the session's change handler: answers at once through [`ChangePort`].
impl ChangePort for PreferencesServices {
    fn submit(&self, change: PreferencesChange, reply: Reply) {
        reply((self.on_change)(change));
    }
}

/// Builds the preferences window, presents it, and returns it.
///
/// The sections (the table of the core's navigation) show one page at a time in one `GtkStack`
/// that a lateral navigation list drives. The list stays visible, so the reader always knows
/// where they are, and a local search narrows it down to the controls that match the words they
/// type.
///
/// The window is a snapshot of `model`, drawn with the injected `look`. Every accepted edit is
/// reported through `on_change`; the composition root rebuilds the model afterwards. Rejected
/// input stays in the entry with a localized message underneath it, and the last confirmed value
/// keeps its meaning.
pub fn present_preferences(
    app: &gtk4::Application,
    look: &dyn GtkLook,
    model: &PreferencesModel,
    on_change: Rc<dyn Fn(PreferencesChange)>,
) -> gtk4::ApplicationWindow {
    let snapshot = model.clone();
    present_preferences_with_services(
        app,
        look,
        &PreferencesServices::new(
            Rc::new(move || snapshot.clone()),
            Rc::new(move |change| {
                on_change(change);
                Ok(())
            }),
        ),
    )
}

/// Like [`present_preferences`], with the injected [`PreferencesServices`].
///
/// The window opens on the page of the snapshot's `active_tab`; the application (and the
/// window) lives until the window is destroyed.
pub fn present_preferences_with_services(
    app: &gtk4::Application,
    look: &dyn GtkLook,
    services: &PreferencesServices,
) -> gtk4::ApplicationWindow {
    let model = (services.snapshot)();
    let window = App::new(app, services);
    window.open(look, Some(model.active_tab.id()));
    window
        .window()
        .expect("the window of the presentation is built")
}

/// The reader moves the window to the page of `section`, as a click on its row of the
/// navigation does. `false` when `window` is not a preferences window of this crate.
pub fn show_section(window: &gtk4::ApplicationWindow, section: SectionId) -> bool {
    let Some(app) = app_of(window) else {
        return false;
    };
    app.post(WindowInput::SectionPicked(section));
    true
}

/// The reader presses Escape in `window`: the controller decides which layer answers it. `false`
/// when `window` is not a preferences window of this crate.
pub fn press_escape(window: &gtk4::ApplicationWindow) -> bool {
    let Some(app) = app_of(window) else {
        return false;
    };
    app.post(WindowInput::Escape);
    true
}
