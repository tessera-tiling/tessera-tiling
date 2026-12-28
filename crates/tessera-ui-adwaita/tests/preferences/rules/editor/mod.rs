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
    // The window manager must reactivate the preferences window when its modal closes.
    if !support::test_env::require_profile(
        "New Rule Cancel focus (requires a window manager)",
        &["x11", "gnome-wayland", "kwin-wayland"],
    ) {
        return;
    }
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

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn cancel_or_save_then_reopen_keeps_the_form_and_escape_closes_it() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            for save in [false, true] {
                let (open, _page) = open(style, look.clone(), false, None);
                let (_, form) = open_editor(&open.window);
                if save {
                    type_into(&application_field(&form), "firefox");
                }
                let action = if save {
                    "ui-rule-editor-save"
                } else {
                    "ui-rule-editor-cancel"
                };
                button_of(&form, &en(action)).emit_clicked();
                assert!(
                    support::wait_until(|| editor_anywhere(&open.window).is_none()),
                    "{style}: editor closes"
                );
                let (_, reopened) = open_editor(&open.window);
                assert!(
                    support::find_named(&reopened, "rules.editor.app")
                        .is_some_and(|field| field.is_mapped() && field.is_visible()),
                    "{style}: the reopened application field is visible inside the form"
                );
                assert_eq!(
                    application_field(&reopened).text(),
                    "",
                    "{style}: reopened form is present and empty"
                );
                let target = if style == "gtk" {
                    holder(&reopened).upcast::<gtk4::Widget>()
                } else {
                    std::iter::successors(Some(reopened.clone()), gtk4::Widget::parent)
                        .find(|widget| widget.type_().name() == "AdwDialog")
                        .expect("the form is inside the native dialog")
                };
                assert!(
                    support::press_key(
                        &target,
                        gtk4::gdk::Key::Escape,
                        gtk4::gdk::ModifierType::empty()
                    ) > 0,
                    "{style}: the dialog handles Escape"
                );
                assert!(
                    support::wait_until(|| editor_anywhere(&open.window).is_none()),
                    "{style}: Escape closes the reopened form"
                );
            }
        }
    });
}

/// An editor opened a second time has the keyboard as the first one had: Escape closes it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_closes_an_editor_that_was_opened_again() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            for turn in ["first", "second", "third"] {
                let (_new, form) = open_editor(&open.window);
                support::press_keys(&holder(&form), &["Escape"]);
                assert!(
                    support::wait_until(|| editor_anywhere(&open.window).is_none()),
                    "{style}: Escape closes the {turn} editor"
                );
                // The closed dialog leaves the window once it has faded out.
                support::settle_for(40, std::time::Duration::from_millis(20));
            }
        }
    });
}

/// "New rule" pressed right after Cancel opens a new form: the closing of the old editor is not
/// told to the page afterwards, where it would close the new one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_press_of_new_rule_right_after_cancel_opens_a_new_form() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            let (new, form) = open_editor(&open.window);
            application_field(&form).set_text("Thunderbird");

            button_of(&form, &en("ui-rule-editor-cancel")).emit_clicked();
            new.emit_clicked();
            settle();

            assert_new_form(&open.window, style);
        }
    });
}

/// The same after the close button of the dialog: what the reader does next reaches the page after
/// the close, however long the main loop has no idle time.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_press_of_new_rule_right_after_the_dialogs_own_close_opens_a_new_form() {
    if !crate::support::test_env::require_profile(
        "a_press_of_new_rule_right_after_the_dialogs_own_close_opens_a_new_form",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            let (new, form) = open_editor(&open.window);
            application_field(&form).set_text("Thunderbird");

            if style == "adwaita" {
                button_of(&form, &en("ui-button-close")).emit_clicked();
            } else {
                holder(&form).close();
            }
            // GTK hands out the input of the reader at this priority.
            gtk4::glib::source::idle_add_local_full(gtk4::glib::Priority::DEFAULT, move || {
                new.emit_clicked();
                gtk4::glib::ControlFlow::Break
            });
            settle();

            assert_new_form(&open.window, style);
        }
    });
}

/// Whether the pointer reaches `button`: no dialog holds the page under it.
fn pointer_reaches(window: &gtk4::ApplicationWindow, button: &gtk4::Button) -> bool {
    let area = button
        .compute_bounds(window)
        .expect("the button is in the window");
    window
        .pick(
            f64::from(area.x() + area.width() / 2.0),
            f64::from(area.y() + area.height() / 2.0),
            gtk4::PickFlags::DEFAULT,
        )
        .is_some_and(|hit| hit == *button || hit.is_ancestor(button))
}

/// An editor closed before its first frame leaves a page the reader can use: the pointer reaches
/// it, "New rule" opens the editor again, Escape closes that one, and the window still closes.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_editor_closed_before_it_is_drawn_leaves_a_page_that_works() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            let new: gtk4::Button =
                support::named(open.window.upcast_ref(), &support::rules_node(&["new"]));
            new.emit_clicked();
            gtk4::Window::list_toplevels()
                .iter()
                .find_map(|top| support::find_named(top, "rules.editor.cancel"))
                .and_downcast::<gtk4::Button>()
                .expect("the editor has its Cancel")
                .emit_clicked();
            assert!(
                support::wait_until(|| pointer_reaches(&open.window, &new)),
                "{style}: the pointer reaches the page after the early close"
            );

            let (_new, form) = open_editor(&open.window);
            assert_new_form(&open.window, style);
            support::press_keys(&holder(&form), &["Escape"]);
            assert!(
                support::wait_until(|| editor_anywhere(&open.window).is_none()),
                "{style}: Escape closes the editor"
            );
            assert!(
                support::wait_until(|| pointer_reaches(&open.window, &new)),
                "{style}: the pointer reaches the page again"
            );

            open.window.close();
            assert!(
                support::wait_until(|| !open.window.is_visible()),
                "{style}: the window closes"
            );
        }
    });
}

/// "New rule" pressed again before the first frame of an editor that was just closed opens it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_editor_closed_and_opened_again_before_it_is_drawn_stays_open() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            let new: gtk4::Button =
                support::named(open.window.upcast_ref(), &support::rules_node(&["new"]));
            new.emit_clicked();
            gtk4::Window::list_toplevels()
                .iter()
                .find_map(|top| support::find_named(top, "rules.editor.cancel"))
                .and_downcast::<gtk4::Button>()
                .expect("the editor has its Cancel")
                .emit_clicked();
            new.emit_clicked();
            settle();

            assert_new_form(&open.window, style);
        }
    });
}

/// The editor is open and empty, and stays so once the main loop has nothing left to do.
fn assert_new_form(window: &gtk4::ApplicationWindow, style: &str) {
    support::settle_for(25, std::time::Duration::from_millis(20));
    let form = editor_anywhere(window)
        .unwrap_or_else(|| panic!("{style}: the press of New rule opens the editor"));
    assert_eq!(
        application_field(&form).text(),
        "",
        "{style}: the editor is a new form"
    );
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

fn window_picker(
    style: &str,
    look: Rc<dyn GtkLook>,
    id: &str,
) -> (OpenPreferences, gtk4::Button, gtk4::Widget, gtk4::DropDown) {
    use tessera_ui::preferences::{OpenWindowRow, OpenWindows};

    let open = OpenPreferences::builder(look)
        .id(id)
        .open_windows(OpenWindows::Listed(vec![OpenWindowRow {
            identity: tessera_core::model::ApplicationIdentity::from_wm_class("Firefox"),
            app_name: None,
            size: None,
            app: "Firefox".into(),
            instance: "firefox".into(),
            title: Some("Docs".into()),
            placement: None,
            workspace: None,
        }]))
        .open();
    let _page = support::show_section(&open.window, SectionId::Rules, style);
    let (new, form) = open_editor(&open.window);
    let picker = support::find_widget(&form, &|w| {
        w.is::<gtk4::DropDown>() && w.has_css_class("tessera-choice-unset") && w.is_sensitive()
    })
    .and_downcast::<gtk4::DropDown>()
    .expect("open-window picker");
    assert_eq!(picker.model().unwrap().n_items(), 2);
    assert_eq!(picker.selected(), 0);
    assert_eq!(application_field(&form).text(), "");
    (open, new, form, picker)
}

#[test]
#[ignore = "requires a GTK display"]
fn saving_immediately_uses_the_selected_window() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _new, form, picker) =
                window_picker(style, look, &format!("rules.{style}.immediate"));
            type_into(&application_field(&form), "Other");
            let save = button_of(&form, &en("ui-rule-editor-save"));
            assert!(save.is_sensitive());
            picker.set_selected(1);
            save.emit_clicked();
            settle();
            assert!(
                matches!(open.changes.borrow().as_slice(),
                    [PreferencesChange::AddRule { app, .. }] if app == "Firefox"),
                "{style}: {:?}",
                open.changes.borrow()
            );
        }
    });
}

#[test]
#[ignore = "requires a GTK display"]
fn a_window_choice_belongs_to_the_form_that_sent_it() {
    crate::support::synced(|| {
        let styles = looks();
        assert!(styles.iter().any(|(style, _)| *style == "adwaita"));
        for (style, look) in styles {
            for cancel in [false, true] {
                let (open, new, form, picker) =
                    window_picker(style, look.clone(), &format!("rules.{style}.probe{cancel}"));
                let close = button_of(&form, &en("ui-rule-editor-cancel"));
                picker.set_selected(1);
                if cancel {
                    close.emit_clicked();
                    new.emit_clicked();
                    assert_new_form(&open.window, style);
                } else {
                    support::settle_for(25, Duration::from_millis(20));
                    let current = editor_anywhere(&open.window).expect("current form");
                    assert_eq!(application_field(&current).text(), "Firefox", "{style}");
                }
            }
        }
    });
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hiding_before_the_first_frame_allows_the_same_window_to_reopen_the_editor() {
    crate::support::synced(|| {
        let (style, look) = looks()
            .into_iter()
            .find(|(style, _)| *style == "adwaita")
            .expect("requires libadwaita");
        let (open, _page) = open(style, look, false, None);
        let new: gtk4::Button =
            support::named(open.window.upcast_ref(), &support::rules_node(&["new"]));
        assert!(new.grab_focus());
        new.emit_clicked();
        assert!(support::find_named(open.window.upcast_ref(), "rules.editor.cancel").is_some());
        open.window.set_visible(false);
        open.window.present();
        assert!(
            support::wait_until(|| new.is_mapped() && pointer_reaches(&open.window, &new)),
            "the page accepts clicks after the window returns"
        );
        new.emit_clicked();
        assert!(
            support::wait_until(|| editor_anywhere(&open.window).is_some()),
            "New rule reopens a mapped editor in the same window"
        );
        assert_new_form(&open.window, style);
        open.window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_drawn_editor_does_not_show_again_with_the_window_that_hid() {
    crate::support::synced(|| {
        let (style, look) = looks()
            .into_iter()
            .find(|(style, _)| *style == "adwaita")
            .expect("requires libadwaita");
        let (open, _page) = open(style, look, false, None);
        let (new, _form) = open_editor(&open.window);
        support::settle_for(25, Duration::from_millis(20));
        open.window.set_visible(false);
        settle();
        open.window.present();
        let shown = std::cell::Cell::new(false);
        assert!(
            support::wait_until(|| {
                shown.set(shown.get() || editor_anywhere(&open.window).is_some());
                new.is_mapped() && pointer_reaches(&open.window, &new)
            }),
            "the page accepts clicks after the window returns"
        );
        assert!(!shown.get(), "the closed editor stays away");
        open.window.destroy();
    });
}
