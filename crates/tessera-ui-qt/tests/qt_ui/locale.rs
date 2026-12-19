// SPDX-License-Identifier: GPL-3.0-or-later
//! The language the session names reaches the Preferences window the provider opens. The plugin
//! is its own copy of `tessera-ui`, so it takes the language from the session facts it opens
//! with and never from the process state of the binary.

use crate::support;
use tessera_i18n::Localizer;
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::view_model::UiModel;
use tessera_ui::{Platform, SectionId, UiProviderFactory, UiSessionFacts};
use tessera_ui_qt::QtProvider;
use tessera_ui_qt::platform::bridge;

support::qt_tests! {
    fn the_preferences_window_opens_in_the_language_of_the_session() {
        if let Some(reason) = support::unrun_reason() {
            reason.skip("locale");
            return;
        }
        let facts = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("KDE"))
            .with_display(Some(":0"))
            .with_locale("pt-BR");
        let Ok(handle) = QtProvider.open(&facts) else {
            support::skip_test("locale", "Qt could not start offscreen");
            return;
        };
        let model = UiModel::for_locale("pt-BR").preferences;
        let held = model.clone();
        handle.configure_preferences(
            model,
            move || held.clone(),
            || OpenWindows::Listed(Vec::new()),
            None,
            |_| Ok(()),
        );

        handle
            .actions()
            .activate_action(&preferences_page_action(SectionId::Mouse));
        support::settle();

        let app = bridge::app().expect("the page action built a window");
        let id = "ui-header-tiling-on";
        let expected = Localizer::with_locale("pt-BR").text(id);
        assert_ne!(expected, Localizer::with_locale("en").text(id), "the catalogs must differ");
        assert_eq!(
            tessera_ui_qt::preferences::window::text_in(&app.localizer(), id),
            expected,
            "the window speaks the language of the session"
        );
    }
}
