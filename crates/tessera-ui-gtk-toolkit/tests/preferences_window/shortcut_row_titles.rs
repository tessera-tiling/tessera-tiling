// SPDX-License-Identifier: GPL-3.0-or-later
//! The recorders of the Shortcuts page in the plain GTK look: every default shortcut shows its
//! combination in the recorder button, in the language of the window, and never an empty or a
//! cut-off caption. (The row titles and their wrapping are the generic peers' layout of the
//! core's tree; the core tests every text of the page in every shipped catalog.)
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_window shortcut_row_titles:: -- --test-threads=1`.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::sections::describe_shortcuts;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use crate::support;
/// The text the recorder `button` displays: its label while recording or disabled, or its
/// `.keycap` labels joined with `+` when showing a combination.
fn recorder_text(button: &gtk4::Button) -> Option<String> {
    if let Some(label) = button.label() {
        return Some(label.to_string());
    }
    let row = button.child()?.downcast::<gtk4::Box>().ok()?;
    let mut keys = Vec::new();
    let mut child = row.first_child();
    while let Some(widget) = child {
        if let Some(label) = widget.downcast_ref::<gtk4::Label>()
            && label.has_css_class("keycap")
        {
            keys.push(label.text().to_string());
        }
        child = widget.next_sibling();
    }
    (!keys.is_empty()).then(|| keys.join("+"))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_default_shortcut_shows_its_combination_in_every_catalog() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        for locale in shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let app = support::application(format!(
                "app.tesseratiling.test.shortcut_row_titles.{}",
                locale.replace('-', "")
            ));
            let snapshot_locale = locale.to_owned();
            support::configure_with_snapshot(
                &app,
                Rc::new(PlainLook),
                PreferencesModel::from_config(Settings::default(), &localizer),
                move || {
                    PreferencesModel::from_config(
                        Settings::default(),
                        &Localizer::with_locale(&snapshot_locale),
                    )
                },
                |_| Ok(()),
            );
            app.activate_action("preferences", None);
            support::settle_layout();
            let window = app
                .windows()
                .into_iter()
                .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
                .expect("the preferences window is open");
            let root = window.child().expect("the window has a root");
            support::section_stack(&root).set_visible_child_name("shortcuts");
            support::settle_layout();

            for row in describe_shortcuts(&localizer) {
                let recorder: gtk4::Button = support::named(&root, &row.key);
                let label = recorder_text(&recorder).expect("the recorder shows a combination");
                assert!(
                    !label.is_empty(),
                    "{locale}: {} shows a combination",
                    row.key
                );
                assert_eq!(
                    label.as_str(),
                    tessera_ui::combination_label(&row.accelerator, &localizer)
                        .unwrap_or_else(|| localizer.text("ui-shortcut-disabled")),
                    "{locale}: {} shows its default combination",
                    row.key
                );
            }
            window.destroy();
        }
    });
}
