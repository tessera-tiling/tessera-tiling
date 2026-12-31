// SPDX-License-Identifier: GPL-3.0-or-later
//! The window the bridge serves: the controller's QtApp on this thread, the Bus the QML engine made, announcements, and the locale before any window exists.

use super::*;

thread_local! {
    /// How many times the window was opened or rebuilt over a fresh snapshot.
    static OPENS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The window as the core's controller runs it.
    static APP: RefCell<Option<Rc<crate::preferences::app::QtApp>>> = const { RefCell::new(None) };
    /// The thread-safe handle of the `Bus` the QML engine created.
    static BUS: RefCell<Option<CxxQtThread<qobject::Bus>>> = const { RefCell::new(None) };
    /// The resolved locale before any window state exists (or after a language switch).
    static NO_WINDOW_LOCALE: std::cell::Cell<Option<&'static str>> =
        const { std::cell::Cell::new(None) };
}

/// Makes the window run over `services`, speaking `localizer`: a window of another session
/// is made anew, the open one takes the drawn values. A
/// window that is not open opens on the page `model` names; the answer is its position in
/// the sidebar.
pub fn open_window(
    services: &Services,
    localizer: &Localizer,
    model: &tessera_ui::preferences::PreferencesModel,
) -> usize {
    let app = match app().filter(|app| app.serves(&services.notices)) {
        Some(app) => {
            app.set_drawn(services.drawn);
            app
        }
        None => {
            let app = crate::preferences::app::QtApp::for_services(
                services,
                &Rc::new(Localizer::with_locale(localizer.locale())),
            );
            set_app(Rc::clone(&app));
            app
        }
    };
    OPENS.with(|opens| opens.set(opens.get() + 1));
    let position = crate::preferences::shell::initial(model);
    let open = app.controller().is_open();
    if !open && let Some(section) = crate::preferences::shell::sections(model).get(position) {
        app.post(WindowInput::Open {
            page: Some(section.id().to_owned()),
        });
    }
    position
}

/// How many times the window was opened or rebuilt since the process started.
pub fn window_opens() -> usize {
    OPENS.with(std::cell::Cell::get)
}

/// Makes `app` the window the panels read and send their input to.
pub fn set_app(app: Rc<crate::preferences::app::QtApp>) {
    APP.with(|slot| *slot.borrow_mut() = Some(app));
}

/// The window the core's controller runs, if one was set.
pub fn app() -> Option<Rc<crate::preferences::app::QtApp>> {
    APP.with(|slot| slot.borrow().clone())
}

/// What the runtime tells the window through the `Bus`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Announcement {
    /// The state changed (a new snapshot or language): models reload, texts re-read.
    Refresh,
    /// The window's language changed: texts a page holds already translated are stale. Told
    /// before the `Refresh` that rebuilds a shown window in it, never by a reload alone.
    Language,
    /// An accent change also repaints controls that are not part of the current page.
    FreeAccent(Option<[u8; 3]>),
    /// The window was asked for again: it comes to the front.
    Present,
    /// A control of the window asked for another page: the window opens the page at this
    /// position of its sidebar.
    OpenSection(i32),
    /// The controller moved the focus to the row at this position of the sidebar.
    FocusSection(i32),
    /// A notice floats over the window for a few seconds (`PreferencesWindow.say`).
    Toast { message: String, error: bool },
    /// An assertive voice with no visual change.
    Alert(String),
    /// The controller's page was drawn again: the panels it feeds read it.
    Rendered,
    /// The controller took the window's own toast away.
    ToastHidden,
    /// The controller closed the window.
    Close,
    /// The core emptied the search query (an opened result).
    ClearSearch,
}

/// Tells the open window `announcement`; a window that is not open ignores it.
pub fn announce(announcement: Announcement) {
    BUS.with(|bus| {
        if let Some(thread) = bus.borrow().as_ref() {
            let _ = thread.queue(move |mut bus| match announcement {
                Announcement::Refresh => {
                    let next = bus.revision().wrapping_add(1);
                    bus.as_mut().set_revision(next);
                    bus.as_mut().refresh();
                }
                Announcement::Language => bus.as_mut().language_changed(),
                Announcement::FreeAccent(accent) => {
                    bus.as_mut().set_free_accent(accent_name(accent))
                }
                Announcement::Present => bus.as_mut().present(),
                // The order waited in the queue: one for a page the controller has left since
                // would take the window back there.
                Announcement::OpenSection(position) => {
                    if shown_position() == Some(position) {
                        bus.as_mut().open_section(position);
                    }
                }
                // A search answer that focused its control since keeps the focus.
                Announcement::FocusSection(position) => {
                    if focused_position() == Some(position) {
                        bus.as_mut().focus_section(position);
                    }
                }
                Announcement::Rendered => bus.as_mut().rendered(),
                Announcement::Close => bus.as_mut().close_window(),
                Announcement::ClearSearch => bus.as_mut().clear_search(),
                Announcement::Alert(words) => bus.as_mut().alert(&QString::from(words.as_str())),
                Announcement::ToastHidden => bus.as_mut().toast_hidden(),
                Announcement::Toast { message, error } => {
                    bus.as_mut().toast(&QString::from(message.as_str()), error);
                }
            });
        }
    });
}

/// The place in the sidebar of the row that has the keyboard focus now, if one has.
fn focused_position() -> Option<i32> {
    let app = app()?;
    let node = app.controller().carried().focus?;
    app.sidebar_position(&node)
}

/// The position in the sidebar of the page the controller shows now.
fn shown_position() -> Option<i32> {
    let app = app()?;
    let shown = app.controller().shown();
    let position = app
        .sections()
        .iter()
        .position(|section| *section == shown)?;
    i32::try_from(position).ok()
}

/// Records `locale` for queries made before a window state exists on this thread.
pub(crate) fn set_no_window_locale(locale: Option<&'static str>) {
    NO_WINDOW_LOCALE.with(|slot| slot.set(locale));
}

/// The localizer that speaks while no window state is open: the language the application
/// resolved, or the fallback locale when none was resolved yet.
pub(super) fn no_window_localizer() -> tessera_i18n::Localizer {
    tessera_i18n::Localizer::with_locale(
        NO_WINDOW_LOCALE
            .with(std::cell::Cell::get)
            .unwrap_or(tessera_i18n::FALLBACK_LOCALE),
    )
}

fn accent_name(accent: Option<[u8; 3]>) -> QString {
    accent
        .map(|rgb| QString::from(tessera_ui::accent::to_hex(rgb).as_str()))
        .unwrap_or_default()
}

impl qobject::Bus {
    pub fn history(&self, action: &QString, id: &QString, held: bool) -> QString {
        let Some(app) = app() else {
            return QString::default();
        };
        if action.to_string() == "restore" {
            let button = app.controller().finished_page().and_then(|tree| {
                let button = tree.get(
                    &tree
                        .root()
                        .id
                        .child("undo-setting-foot")
                        .child("restore-page"),
                )?;
                (button.enabled && id.to_string() == button.id.to_string())
                    .then(|| button.id.clone())
            });
            if let Some(node) = button {
                app.post(WindowInput::Edit(
                    node,
                    tessera_ui::preferences::edit::Edit::Press,
                ));
            }
            return QString::default();
        }
        if action.to_string() == "undo" {
            app.post(WindowInput::UndoKey {
                button_focused: held,
            });
            return QString::default();
        }
        let toast = app.controller().notices().toast();
        if action.to_string() == "read" && toast.as_ref().is_some_and(|node| node.live.is_none()) {
            let spoken = app
                .feedback()
                .bands
                .into_iter()
                .find(|band| {
                    band.buttons
                        .iter()
                        .any(|button| button.node.key("banner") == Some("save-failed"))
                })
                .map(|band| band.text.replace('\n', " "));
            return QString::from(serde_json::json!({"spoken": spoken}).to_string());
        }
        if let Some(t) = toast
            && let Some(b) = t.children.first()
        {
            if action.to_string() == "read" {
                return QString::from(serde_json::json!({"undo":b.text.as_ref().map(|x|x.resolve(&app.localizer())),"undoId":b.id.to_string()}).to_string());
            }
            if b.id.to_string() == id.to_string() {
                if action.to_string() == "press" {
                    app.post(WindowInput::Edit(
                        b.id.clone(),
                        tessera_ui::preferences::edit::Edit::Press,
                    ));
                } else {
                    app.post(WindowInput::ToastHeld { toast: t.id, held });
                }
            }
        }
        QString::default()
    }

    /// Hands this bus to the runtime.
    pub fn attach(mut self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        BUS.with(|bus| *bus.borrow_mut() = Some(thread));
        self.as_mut()
            .set_free_accent(accent_name(tessera_ui::accent::user_accent()));
    }

    /// The Undo control of the page notice `toast` gained or lost the focus or the pointer.
    pub fn page_toast_held(&self, toast: i64, held: bool) {
        if let Some(app) = app() {
            app.hold_page_toast(toast, held);
        }
    }
}

#[cfg(test)]
mod no_window_tests {
    use super::super::{no_window_localizer, set_no_window_locale};
    use tessera_i18n::{FALLBACK_LOCALE, Localizer};

    #[test]
    fn the_text_speaks_the_resolved_language_and_falls_back_when_none_is_resolved() {
        let text = |tag| Localizer::with_locale(tag).text("ui-feedback-not-saved");
        set_no_window_locale(None);
        assert_eq!(
            no_window_localizer().text("ui-feedback-not-saved"),
            text(FALLBACK_LOCALE)
        );
        set_no_window_locale(Some("pt-BR"));
        assert_ne!(text("pt-BR"), text(FALLBACK_LOCALE));
        assert_eq!(
            no_window_localizer().text("ui-feedback-not-saved"),
            text("pt-BR")
        );
        set_no_window_locale(None);
    }
}
