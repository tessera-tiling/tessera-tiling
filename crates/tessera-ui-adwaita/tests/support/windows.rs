// SPDX-License-Identifier: GPL-3.0-or-later
//! The guards and the opening of a libadwaita preferences window.
#![allow(dead_code)] // each test binary that includes this support uses part of it

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PreferencesServices};

use super::test_env;
use super::{DISPLAY_PROFILES, libadwaita_or_unrun, wait_until};

pub struct WindowFrame {
    /// The painted border box in window coordinates.
    pub bounds: gtk4::graphene::Rect,
    /// The allocation in the same units as GTK's default size and the work area.
    pub size: (i32, i32),
}

pub fn window_frame(window: &impl IsA<gtk4::Window>) -> WindowFrame {
    let window = window.upcast_ref::<gtk4::Window>();
    let bounds = window
        .compute_bounds(window)
        .expect("the window has bounds");
    // A compositor keeps the shadow outside the default size. Without one,
    // GTK includes its resize border in both the default size and the picture.
    let size = if WidgetExt::display(window).is_composited() {
        (window.width(), window.height())
    } else {
        (bounds.width() as i32, bounds.height() as i32)
    };
    WindowFrame { bounds, size }
}

/// Both guards of a libadwaita window test: the display profile, then the libadwaita look.
/// `false` means the test printed its UNRUN line and must return.
pub fn require_adwaita_display(test: &str) -> bool {
    test_env::require_profile(test, DISPLAY_PROFILES) && libadwaita_or_unrun(test)
}

/// Callback invoked when the preferences window submits a change.
pub type OnChange = Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>;

/// Builder for opening a preferences window on an existing [`gtk4::Application`].
pub struct WindowBuilder<'a> {
    app: &'a gtk4::Application,
    look: Rc<dyn GtkLook>,
    model: Option<PreferencesModel>,
    on_change: Option<OnChange>,
}

impl WindowBuilder<'_> {
    /// Opens the window over `model` instead of the default English settings.
    #[must_use]
    pub fn model(mut self, model: PreferencesModel) -> Self {
        self.model = Some(model);
        self
    }

    /// Routes edits submitted by the window to `on_change` instead of accepting all edits.
    #[must_use]
    pub fn on_change(mut self, on_change: OnChange) -> Self {
        self.on_change = Some(on_change);
        self
    }

    /// Configures `app`, activates the preferences action, presents the window, and returns it.
    pub fn open(self) -> gtk4::ApplicationWindow {
        let model = self.model.unwrap_or_else(|| {
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"))
        });
        let snapshot = model.clone();
        let on_change = self.on_change.unwrap_or_else(|| Rc::new(|_| Ok(())));
        tessera_ui_gtk_toolkit::configure_application_with_look(
            self.app,
            self.look,
            model,
            PreferencesServices::new(Rc::new(move || snapshot.clone()), on_change),
        );
        self.app.activate_action("preferences", None);
        assert!(wait_until(|| self.app.windows().len() == 1));
        let window = self
            .app
            .windows()
            .first()
            .unwrap()
            .clone()
            .downcast::<gtk4::ApplicationWindow>()
            .expect("the preferences window is an ApplicationWindow");
        window.present();
        show_every_page(&window);
        window
    }
}

/// Starts building a preferences window on `app` with `look`.
#[must_use]
pub fn open_preferences(app: &gtk4::Application, look: Rc<dyn GtkLook>) -> WindowBuilder<'_> {
    WindowBuilder {
        app,
        look,
        model: None,
        on_change: None,
    }
}

/// The window builds a page when it is shown, and the tests read the controls of every page:
/// each page is shown once, then the window comes back to the page it opened on.
pub fn show_every_page(window: &gtk4::ApplicationWindow) {
    use gtk4::prelude::*;
    use tessera_ui::preferences::navigation::SectionId;

    fn page_stack(widget: &gtk4::Widget) -> Option<gtk4::Stack> {
        if let Ok(stack) = widget.clone().downcast::<gtk4::Stack>()
            && stack.child_by_name(SectionId::About.id()).is_some()
        {
            return Some(stack);
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(stack) = page_stack(&current) {
                return Some(stack);
            }
            child = current.next_sibling();
        }
        None
    }

    let stack = page_stack(window.upcast_ref()).expect("the window has its page stack");
    let opened = stack
        .visible_child_name()
        .and_then(|name| SectionId::from_id(&name));
    for section in SectionId::all().iter().copied() {
        tessera_ui_gtk_toolkit::preferences::show_section(window, section);
        super::settle();
    }
    if let Some(section) = opened {
        tessera_ui_gtk_toolkit::preferences::show_section(window, section);
        super::settle();
    }
}
