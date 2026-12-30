// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window as the shared keyboard suite drives it.

use super::*;

/// The Preferences window of a look under its own production controller, as the keyboard suite
/// drives it: real X key events (`xdotool`) to the window that holds the keyboard focus, and
/// the sidebar rows read back as GTK's accessible objects (the widget: its type, its label,
/// whether it accepts input).
pub struct KeyboardWindow {
    native: tessera_ui_gtk_toolkit::preferences::NativeWindow,
}

impl KeyboardWindow {
    #[must_use]
    pub fn new(app: &gtk4::Application, look: Rc<dyn GtkLook>) -> Self {
        let model = tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
        let services = tessera_ui_gtk_toolkit::preferences::PreferencesServices::new(
            Rc::new(move || model.clone()),
            Rc::new(|_| Ok(())),
        );
        Self {
            native: tessera_ui_gtk_toolkit::preferences::NativeWindow::new(app, look, &services),
        }
    }

    /// The question over the Preferences window, when the look shows it as a window of its own:
    /// a modal transient that takes the keys while it is on screen. Whether the window manager
    /// marked it active is its own business: the question holds the keys either way, so the
    /// window's own focus is not the keyboard focus while it is up.
    fn question_over(&self) -> Option<gtk4::Window> {
        let main = self.native.window()?;
        gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk4::Window>().ok())
            .find(|window| {
                window.is_visible() && window.transient_for().as_ref() == Some(main.upcast_ref())
            })
    }
}

impl tessera_ui_test_support::conformance::NativeKeyboard for KeyboardWindow {
    type Role = Option<&'static str>;

    fn open(&mut self) {
        self.native.open(None);
        settle_layout();
        if let Some(window) = self.native.window() {
            pump_frames(&window, 2);
        }
    }

    fn visible(&self) -> bool {
        self.native.visible()
    }

    fn focused(&self) -> Option<tessera_ui::toolkit::id::NodeId> {
        // While the question is on screen it holds the keys: the window's own focus is not the
        // keyboard focus, as on the sheet of the macOS adapter and the prompt of the Qt one.
        if self.question_over().is_some() {
            return None;
        }
        self.native.focused()
    }

    fn question_open(&self) -> bool {
        self.native.question_open()
    }

    fn ask(
        &mut self,
        request: tessera_ui::preferences::pages::dialogs::DialogRequest,
        focus_return: Option<tessera_ui::toolkit::id::NodeId>,
    ) {
        self.native.post(
            tessera_ui::preferences::window_controller::WindowInput::Ask {
                request,
                focus_return,
            },
        );
        settle_layout();
        super::super::wait_until(|| {
            self.question_over().is_some() || self.native.focused().is_none()
        });
    }

    fn press(&mut self, key: tessera_ui::preferences::chord::NamedKey) {
        let name = tessera_ui::preferences::chord::ChordKey::Named(key)
            .name()
            .expect("a named key has a name");
        let target = self
            .question_over()
            .or_else(|| self.native.window().map(gtk4::prelude::Cast::upcast));
        let Some(target) = target else {
            return;
        };
        super::super::KeyboardInput::new(&target).press(&name);
        settle_layout();
    }

    fn accessible(
        &self,
        id: &tessera_ui::toolkit::id::NodeId,
    ) -> Option<tessera_ui_test_support::conformance::AccessibleFacts<Option<&'static str>>> {
        let section = SectionId::all()
            .iter()
            .copied()
            .find(|section| tessera_ui::preferences::pages::shell::nav_item_id(*section) == *id)?;
        let row = self.native.sidebar_row(section)?;
        let name = super::super::accessible_property_text(&row, gtk4::AccessibleProperty::Label)
            .or_else(|| {
                descendants(&row)
                    .into_iter()
                    .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
                    .find(|label| super::super::is_shown(label.upcast_ref()))
                    .map(|label| label.label().to_string())
            })
            .unwrap_or_default();
        Some(tessera_ui_test_support::conformance::AccessibleFacts {
            role: Some(row.type_().name()),
            name,
            enabled: row.is_sensitive(),
        })
    }

    fn close(&mut self) {
        if let Some(window) = self.native.window() {
            window.close();
        }
        settle_layout();
    }
}
