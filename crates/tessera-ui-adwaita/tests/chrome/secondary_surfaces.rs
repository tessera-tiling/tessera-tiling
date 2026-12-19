// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor of the GTK Preferences window is the dialog its look shows: the plain look
//! opens a modal window that is transient for the Preferences window, and the libadwaita look
//! an `AdwDialog` inside it, which maps no other toplevel.
//!
//! It needs a display, never `:0`:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test chrome secondary_surfaces -- --test-threads=1`.

use crate::support;

use std::rc::Rc;

use crate::support::{en_localizer, looks, settle};
use gtk4::prelude::*;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

/// The widget named `name` in `window` or in any other toplevel, mapped or not.
fn find_anywhere(window: &gtk4::ApplicationWindow, name: &str) -> Option<gtk4::Widget> {
    support::find_named(window.upcast_ref(), name).or_else(|| {
        gtk4::Window::list_toplevels()
            .into_iter()
            .find_map(|toplevel| support::find_named(&toplevel, name))
    })
}

fn mapped_editor(window: &gtk4::ApplicationWindow) -> Option<gtk4::Widget> {
    find_anywhere(window, "rules.editor").filter(|editor| editor.is_mapped())
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_new_rule_opens_the_editor_as_the_dialog_of_the_look() {
    // Escape is sent with xdotool, which reaches X11 windows only.
    if !support::test_env::require_profile(
        "a_new_rule_opens_the_editor_as_the_dialog_of_the_look",
        support::DISPLAY_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            gtk4::init().expect("GTK display is available");
            let app =
                support::application(format!("app.tesseratiling.test.secondarySurfaces.{style}"));
            let mut model = PreferencesModel::new(&en_localizer());
            model.active_tab = SectionId::Rules;
            let window = present_preferences_with_services(
                &app,
                &*look,
                &PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(()))),
            );
            window.present();
            settle();
            let before = gtk4::Window::list_toplevels().len();

            support::find_named(window.upcast_ref(), &support::rules_node(&["new"]))
                .and_downcast::<gtk4::Button>()
                .expect("the New rule button")
                .emit_clicked();
            support::wait_until(|| mapped_editor(&window).is_some());

            let editor = mapped_editor(&window).expect("the editor is shown");
            let plain = style == "gtk";
            let toplevels = gtk4::Window::list_toplevels().len();
            let dialog: gtk4::Widget = if plain {
                assert_eq!(
                    toplevels,
                    before + 1,
                    "{style}: the editor is a window of its own"
                );
                let dialog = editor
                    .root()
                    .and_downcast::<gtk4::Window>()
                    .expect("the editor is in a window");
                assert_ne!(&dialog, window.upcast_ref::<gtk4::Window>(), "{style}");
                assert!(dialog.is_modal(), "{style}: the editor is modal");
                assert_eq!(
                    dialog.transient_for().as_ref(),
                    Some(window.upcast_ref::<gtk4::Window>()),
                    "{style}: the editor is transient for the Preferences window"
                );
                dialog.upcast()
            } else {
                assert_eq!(
                    toplevels, before,
                    "{style}: the editor maps no window of its own"
                );
                let layer = support::find_named(window.upcast_ref(), SHEET_LAYER_NAME)
                    .expect("the dialog is a widget of the window");
                assert_eq!(
                    layer.type_().name(),
                    "AdwDialog",
                    "{style}: libadwaita shows an AdwDialog"
                );
                layer
            };
            assert_eq!(
                dialog.widget_name(),
                SHEET_LAYER_NAME,
                "{style}: the dialog carries the name the launcher finds it by"
            );
            assert!(
                support::wait_until(|| {
                    let focus = if plain {
                        dialog
                            .downcast_ref::<gtk4::Window>()
                            .and_then(gtk4::prelude::GtkWindowExt::focus)
                    } else {
                        gtk4::prelude::GtkWindowExt::focus(&window)
                    };
                    focus.is_some_and(|focus| focus.is_ancestor(&editor))
                }),
                "{style}: the focus is inside the editor"
            );

            // Escape closes the dialog.
            let target = dialog
                .downcast_ref::<gtk4::Window>()
                .cloned()
                .unwrap_or_else(|| window.clone().upcast());
            support::press_keys(&target, &["Escape"]);
            support::wait_until(|| mapped_editor(&window).is_none());
            assert!(
                mapped_editor(&window).is_none(),
                "{style}: Escape closes the editor"
            );
            window.destroy();
        }
    });
}
