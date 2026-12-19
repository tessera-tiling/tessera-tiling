// SPDX-License-Identifier: GPL-3.0-or-later
//! A rejection stays beside the open behavior group: the resize interval of Preferences →
//! Layouts sits in the "new windows" group, open on the page, and an invalid value confirmed
//! there keeps its message in sight. Each look draws its own row, so the test runs once per
//! compiled look.
//!
//! Needs a display: the `x11` live session runs `cargo test -p tessera-ui-adwaita --test chrome --
//! rejection_opens_fold -- --test-threads=1`.

use crate::support;

use crate::support::{
    en, en_localizer, find_present, find_widget, fold_toggle, looks, section_stack, settle,
    wait_until,
};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_rejection_leaves_its_message_beside_the_open_group() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            gtk4::init().expect("GTK display is available");
            let app =
                support::application(format!("app.tesseratiling.test.rejection_fold.{style}"));

            let snapshot = || PreferencesModel::from_config(Settings::default(), &en_localizer());
            crate::support::configure_with_snapshot(&app, look, snapshot(), snapshot, |_| Ok(()));
            app.activate_action("preferences", None);
            settle();

            let window = app
                .windows()
                .into_iter()
                .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
                .expect("the preferences window is open");
            let root = window.child().expect("the window has a root");
            section_stack(&root).set_visible_child_name(SectionId::Layouts.id());
            settle();

            // The group is open: the entry is on the page without opening anything.
            let title = en("ui-section-layouts-new-windows");
            assert!(
                fold_toggle(&root, &title).is_none(),
                "{style}: the new-windows group is no fold"
            );
            let entry = find_present(&root, "layouts.resize-interval")
                .expect("the resize interval entry is anchored in the Layouts tab");
            assert!(
                entry.is_mapped(),
                "{style}: the entry is in sight with no group to open"
            );

            entry
                .clone()
                .downcast::<gtk4::Editable>()
                .expect("the anchored control is editable")
                .set_text("12x");
            // Both looks draw the resize interval as a plain `GtkSpinButton`, which reports a
            // text that is no whole number as it is typed.

            let message = en("error-ui-window-resize-interval");
            assert!(
                wait_until(|| {
                    find_widget(&root, &|widget| {
                        widget
                            .downcast_ref::<gtk4::Label>()
                            .is_some_and(|label| label.text() == message && label.is_mapped())
                    })
                    .is_some()
                }),
                "{style}: the rejection stays in sight beside the open group"
            );
            assert!(
                entry.is_mapped(),
                "{style}: the rejected row stays in sight"
            );
            window.destroy();
        }
    });
}
