// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use gtk4::prelude::*;
use support::{settle, wait_until};
use tessera_i18n::Localizer;
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;

/// The sheet that adds a layout is a window of its own: the window frame shows its title and its
/// close button, so the card inside shows neither again (two close buttons, two titles).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_add_sheet_shows_its_title_and_close_button_once_in_the_window_frame() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = support::OpenPreferences::open("sheetChrome", "en");
        support::section_stack(open.window.upcast_ref()).set_visible_child_name("layouts");
        settle();
        let add = support::button_labelled(
            open.window.upcast_ref(),
            &Localizer::with_locale("en").text("ui-layouts-add-layout"),
        );
        add.emit_clicked();
        let sheet = || {
            gtk4::Window::list_toplevels()
                .into_iter()
                .filter_map(|toplevel| toplevel.downcast::<gtk4::Window>().ok())
                .find(|dialog| dialog.widget_name() == SHEET_LAYER_NAME && dialog.is_visible())
        };
        assert!(wait_until(|| sheet().is_some()), "the add sheet is open");
        let sheet = sheet().expect("the add sheet is open");
        // The first label of the form is the title of the card.
        let title =
            support::find_typed::<gtk4::Label>(&sheet.child().expect("the sheet holds a form"))
                .expect("the card starts with its title");
        let close = title
            .next_sibling()
            .and_then(|body| body.first_child())
            .and_downcast::<gtk4::Button>()
            .expect("the card body starts with its close button");
        assert!(!title.is_visible(), "the window frame holds the title");
        assert!(
            !close.is_visible(),
            "the window frame holds the close button"
        );
        sheet.close();
        open.window.destroy();
    });
}

/// The rule editor is a dialog window: the window frame draws its close button, so the form
/// shows no second one above "When".
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_rule_editor_shows_its_close_button_only_in_the_window_frame() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = support::OpenPreferences::open("ruleEditorChrome", "en");
        support::section_stack(open.window.upcast_ref()).set_visible_child_name("rules");
        let new_button = support::rules_node(&["new"]);
        assert!(wait_until(|| support::find_named(
            open.window.upcast_ref(),
            &new_button
        )
        .is_some()));
        let new: gtk4::Button = support::named(open.window.upcast_ref(), &new_button);
        new.emit_clicked();
        settle();
        let editor = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|toplevel| toplevel.downcast::<gtk4::Window>().ok())
            .find(|window| window.is_visible() && window != &open.window)
            .expect("the rule editor is open");
        // The form's first control is the close button the core keeps for Escape.
        let close =
            support::find_typed::<gtk4::Button>(&editor.child().expect("the editor holds a form"))
                .expect("the form starts with its close button");
        assert!(
            !close.is_visible(),
            "the window frame holds the close button"
        );
        assert!(
            open.window.has_css_class("tessera-dimmed"),
            "the window under the editor is dimmed"
        );
        editor.set_visible(false);
        settle();
        assert!(
            !open.window.has_css_class("tessera-dimmed"),
            "the window is lit again once the editor is gone"
        );
        open.window.destroy();
    });
}
