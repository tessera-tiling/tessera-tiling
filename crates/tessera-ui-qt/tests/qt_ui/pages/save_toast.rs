// SPDX-License-Identifier: GPL-3.0-or-later
//! An edit of one screen side saves like every other row: the change reaches the session and
//! the window offers the inverse of the confirmed edit.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::view_model::UiModel;

crate::support::qt_tests! {
    fn a_side_distance_saves_and_offers_undo() {
        let base = UiModel::for_locale("en").preferences.general.screen_padding;
        let open = OpenWindow::builder()
            .edit(move |model| model.general.screen_padding.top = base.top + 4)
            .follow(|model, change| {
                if let PreferencesChange::SetPaddingSides { top, .. } = change {
                    model.general.screen_padding.top = *top;
                }
            })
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
        let node = open.app().controller().notices().toast().unwrap();
        assert_eq!(open.text("toast-message", "text"), node.text.unwrap().resolve(&open.app().localizer()));
        assert_eq!(open.text("toast-undo", "visible"), "true");
        assert!(open.root.emit("toast-undo", "clicked"));
        assert!(support::until(|| open.sent().len() == 2));
        assert!(matches!(open.sent()[1], PreferencesChange::SetPaddingSides { top, .. } if top == base.top + 4));
    }
}
