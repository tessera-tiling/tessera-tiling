// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Rules page of the GTK preferences window, realized from the core's tree, and its editor
//! sheet; the draft kept across tab switches and the number entries. One test target, one `mod`
//! per area.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_rules -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;

mod editor_surface;
mod layout;
mod number_entry;
mod preferences_capture_picker;
mod tab_draft;
mod window;

/// The Rules page as the core declares it, realized by the peers of the GTK factory: the editor
/// is a sheet over the preferences window, shown while the core's state has an editor open;
/// what the reader does goes to the state, which decides.
///
/// The page is a window, so these need a display:
/// the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_rules rules_page::`.
mod rules_page {

    use std::cell::RefCell;
    use std::rc::Rc;

    use gtk4::prelude::*;
    use tessera_i18n::Localizer;
    use tessera_ui::{ChangeFailure, PreferencesChange};

    use crate::support::{self, find_widget, settle, wait_until};
    use crate::window::section_window;
    use tessera_ui::PreferencesModel;
    use tessera_ui::preferences::ClickPickOutcome;
    use tessera_ui_gtk_toolkit::preferences::PlainLook;
    use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

    /// A window on the Rules page with a click picker the test ends by hand.
    fn picking_window(id: &str) -> (Rc<support::ScriptedPicker>, gtk4::ApplicationWindow) {
        gtk4::init().expect("GTK display is available");
        let picker = Rc::new(support::ScriptedPicker::default());
        let app = support::application(format!("app.tesseratiling.test.rules_pick.{id}"));
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())))
                .with_click_picker(picker.clone());
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        support::section_stack(window.upcast_ref()).set_visible_child_name("rules");
        settle();
        (picker, window)
    }

    fn english(id: &str) -> String {
        Localizer::with_locale("en").text(id)
    }

    type Changes = Rc<RefCell<Vec<PreferencesChange>>>;

    /// A window on the Rules page whose changes are all taken and kept.
    fn rules_window(id: &str) -> (gtk4::ApplicationWindow, Changes) {
        let changes: Changes = Rc::default();
        let (_app, window) = section_window(
            id,
            "rules",
            Rc::new({
                let changes = Rc::clone(&changes);
                move |change| {
                    changes.borrow_mut().push(change);
                    Ok(())
                }
            }),
        );
        assert!(
            wait_until(|| window.is_active()),
            "the preferences window is active"
        );
        (window, changes)
    }

    /// A window on the Rules page whose session refuses the next change with `NotSaved`, once:
    /// what the reader typed stays in the field, because they may retry it.
    fn refusing_window(id: &str) -> (gtk4::ApplicationWindow, Rc<RefCell<Option<ChangeFailure>>>) {
        let refusal: Rc<RefCell<Option<ChangeFailure>>> = Rc::default();
        let (_app, window) = section_window(
            id,
            "rules",
            Rc::new({
                let refusal = Rc::clone(&refusal);
                move |_change| refusal.borrow_mut().take().map_or(Ok(()), Err)
            }),
        );
        assert!(
            wait_until(|| window.is_active()),
            "the preferences window is active"
        );
        (window, refusal)
    }

    /// The form of the editor, while it is shown: the plain look shows it in a modal window of
    /// its own over the preferences window.
    fn editor(window: &gtk4::ApplicationWindow) -> Option<gtk4::Widget> {
        support::find_named_or_in_dialogs(window.upcast_ref(), "rules.editor")
            .filter(|sheet| sheet.is_mapped())
            .map(support::with_footer)
    }

    fn button_of(root: &gtk4::Widget, id: &str) -> gtk4::Button {
        let text = english(id);
        find_widget(root, &|widget| {
            widget.downcast_ref::<gtk4::Button>().is_some_and(|button| {
                button.label().as_deref() == Some(text.as_str())
                    || find_widget(button.upcast_ref(), &|inner| {
                        inner
                            .downcast_ref::<gtk4::Label>()
                            .is_some_and(|label| label.text() == text)
                    })
                    .is_some()
            })
        })
        .and_downcast()
        .unwrap_or_else(|| panic!("no button reads {text:?}"))
    }

    /// Opens the editor with the "New rule" button of the page.
    fn open_editor(window: &gtk4::ApplicationWindow) -> (gtk4::Button, gtk4::Widget) {
        let new: gtk4::Button = support::named(window.upcast_ref(), &support::rules_node(&["new"]));
        new.grab_focus();
        new.emit_clicked();
        settle();
        let e = editor(window).expect("the editor opens as a sheet over the window");
        (new, e)
    }

    /// The window the editor is shown in.
    fn dialog_of(editor: &gtk4::Widget) -> gtk4::Window {
        editor
            .root()
            .and_downcast::<gtk4::Window>()
            .expect("the editor is in a window")
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_new_rule_button_opens_the_editor_over_the_window_and_cancel_gives_the_focus_back() {
        // The window manager must reactivate the preferences window when its modal closes.
        if !tessera_ui_test_support::test_support::test_env::require_profile(
            "New Rule Cancel focus (requires a window manager)",
            &["x11", "gnome-wayland", "kwin-wayland"],
        ) {
            return;
        }
        gtk4::test_synced(|| {
            let (window, changes) = rules_window("rules-cancel");
            assert!(
                editor(&window).is_none(),
                "no editor is open before the reader asks"
            );

            let (new, editor_card) = open_editor(&window);
            let dialog = dialog_of(&editor_card);
            assert!(
                dialog.is_modal() && dialog.transient_for().as_ref() == Some(window.upcast_ref()),
                "the editor is a modal window of the preferences window, which waits for it"
            );

            button_of(&editor_card, "ui-rule-editor-cancel").emit_clicked();
            settle();
            assert!(editor(&window).is_none(), "Cancel takes the editor away");
            assert!(changes.borrow().is_empty(), "Cancel sends nothing");
            let (_, reopened) = open_editor(&window);
            assert!(
                support::find_typed::<gtk4::Entry>(&reopened).is_some_and(|field| field
                    .is_mapped()
                    && gtk4::prelude::WidgetExt::is_visible(&field)),
                "the reopened editor contains its application field"
            );
            support::press_key(
                &dialog_of(&reopened),
                gtk4::gdk::Key::Escape,
                gtk4::gdk::ModifierType::empty(),
            );
            settle();
            assert!(
                editor(&window).is_none(),
                "Escape closes the reopened editor"
            );
            assert!(
                wait_until(|| new.has_focus()),
                "the focus goes back to the button that opened the editor"
            );
            window.destroy();
        });
    }

    /// Destroying the preferences window takes the editor it opened away with it: no editor is
    /// left on screen over a window that is gone.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn destroying_the_window_takes_its_open_editor_away() {
        gtk4::test_synced(|| {
            let (window, _changes) = rules_window("rules-destroy-open");
            let (_new, editor_card) = open_editor(&window);
            let dialog = dialog_of(&editor_card);
            window.destroy();
            settle();
            assert!(
                !dialog.is_mapped(),
                "the editor goes away with the window that opened it"
            );
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_reach_preview_uses_its_declared_surface_style() {
        gtk4::test_synced(|| {
            let (window, _changes) = rules_window("rules-reach-style");
            let (_new, editor_card) = open_editor(&window);
            let reach_styled = support::find_widget(&editor_card, &|widget| {
                widget.has_css_class("tessera-reach")
            })
            .is_some();

            assert!(
                reach_styled,
                "the tree's Reach look is styled on its GTK group"
            );
            window.destroy();
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn escape_and_the_window_close_are_the_editors_close_and_the_editor_opens_again_afterwards() {
        gtk4::test_synced(|| {
            let (window, _changes) = rules_window("rules-close");

            let (_new, first) = open_editor(&window);
            support::press_key(
                &dialog_of(&first),
                gtk4::gdk::Key::Escape,
                gtk4::gdk::ModifierType::empty(),
            );
            settle();
            assert!(editor(&window).is_none(), "Escape closes the editor");

            let (_new, second) = open_editor(&window);
            dialog_of(&second).close();
            settle();
            assert!(
                editor(&window).is_none(),
                "the close of the editor's window closes the editor"
            );

            let (_new, third) = open_editor(&window);
            assert!(
                third.is_mapped(),
                "the editor opens again after it was closed"
            );
            window.destroy();
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_rule_is_saved_once_it_names_an_application_and_the_editor_goes_away() {
        gtk4::test_synced(|| {
            let (window, changes) = rules_window("rules-save");
            let (_new, editor_card) = open_editor(&window);
            let save = button_of(&editor_card, "ui-rule-editor-save");
            assert!(
                !save.is_sensitive(),
                "a rule without an application cannot be saved"
            );

            let app: gtk4::Entry = support::find_typed(&editor_card)
                .expect("the editor has the field for the application");
            app.set_text("firefox");
            settle();
            let save = button_of(&editor_card, "ui-rule-editor-save");
            assert!(
                save.is_sensitive(),
                "the application makes the rule complete"
            );

            save.emit_clicked();
            settle();
            assert!(editor(&window).is_none(), "Save takes the editor away");
            assert_eq!(changes.borrow().len(), 1, "Save sends one change");
            let (_, reopened) = open_editor(&window);
            assert!(
                support::find_typed::<gtk4::Entry>(&reopened).is_some_and(|field| field
                    .is_mapped()
                    && gtk4::prelude::WidgetExt::is_visible(&field)),
                "the reopened editor contains its application field"
            );
            support::press_key(
                &dialog_of(&reopened),
                gtk4::gdk::Key::Escape,
                gtk4::gdk::ModifierType::empty(),
            );
            settle();
            assert!(
                editor(&window).is_none(),
                "Escape closes the reopened editor"
            );
            window.destroy();
        });
    }

    /// The add of a rule the session does not take keeps what the reader typed in the
    /// application entry: they may correct or retry it (OpenSpec 6.1).
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_failed_add_keeps_the_typed_text() {
        gtk4::test_synced(|| {
            let (window, refusal) = refusing_window("rules-keep-text");
            let (_new, editor_card) = open_editor(&window);
            let app: gtk4::Entry = support::find_typed(&editor_card)
                .expect("the editor has the field for the application");
            app.set_text("krita");
            settle();

            *refusal.borrow_mut() = Some(ChangeFailure::NotSaved {
                message: "not saved".to_owned(),
                detail: "disk full".to_owned(),
            });
            button_of(&editor_card, "ui-rule-editor-save").emit_clicked();
            settle();

            let editor_card = editor(&window).expect("a save the session refused keeps the editor");
            let app: gtk4::Entry = support::find_typed(&editor_card)
                .expect("the editor still has the field for the application");
            assert_eq!(
                app.text().as_str(),
                "krita",
                "the failed add keeps the typed text"
            );
            window.destroy();
        });
    }

    /// The entry clears only after a successful save: the failure keeps the typed text, the
    /// taken save takes the editor away and the next add starts empty (OpenSpec 6.1).
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_entry_clears_only_after_a_successful_save() {
        gtk4::test_synced(|| {
            let (window, refusal) = refusing_window("rules-clear-on-save");
            let (_new, editor_card) = open_editor(&window);
            let app: gtk4::Entry = support::find_typed(&editor_card)
                .expect("the editor has the field for the application");
            app.set_text("krita");
            settle();

            *refusal.borrow_mut() = Some(ChangeFailure::NotSaved {
                message: "not saved".to_owned(),
                detail: "disk full".to_owned(),
            });
            button_of(&editor_card, "ui-rule-editor-save").emit_clicked();
            settle();
            let editor_card = editor(&window).expect("the failed save keeps the editor open");
            let app: gtk4::Entry = support::find_typed(&editor_card)
                .expect("the editor still has the field for the application");
            assert_eq!(
                app.text().as_str(),
                "krita",
                "the failure keeps the typed text"
            );

            button_of(&editor_card, "ui-rule-editor-save").emit_clicked();
            settle();
            assert!(
                editor(&window).is_none(),
                "the taken save takes the editor away"
            );

            // The add entry is clear: the next add starts empty, with no text of the last one.
            let (_new, editor_card) = open_editor(&window);
            let app: gtk4::Entry = support::find_typed(&editor_card)
                .expect("the editor has the field for the application");
            assert_eq!(
                app.text().as_str(),
                "",
                "the entry clears after a successful save"
            );
            window.destroy();
        });
    }

    /// An editor with no application says which application is missing (the catalog line the
    /// core names), and the line is the same one the rule's other gaps use.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn an_empty_add_names_the_missing_application() {
        gtk4::test_synced(|| {
            let (window, _changes) = rules_window("rules-needs-app");
            let (_new, editor_card) = open_editor(&window);
            let said = tessera_i18n::Localizer::with_locale("en").text("ui-rule-editor-needs-app");
            let shown = support::descendants(&editor_card)
                .into_iter()
                .filter_map(|w| w.downcast::<gtk4::Label>().ok())
                .any(|label| label.is_mapped() && label.text().as_str() == said);
            assert!(shown, "the editor without an application says: {said}");
            window.destroy();
        });
    }

    /// The reason line is reserved: naming the application takes the sentence away and the
    /// editor keeps its height, so Cancel and Save do not move.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_error_area_keeps_its_height() {
        gtk4::test_synced(|| {
            let (window, _changes) = rules_window("rules-error-height");
            let (_new, editor_card) = open_editor(&window);
            let before = editor_card.height();
            let save_before = button_of(&editor_card, "ui-rule-editor-save")
                .compute_bounds(&editor_card)
                .expect("save bounds")
                .y();
            let app: gtk4::Entry = support::find_typed(&editor_card)
                .expect("the editor has the field for the application");
            app.set_text("firefox");
            settle();
            assert_eq!(
                editor_card.height(),
                before,
                "the editor keeps its height when the reason goes"
            );
            let save_after = button_of(&editor_card, "ui-rule-editor-save")
                .compute_bounds(&editor_card)
                .expect("save bounds")
                .y();
            assert!(
                (save_after - save_before).abs() < 1.0,
                "Save did not move: {save_before} -> {save_after}"
            );
            window.destroy();
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_default_for_the_other_windows_and_the_small_window_line_go_to_the_state() {
        gtk4::test_synced(|| {
            let (window, changes) = rules_window("rules-default");
            let root = window.upcast_ref::<gtk4::Widget>();

            let tile: gtk4::CheckButton = support::named(root, "rules.mode-tile");
            let float: gtk4::CheckButton = support::named(root, "rules.mode-float");
            let (pressed, blacklist) = if float.is_active() {
                (&tile, true)
            } else {
                (&float, false)
            };
            pressed.set_active(true);
            settle();
            assert!(
                matches!(
                    changes.borrow().last(),
                    Some(PreferencesChange::SetFloatingIsBlacklist(sent)) if *sent == blacklist
                ),
                "the radio the reader presses is the default: {:?}",
                changes.borrow()
            );

            let before = changes.borrow().len();
            let small: gtk4::Switch = support::named(root, "rules.small-windows");
            small.set_active(!small.is_active());
            settle();
            assert_eq!(
                changes.borrow().len(),
                before + 1,
                "the small-window switch is one change"
            );
            window.destroy();
        });
    }

    /// Closing the preferences window while the editor waits for a pick ends the pick, once.
    /// Core: `pages_rules_state.rs` a_pick_that_cannot_start_says_so_and_closing_the_editor_ends_a_running_one.

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn closing_the_window_during_a_pick_cancels_it() {
        gtk4::test_synced(|| {
            let (picker, window) = picking_window("close-armed");
            let (_new, editor_card) = open_editor(&window);
            button_of(&editor_card, "ui-button-pick-by-click").emit_clicked();
            settle();
            assert_eq!(picker.begun.get(), 1, "the pick started");

            window.close();
            settle();
            assert_eq!(picker.cancelled.get(), 1, "the close cancels the pick once");
            picker.finish(ClickPickOutcome::Cancelled);
            window.destroy();
            assert_eq!(picker.cancelled.get(), 1, "nothing is armed any more");
        });
    }

    /// Closing the editor that started a pick ends the pick too; with no pick armed it ends
    /// nothing.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn leaving_the_editor_during_a_pick_cancels_it() {
        gtk4::test_synced(|| {
            let (picker, window) = picking_window("leave-armed");
            let (_new, editor_card) = open_editor(&window);
            button_of(&editor_card, "ui-button-pick-by-click").emit_clicked();
            settle();
            button_of(&editor_card, "ui-rule-editor-cancel").emit_clicked();
            settle();
            assert_eq!(
                picker.cancelled.get(),
                1,
                "closing the editor ends the pick"
            );
            picker.finish(ClickPickOutcome::Cancelled);
            window.destroy();
            assert_eq!(picker.cancelled.get(), 1);
        });
    }
}
