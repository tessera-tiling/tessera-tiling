// SPDX-License-Identifier: GPL-3.0-or-later
//! An edit of one screen side saves like every other row: the change reaches the session and
//! the window floats "Saved.".

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::view_model::UiModel;

crate::support::qt_tests! {
    fn a_side_distance_saves_and_floats_saved() {
        let base = UiModel::for_locale("en").preferences.general.screen_padding;
        let open = OpenWindow::builder()
            .edit(move |model| model.general.screen_padding.top = base.top + 4)
            .open();
        open.show(SectionId::Spacing);
        let field = "settings-row-spacing.padding-top-field";
        assert!(open.root.set_text(field, "value", "12"));
        assert!(open.root.emit(field, "valueModified"));
        support::settle();
        assert!(
            matches!(
                open.sent().as_slice(),
                [PreferencesChange::SetPaddingSides { top: 12, .. }]
            ),
            "{:?}",
            open.sent()
        );
        assert!(
            support::until(|| open.text("toast", "visible") == "true"),
            "the saved edit never floated its notice"
        );
        assert_eq!(
            open.text("toast-message", "text"),
            tessera_i18n::Localizer::with_locale("en").text("ui-feedback-retry-saved"),
            "one Saved. notice"
        );
    }
}
