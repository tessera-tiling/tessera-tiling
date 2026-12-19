// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

use tessera_ui::PreferencesChange;

mod layout;

/// Opens the editor with the "New rule" button of the page.
fn open_editor(window: &gtk4::ApplicationWindow) -> (gtk4::Button, gtk4::Widget) {
    let new: gtk4::Button = support::named(window.upcast_ref(), &support::rules_node(&["new"]));
    new.grab_focus();
    new.emit_clicked();
    settle();
    assert!(
        support::wait_until(|| editor_anywhere(window).is_some()),
        "the editor opens"
    );
    (new, editor_anywhere(window).expect("the editor is shown"))
}

/// The field of the editor for the application.
fn application_field(editor: &gtk4::Widget) -> gtk4::Editable {
    editor_field(editor, "rules.editor.app")
}

/// The window that holds `editor`: the one Escape is pressed in.
fn holder(editor: &gtk4::Widget) -> gtk4::Window {
    editor
        .root()
        .and_downcast()
        .expect("the editor is shown in a window")
}

/// The editor is the dialog of the look: the plain look opens a modal window transient for the
/// preferences window, libadwaita an `AdwDialog` inside it that maps no other window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_editor_is_the_dialog_of_the_look() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            let before = gtk4::Window::list_toplevels().len();

            let (_new, form) = open_editor(&open.window);

            let toplevels = gtk4::Window::list_toplevels().len();
            if style == "gtk" {
                assert_eq!(toplevels, before + 1, "{style}: the editor is a window");
                let dialog = holder(&form);
                assert!(dialog.is_modal(), "{style}: the editor is modal");
                assert_eq!(
                    dialog.transient_for().as_ref(),
                    Some(open.window.upcast_ref::<gtk4::Window>()),
                    "{style}: the editor is transient for the preferences window"
                );
            } else {
                assert_eq!(toplevels, before, "{style}: the editor maps no window");
                assert!(
                    support::find_named(open.window.upcast_ref(), "rules.editor")
                        .is_some_and(|editor| editor.is_mapped()),
                    "{style}: the editor is inside the preferences window"
                );
            }
        }
    });
}

/// The editor opens over the preferences window; Cancel takes it away, sends nothing and gives
/// the focus back to the button that opened it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_new_rule_button_opens_the_editor_and_cancel_gives_the_focus_back() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            assert!(
                editor_anywhere(&open.window).is_none(),
                "{style}: no editor is open before the reader asks"
            );

            let (new, form) = open_editor(&open.window);
            button_of(&form, &en("ui-rule-editor-cancel")).emit_clicked();
            settle();
            assert!(
                support::wait_until(|| editor_anywhere(&open.window).is_none()),
                "{style}: Cancel takes the editor away"
            );
            assert!(
                open.changes.borrow().is_empty(),
                "{style}: Cancel sends nothing"
            );
            assert!(
                support::wait_until(|| new.has_focus()),
                "{style}: the focus goes back to the button that opened the editor"
            );
        }
    });
}

/// The Adwaita editor uses its dialog-header close control; plain GTK uses the native frame,
/// so the form must not show a duplicate close button.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_editor_has_one_close_button_that_takes_it_away() {
    if !crate::support::test_env::require_profile(
        "the_editor_has_one_close_button_that_takes_it_away",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            let (new, form) = open_editor(&open.window);

            let buttons: Vec<String> = support::widgets_under(&form)
                .into_iter()
                .filter(|widget| widget.is_mapped() && widget.is::<gtk4::Button>())
                .filter_map(|widget| name_of(&widget))
                .collect();
            if style == "adwaita" {
                // The dialog draws its own close button in its header; the form and the footer add none.
                let close = en("ui-button-close");
                assert_eq!(
                    buttons.iter().filter(|name| **name == close).count(),
                    1,
                    "{style}: only the dialog header closes the editor: {buttons:?}"
                );
                assert_eq!(
                    buttons.get(1).map(String::as_str),
                    Some(en("ui-rule-editor-cancel").as_str()),
                    "{style}: the form and its footer follow the header: {buttons:?}"
                );
                continue;
            }
            let close = en("ui-button-close");
            assert_eq!(
                buttons.iter().filter(|name| **name == close).count(),
                0,
                "{style}: the native frame closes the editor; no duplicate form close: {buttons:?}"
            );

            holder(&form).close();
            settle();
            assert!(
                support::wait_until(|| editor_anywhere(&open.window).is_none()),
                "{style}: the native frame close takes the editor away"
            );
            assert!(
                open.changes.borrow().is_empty(),
                "{style}: closing sends nothing"
            );
            assert!(
                support::wait_until(|| new.has_focus()),
                "{style}: the focus goes back to the button that opened the editor"
            );
        }
    });
}

/// Escape closes the editor and it opens again.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_closes_the_editor_and_it_opens_again() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);

            let (_new, first) = open_editor(&open.window);
            support::press_keys(&holder(&first), &["Escape"]);
            assert!(
                support::wait_until(|| editor_anywhere(&open.window).is_none()),
                "{style}: Escape closes the editor"
            );

            let (_new, second) = open_editor(&open.window);
            assert!(
                second.is_mapped(),
                "{style}: the editor opens again after it was closed"
            );
            assert!(
                open.changes.borrow().is_empty(),
                "{style}: closing sends nothing"
            );
        }
    });
}

/// A rule is saved once it names an application; Save sends one change and the editor goes. A
/// save the session refuses keeps the editor open with what the reader typed and says why in the
/// feedback band.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_rule_is_saved_once_it_names_an_application_and_a_refused_save_keeps_the_editor() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look.clone(), false, None);
            let (_new, form) = open_editor(&open.window);
            let save = button_of(&form, &en("ui-rule-editor-save"));
            assert!(
                !save.is_sensitive(),
                "{style}: a rule without an application cannot be saved"
            );

            type_into(&application_field(&form), "firefox");
            assert!(
                save.is_sensitive(),
                "{style}: the application makes the rule complete"
            );
            save.emit_clicked();
            settle();
            assert!(
                support::wait_until(|| editor_anywhere(&open.window).is_none()),
                "{style}: Save takes the editor away"
            );
            assert!(
                matches!(
                    open.changes.borrow().as_slice(),
                    [PreferencesChange::AddRule { .. }]
                ),
                "{style}: Save sends one change: {:?}",
                open.changes.borrow()
            );
            drop(open);

            let refusal = ChangeFailure::Rejected("refused".to_owned());
            let (open, _page) = super::open(style, look, false, Some(refusal));
            let (_new, form) = open_editor(&open.window);
            let field = application_field(&form);
            type_into(&field, "firefox");
            button_of(&form, &en("ui-rule-editor-save")).emit_clicked();
            settle();
            assert!(
                wait_for_feedback(&open.window, "refused"),
                "{style}: the feedback band says why: {:?}",
                feedback(&open.window)
            );
            assert!(
                editor_anywhere(&open.window).is_some(),
                "{style}: the refused save keeps the editor open"
            );
            assert_eq!(
                field.text().as_str(),
                "firefox",
                "{style}: what was typed is still there"
            );
        }
    });
}

/// A rule for a window title opens in the editor and Save replaces that rule only.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_title_rule_opens_in_the_editor_and_saving_replaces_it() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, true, None);
            rule_row_button(&page, "Docs", &en("ui-rules-edit")).emit_clicked();
            settle();
            assert!(
                support::wait_until(|| editor_anywhere(&open.window).is_some()),
                "{style}: the editor opens"
            );
            let form = editor_anywhere(&open.window).expect("the editor is shown");

            button_of(&form, &en("ui-rule-editor-save")).emit_clicked();
            settle();
            assert!(
                matches!(
                    open.changes.borrow().as_slice(),
                    [PreferencesChange::ReplaceRule { .. }]
                ),
                "{style}: {:?}",
                open.changes.borrow()
            );
        }
    });
}
