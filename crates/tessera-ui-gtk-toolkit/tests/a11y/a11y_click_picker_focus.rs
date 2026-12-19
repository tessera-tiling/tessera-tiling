// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Click a window" button of the rule editor, realized from the core's tree: while its pick
//! waits the focus is never nowhere (GTK drops the focus of a widget that becomes insensitive,
//! and the reader then starts over at the top of the window: WCAG 2.4.3, 2.4.7), and ending the
//! pick takes no focus the reader moved elsewhere in the meantime.
//!
//! The editor is a modal dialog over the preferences window, so these need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test a11y a11y_click_picker_focus::`.

use crate::support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::support::{find_widget, wait_until};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{ClickPickOutcome, OpenWindowRow, PreferencesModel, WindowPicker};

/// The callback a started pick waits with.
type Done = Box<dyn FnOnce(ClickPickOutcome)>;

/// A picker the test ends by hand: it keeps the callback of the pick.
#[derive(Default)]
struct ScriptedPicker {
    begun: Cell<usize>,
    refuse: Cell<bool>,
    waiting: RefCell<Option<Done>>,
}

impl WindowPicker for ScriptedPicker {
    fn begin(&self, done: Done) -> Result<(), tessera_ui::PickStartError> {
        self.begun.set(self.begun.get() + 1);
        *self.waiting.borrow_mut() = Some(done);
        if self.refuse.get() {
            return Err(tessera_ui::PickStartError::Failed("refused".to_owned()));
        }
        Ok(())
    }

    fn cancel(&self) {}
}

impl ScriptedPicker {
    fn finish(&self, outcome: ClickPickOutcome) {
        let done = self.waiting.borrow_mut().take().expect("a pick is waiting");
        done(outcome);
        support::settle();
    }
}

fn english(id: &str) -> String {
    Localizer::with_locale("en").text(id)
}

/// The button of a window whose label is the English text of `id`.
fn button_of(editor: &gtk4::Widget, id: &str) -> Option<gtk4::Button> {
    let text = english(id);
    // The footer sits under the scrolled form: the search runs over the whole dialog.
    let root = editor
        .root()
        .map_or_else(|| editor.clone(), |root| root.upcast());
    find_widget(&root, &|widget| {
        widget
            .downcast_ref::<gtk4::Button>()
            .is_some_and(|button| support::button_label(button).as_deref() == Some(text.as_str()))
    })
    .and_downcast()
}

/// Presents the preferences window on the Rules page with `picker` on offer, and opens the editor
/// on a new rule. Gives the window, the editor sheet and its pick button.
fn open_editor(
    id: &str,
    picker: &Rc<ScriptedPicker>,
) -> (gtk4::ApplicationWindow, gtk4::Widget, gtk4::Button) {
    gtk4::init().expect("GTK display");
    let app = support::application(format!(
        "app.tesseratiling.test.a11y_click_picker_focus.{id}"
    ));
    let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
        &app,
        &tessera_ui_gtk_toolkit::preferences::PlainLook,
        &tessera_ui_gtk_toolkit::PreferencesServices::new(
            Rc::new(|| PreferencesModel::new(&Localizer::with_locale("en"))),
            Rc::new(|_| Ok(())),
        )
        .with_click_picker(Rc::clone(picker) as Rc<dyn WindowPicker>),
    );
    window.present();
    let root = window.upcast_ref::<gtk4::Widget>();
    support::section_stack(root).set_visible_child_name("rules");
    assert!(
        wait_until(|| window.is_active() && root.is_mapped()),
        "the rules section is on screen"
    );
    support::named::<gtk4::Button>(root, &support::rules_node(&["new"])).emit_clicked();
    support::settle();
    let editor = support::find_named_or_in_dialogs(root, "rules.editor")
        .filter(|sheet| sheet.is_mapped())
        .expect("the editor opens as a dialog over the window");
    let pick = button_of(&editor, "ui-button-pick-by-click")
        .expect("the editor offers the pick by click while the session can pick");
    (window, editor, pick)
}

fn mousepad() -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: "Mousepad".into(),
        instance: "mousepad".into(),
        title: Some("notes.txt".into()),
        placement: None,
        workspace: None,
    }
}

/// The focus of the window that holds `widget`.
fn focus_of(widget: &impl IsA<gtk4::Widget>) -> Option<gtk4::Widget> {
    widget.root().and_then(|root| root.focus())
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_waiting_pick_leaves_the_button_on_and_the_focus_on_it() {
    gtk4::test_synced(|| {
        let picker = Rc::new(ScriptedPicker::default());
        let (window, editor, pick) = open_editor("waiting", &picker);

        pick.grab_focus();
        assert!(
            wait_until(|| pick.has_focus()),
            "the pick button takes focus"
        );
        pick.emit_clicked();
        support::settle();
        assert_eq!(picker.begun.get(), 1, "the click starts one pick");

        // The tree keeps the button on while the pick waits, so the focus never drops.
        assert!(
            pick.is_sensitive(),
            "the pick does not switch the button off"
        );
        assert_eq!(
            focus_of(&pick).as_ref(),
            Some(pick.upcast_ref()),
            "while the pick waits the focus is on the button, not nowhere"
        );

        picker.finish(ClickPickOutcome::Picked(Box::new(mousepad())));
        assert!(
            focus_of(&pick).is_some(),
            "ending the pick leaves the focus on a control of the editor"
        );
        let mut texts = Vec::new();
        support::texts_under(&editor, &mut texts);
        let entries: Vec<String> = support::widgets_under(&editor)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Entry>().ok())
            .map(|entry| entry.text().to_string())
            .collect();
        assert!(
            texts
                .iter()
                .chain(entries.iter())
                .any(|text| text.contains("Mousepad")),
            "the editor says which window was picked: {texts:?} entries={entries:?}"
        );
        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_pick_that_ends_while_the_reader_is_elsewhere_keeps_the_focus_there() {
    gtk4::test_synced(|| {
        let picker = Rc::new(ScriptedPicker::default());
        let (window, editor, pick) = open_editor("elsewhere", &picker);

        pick.emit_clicked();
        support::settle();
        // The editor is modal: the only place the reader can move the focus to is inside it.
        let cancel =
            button_of(&editor, "ui-rule-editor-cancel").expect("the editor has a Cancel button");
        cancel.grab_focus();
        assert!(
            wait_until(|| cancel.has_focus()),
            "the reader moves the focus to another control"
        );

        picker.finish(ClickPickOutcome::Cancelled);
        assert_eq!(
            focus_of(&pick).as_ref(),
            Some(cancel.upcast_ref()),
            "a pick that ends takes no focus from the control the reader moved to"
        );
        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_pick_leaves_the_focus_on_the_button() {
    gtk4::test_synced(|| {
        let picker = Rc::new(ScriptedPicker::default());
        picker.refuse.set(true);
        let (window, _editor, pick) = open_editor("refused", &picker);

        pick.grab_focus();
        assert!(
            wait_until(|| pick.has_focus()),
            "the pick button takes focus"
        );
        pick.emit_clicked();
        support::settle();

        assert_eq!(picker.begun.get(), 1, "the click asks for one pick");
        assert!(pick.is_sensitive(), "a refused pick leaves the button on");
        assert!(
            wait_until(|| pick.has_focus()),
            "no pick waits, so the focus stays on the button"
        );
        window.destroy();
    })
}
