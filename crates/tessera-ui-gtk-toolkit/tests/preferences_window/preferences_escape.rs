// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use support::{find_named_as, settle, wait_until};
use tessera_i18n::Localizer;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

type Seen = Rc<RefCell<Vec<PreferencesChange>>>;

/// A window on `section` over the default model whose changes are all taken and recorded.
fn window_on(id: &str, section: &str) -> (gtk4::ApplicationWindow, Seen, PreferencesModel) {
    gtk4::init().expect("GTK display is available");
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let seen: Seen = Rc::default();
    let app = support::application(format!("app.tesseratiling.test.preferences_escape.{id}"));
    let services = PreferencesServices::new(
        Rc::new({
            let model = model.clone();
            move || model.clone()
        }),
        Rc::new({
            let seen = Rc::clone(&seen);
            move |change| {
                seen.borrow_mut().push(change);
                Ok(())
            }
        }),
    );
    let window = present_preferences_with_services(&app, &PlainLook, &services);
    window.present();
    support::section_stack(window.upcast_ref()).set_visible_child_name(section);
    settle();
    assert!(wait_until(|| window.is_active()), "the window is active");
    (window, seen, model)
}

/// The text box named `name` on the page, its fold open.
fn text_box<T: IsA<gtk4::Widget>>(window: &gtk4::ApplicationWindow, name: &str) -> T {
    let field = find_named_as::<T>(window.upcast_ref(), name)
        .unwrap_or_else(|| panic!("the page has a box named {name} of the expected kind"));
    support::open_fold_of(&field);
    field
}

/// The reader types text that is no number in `field`: the core keeps it as the draft.
fn type_draft<F: IsA<gtk4::Editable> + IsA<gtk4::Widget>>(field: &F, text: &str) {
    field.grab_focus();
    field.set_text(text);
    settle();
    assert_eq!(field.text(), text, "the box shows what the reader typed");
}

fn press_escape(target: &impl IsA<gtk4::Widget>) -> usize {
    let handled = support::press_key(
        target,
        gtk4::gdk::Key::Escape,
        gtk4::gdk::ModifierType::empty(),
    );
    settle();
    handled
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_shows_the_stored_value_and_a_second_escape_closes_the_window() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let (window, seen, _model) = window_on("stored-then-close", "layouts");
        let field = text_box::<gtk4::SpinButton>(&window, "layouts.min-width");
        let stored = field.text();

        type_draft(&field, "12a");
        press_escape(&window);

        assert_eq!(field.text(), stored, "Escape shows the stored value again");
        assert!(
            window.is_visible(),
            "the Escape that dropped a draft keeps the window"
        );
        press_escape(&window);
        assert!(
            !window.is_visible(),
            "an Escape with nothing to drop closes the window"
        );
        assert!(seen.borrow().is_empty(), "nothing reached the session");
        window.destroy();
    });
}

/// Two drafts on one page: each Escape drops the latest, whichever box the reader edited last.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_drops_every_draft_of_the_page_before_the_window_closes() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let (window, _seen, _model) = window_on("two-drafts", "layouts");
        let interval = text_box::<gtk4::SpinButton>(&window, "layouts.resize-interval");
        let width = text_box::<gtk4::SpinButton>(&window, "layouts.min-width");
        let (interval_stored, width_stored) = (interval.text(), width.text());

        type_draft(&interval, "34b");
        type_draft(&width, "12a");
        press_escape(&window);
        assert_eq!(width.text(), width_stored, "the latest draft goes first");
        assert_eq!(interval.text(), "34b", "the earlier draft stays");

        press_escape(&window);
        assert_eq!(interval.text(), interval_stored, "then the earlier one");
        assert!(window.is_visible(), "a draft was still left to drop");

        press_escape(&window);
        assert!(!window.is_visible(), "with no draft left the window closes");
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_on_the_rules_limit_drops_the_draft_and_keeps_the_window() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let (window, seen, _model) = window_on("rules-limit", "rules");
        let field = text_box::<gtk4::SpinButton>(&window, "rules.small-window-threshold");
        let stored = field.text();

        type_draft(&field, "9x");
        press_escape(&window);

        assert_eq!(field.text(), stored, "Escape shows the stored limit again");
        assert!(window.is_visible(), "the draft went; the window stays");
        press_escape(&window);
        assert!(!window.is_visible(), "the next Escape closes the window");
        assert!(seen.borrow().is_empty(), "nothing reached the session");
        window.destroy();
    });
}

/// Escape with the editor open closes it with nothing saved, and the focus goes back to the
/// button that opened it; the window stays until a later Escape.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_closes_the_rules_editor_and_the_focus_returns() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let (window, seen, _model) = window_on("rules-editor", "rules");
        let new: gtk4::Button = support::named(window.upcast_ref(), &support::rules_node(&["new"]));
        new.grab_focus();
        new.emit_clicked();
        settle();
        let editor = || {
            support::find_named_or_in_dialogs(window.upcast_ref(), "rules.editor")
                .filter(|sheet| sheet.is_mapped())
        };
        let sheet = editor().expect("the editor opens over the window");
        let dialog = sheet
            .root()
            .and_downcast::<gtk4::Window>()
            .expect("a window");

        press_escape(&dialog);

        assert!(editor().is_none(), "Escape closes the editor");
        assert!(
            wait_until(|| new.has_focus()),
            "the focus goes back to the button that opened it"
        );
        assert!(
            window.is_visible(),
            "the Escape was the editor's: the window stays"
        );
        assert!(seen.borrow().is_empty(), "nothing was saved");
        press_escape(&window);
        assert!(
            !window.is_visible(),
            "with the editor gone the next Escape closes the window"
        );
        window.destroy();
    });
}

/// The window's Escape with the editor open (the answer is `Closed`): the editor goes with its
/// draft, the tree is realized again, and the focus returns to the button that opened it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_escape_with_the_editor_open_closes_it_and_the_focus_returns() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let (window, seen, _model) = window_on("rules-page-escape", "rules");
        let new: gtk4::Button = support::named(window.upcast_ref(), &support::rules_node(&["new"]));
        new.grab_focus();
        new.emit_clicked();
        settle();
        let sheet = support::find_named_or_in_dialogs(window.upcast_ref(), "rules.editor")
            .filter(|sheet| sheet.is_mapped())
            .expect("the editor opens over the window");
        let dialog = sheet
            .root()
            .and_downcast::<gtk4::Window>()
            .expect("a window");

        press_escape(&dialog);

        assert!(
            support::find_named_or_in_dialogs(window.upcast_ref(), "rules.editor")
                .is_none_or(|sheet| !sheet.is_mapped()),
            "the editor closes"
        );
        assert!(
            wait_until(|| new.has_focus()),
            "the focus goes back to the button that opened it"
        );
        assert!(
            window.is_visible(),
            "the Escape was the editor's: the window stays"
        );
        assert!(seen.borrow().is_empty(), "nothing was saved");
        window.destroy();
    });
}
