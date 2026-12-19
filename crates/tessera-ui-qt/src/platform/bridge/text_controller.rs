// SPDX-License-Identifier: GPL-3.0-or-later
//! The words the Qt provider shows: the text of the shared catalog and the key sequences of
//! the shortcut recorder.

use cxx_qt_lib::{QString, QStringList};

use super::{app, no_window_localizer, qobject};
use std::rc::Rc;
use tessera_ui::preferences::ModifierNames;
use tessera_ui::preferences::pages::shortcuts::keycap_titles_on;

/// The catalog text and the key sequences, as the QML reads them.
#[derive(Default)]
pub struct TextCatalogRust {}

impl qobject::TextCatalog {
    /// The catalog text of `id` in the window's language.
    pub fn tr(&self, id: &QString) -> QString {
        let id = String::from(id);
        let text = match app() {
            Some(app) => crate::preferences::window::text_in(&app.localizer(), &id),
            None => crate::preferences::window::text_in(&no_window_localizer(), &id),
        };
        QString::from(text.as_str())
    }

    /// The GTK accelerator a key sequence the recorder read (`Ctrl+Alt+K`) stands for;
    /// empty when it is no combination to keep.
    pub fn accelerator(&self, sequence: &QString) -> QString {
        let tessera_ui::preferences::chord::RecordedChord::Chord(name) =
            crate::peers::recorder::from_sequence(&String::from(sequence))
        else {
            return QString::default();
        };
        QString::from(name.as_str())
    }

    /// The key sequence (`Ctrl+Alt+K`) of a GTK accelerator, for the recorder to show;
    /// empty for a disabled shortcut.
    pub fn sequence(&self, accelerator: &QString) -> QString {
        QString::from(crate::peers::recorder::sequence_of(&String::from(accelerator)).as_str())
    }

    /// The localized keycaps for a shortcut, in the modifier names the session gives.
    pub fn keycap_titles(&self, accelerator: &QString) -> QStringList {
        let accelerator = String::from(accelerator);
        let titles = match app() {
            Some(app) => keycap_titles_on(
                app.model().general.terms.modifier_names,
                &accelerator,
                &app.localizer(),
            ),
            None => keycap_titles_on(
                ModifierNames::default(),
                &accelerator,
                &no_window_localizer(),
            ),
        };
        QStringList::from(
            &titles
                .into_iter()
                .map(|title| QString::from(title.as_str()))
                .collect::<cxx_qt_lib::QList<QString>>(),
        )
    }

    /// The catalog text of `id`, which names the page as its `page` argument.
    pub fn tr_for_page(&self, id: &QString, page: &QString) -> QString {
        let (id, page) = (String::from(id), String::from(page));
        arg_text(&id, "page", &page)
    }

    /// A form row's label with the punctuation its language closes it with (`ui-form-label`).
    pub fn tr_form_label(&self, label: &QString) -> QString {
        let label = String::from(label);
        arg_text("ui-form-label", "label", &label)
    }

    /// How many answers a search found, as the catalog words it (`3 results`).
    pub fn search_count_text(&self, count: i32) -> QString {
        let text = app().map_or_default(|app| {
            tessera_ui::preferences::navigation::navigation_result_count(
                &app.localizer(),
                usize::try_from(count).unwrap_or(0),
            )
        });
        QString::from(text.as_str())
    }
}

/// The text of `id` with one string argument: the open window's own, or the resolved
/// language's while no window is open.
fn arg_text(id: &str, name: &'static str, value: &str) -> QString {
    let localizer = app().map_or_else(|| Rc::new(no_window_localizer()), |app| app.localizer());
    QString::from(
        localizer
            .text_with_pairs(id, &[(name, value.to_owned())])
            .as_str(),
    )
}
