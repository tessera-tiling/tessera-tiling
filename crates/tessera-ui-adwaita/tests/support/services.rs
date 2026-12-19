// SPDX-License-Identifier: GPL-3.0-or-later
//! A preferences window over services a test answers itself.

use super::{application, settle};

/// Presents the preferences window of `services` under the application id `id`, which is
/// unique per call. For tests that answer edits or the model themselves; the builder covers
/// the rest.
pub fn open_with_services(
    id: &str,
    look: &dyn tessera_ui_gtk_toolkit::preferences::GtkLook,
    services: &tessera_ui_gtk_toolkit::PreferencesServices,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    use gtk4::prelude::*;
    let app = application(id);
    let window = tessera_ui_gtk_toolkit::present_preferences_with_services(&app, look, services);
    window.present();
    settle();
    super::windows_::show_every_page(&window);
    (app, window)
}

/// The edits a window reported, and the ways a test makes the session fail them while the
/// window is open: `refuse` answers a change as rejected and `unwritable` as not saved, both
/// without recording it; `fail_with` records the change and answers it with that failure.
#[derive(Default)]
pub struct WriteLog {
    pub changes: std::rc::Rc<std::cell::RefCell<Vec<tessera_ui::PreferencesChange>>>,
    pub refuse: std::rc::Rc<std::cell::Cell<bool>>,
    pub unwritable: std::rc::Rc<std::cell::Cell<bool>>,
    pub fail_with: Option<tessera_ui::ChangeFailure>,
}

impl WriteLog {
    /// Services that read the model from `snapshot` and answer every change by this log.
    pub fn services(
        &self,
        snapshot: impl Fn() -> tessera_ui::PreferencesModel + 'static,
    ) -> tessera_ui_gtk_toolkit::PreferencesServices {
        let (changes, refuse, unwritable, fail_with) = (
            std::rc::Rc::clone(&self.changes),
            std::rc::Rc::clone(&self.refuse),
            std::rc::Rc::clone(&self.unwritable),
            self.fail_with.clone(),
        );
        tessera_ui_gtk_toolkit::PreferencesServices::new(
            std::rc::Rc::new(snapshot),
            std::rc::Rc::new(move |change| {
                if refuse.get() {
                    return Err(tessera_ui::ChangeFailure::Rejected(
                        "the session refused".to_owned(),
                    ));
                }
                if unwritable.get() {
                    return Err(tessera_ui::ChangeFailure::NotSaved {
                        message: "could not save".to_owned(),
                        detail: "EACCES".to_owned(),
                    });
                }
                changes.borrow_mut().push(change);
                fail_with.clone().map_or(Ok(()), Err)
            }),
        )
    }
}
