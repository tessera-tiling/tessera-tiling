// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The libadwaita look obeys what the core declares and decides none of it: a
//! group is framed as `ResolvedNode::frame` says, a dialog takes the height `DialogHeight` names
//! and answers Escape by pressing the node `DialogBehavior::escape` names (it closes nothing
//! itself), and a toast the tree drops goes through `adw_toast_dismiss` on its own `AdwToast`.
//!
//! Needs a display and an input focus, never `:0`: `TESSERA_REQUIRE_ADWAITA=1
//! the all live session cargo test -p tessera-ui-adwaita --test obey_core`.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use crate::support::en_localizer;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use support::{find_named, press_keys, pump_for, settle, settle_until, wait_until_within};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::component::{GroupFrame, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, LayoutSpec, Rect, SizeRule, TranslationTable};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_adwaita::peers::AdwFactory;
use tessera_ui_adwaita::platform::loader::Adw;
use tessera_ui_adwaita::preferences::widgets::dialogs::AdwDialogHandle;
use tessera_ui_gtk_toolkit::preferences::LookFactory;
use tessera_ui_gtk_toolkit::preferences::NativeDialog;
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;
use tessera_ui_tables::adwaita::Libadwaita;

/// The loaded and initialized libadwaita, or `None` after announcing the test as UNRUN.
fn libadwaita(test: &str) -> Option<Adw> {
    if !support::test_env::require_profile(test, support::DISPLAY_PROFILES)
        || !support::libadwaita_or_unrun(test)
    {
        return None;
    }
    let _look = support::adwaita_look();
    Some(
        tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .expect("libadwaita look is available")
            .adw(),
    )
}

fn application() -> gtk4::Application {
    gtk4::Application::builder()
        .application_id("app.tesseratiling.Tessera.AdwObeyCoreTest")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build()
}

/// An `AdwWindow` that is on screen, as the Preferences window is, and a label in it for a
/// dialog to present over.
fn shown_window() -> (gtk4::Window, gtk4::Label) {
    let window: gtk4::Window = glib::Object::with_type(
        glib::Type::from_name("AdwWindow").expect("AdwWindow is registered"),
    )
    .downcast()
    .expect("an AdwWindow is a window");
    let anchor = gtk4::Label::new(Some("anchor"));
    window.set_property("content", &anchor);
    // A dialog is bounded by its window: the room must hold the least height of the form.
    window.set_default_size(1000, 900);
    window.present();
    settle();
    (window, anchor)
}

fn resolved(node: &TreeNode, parent: Option<&NodeId>) -> ResolvedNode {
    ResolvedNode::of(
        node,
        parent.cloned(),
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }),
        &en_localizer(),
        Rc::new(DrawnValues::DEFAULT),
    )
}

/// A group the core declares `frame` for, with two entry rows: whether the rows share one list
/// (a framed group draws them as the rows of its list) or each sits in a list of its own.
fn rows_share_a_list(adw: &Adw, frame: GroupFrame, axis: Axis) -> bool {
    let app = application();
    let mut factory = AdwFactory::new(adw.clone(), &app, Rc::new(en_localizer()), Rc::new(|_| {}))
        .expect("libadwaita initializes");
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let group = content.child("group");
    let entry = |key: &'static str| {
        TreeNode::new(group.child(key), NodeKind::Entry)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE))
    };
    let node = TreeNode::new(group.clone(), NodeKind::Group)
        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE));
    let mut declared = resolved(&node, Some(&content));
    // The tree declares the frame once; the look reads it and never works it out again.
    declared.frame = frame;
    declared.layout.axis = axis;
    let _group = factory.group(&declared);
    let (one, two) = (entry("one"), entry("two"));
    let _one = factory.entry(&resolved(&one, Some(&group)));
    let _two = factory.entry(&resolved(&two, Some(&group)));
    let list_of = |node: &TreeNode| {
        factory
            .native(&node.id)
            .and_then(|row| row.parent())
            .filter(|parent| parent.is::<gtk4::ListBox>())
            .expect("the row sits in a list")
    };
    list_of(&one) == list_of(&two)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_group_is_framed_as_the_core_declares() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("a_group_is_framed_as_the_core_declares") else {
            return;
        };

        assert!(
            rows_share_a_list(&adw, GroupFrame::Framed, Axis::Vertical),
            "the rows of a framed group are the rows of its list"
        );
        assert!(
            !rows_share_a_list(&adw, GroupFrame::Bare, Axis::Vertical),
            "a bare group lists nothing: each row sits in a list of its own"
        );
        assert!(
            !rows_share_a_list(&adw, GroupFrame::Framed, Axis::Horizontal),
            "a horizontal group places each row in its own list"
        );
    });
}

/// A sheet whose size the node declares, over a window that is on screen: the dialog, its
/// handle and the window, once the dialog is presented. `close` gives the node the button
/// Escape presses.
fn sheet_over_window(
    adw: &Adw,
    min_height: Option<Measure>,
    close: bool,
) -> (Rc<AdwDialogHandle>, gtk4::Widget, gtk4::Window) {
    let (window, anchor) = shown_window();
    let id = NodeId::root(Surface::Preferences)
        .child("window")
        .child("sheet");
    let mut node = TreeNode::new(id.clone(), NodeKind::Sheet).with_layout(LayoutSpec {
        size: SizeRule::Metric(Measure::FormDialogWidth),
        min_height,
        ..LayoutSpec::of(NodeKind::Sheet)
    });
    if close {
        node = node.with_child(TreeNode::new(id.child("close"), NodeKind::Button));
    }
    // A focusable form, as the real ones are: the keys reach the dialog through its focus.
    let content = gtk4::Button::with_label("form");
    let handle = AdwDialogHandle::new(adw, &node, "Sheet", "sheet", content.upcast_ref())
        .expect("a centred sheet is realizable");
    handle.present(anchor.upcast_ref());
    settle();
    content.grab_focus();
    settle();
    let dialog = find_named(window.upcast_ref(), SHEET_LAYER_NAME)
        .or_else(|| {
            let root = content.root()?;
            find_named(root.upcast_ref(), SHEET_LAYER_NAME)
        })
        .expect("the dialog is on screen");
    (handle, dialog, window)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_dialog_opens_at_the_height_the_core_declares() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("a_dialog_opens_at_the_height_the_core_declares") else {
            return;
        };

        let (least, dialog, _window) =
            sheet_over_window(&adw, Some(Measure::FormDialogMinHeight), true);
        assert_eq!(
            dialog.property::<i32>("content-height"),
            i32::try_from(Libadwaita.metric(Measure::FormDialogMinHeight)).expect("fits"),
            "a least height goes through the table of the look"
        );
        assert_eq!(
            dialog.property::<i32>("content-width"),
            i32::try_from(Libadwaita.metric(Measure::FormDialogWidth)).expect("fits"),
        );
        least.close();
        settle_until("the dialog closes", || !least.is_open());

        let (content, dialog, _window) = sheet_over_window(&adw, None, true);
        // libadwaita measures the content it is given and keeps no -1 to read back: what the
        // core leaves open is anything but the least height the other node names.
        assert!(
            dialog.property::<i32>("content-height")
                < i32::try_from(Libadwaita.metric(Measure::FormDialogMinHeight)).expect("fits"),
            "a content height imposes no least height"
        );
        content.close();
        settle_until("the dialog closes", || !content.is_open());
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_answers_the_node_the_core_names_and_closes_nothing() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("escape_answers_the_node_the_core_names_and_closes_nothing")
        else {
            return;
        };

        let (handle, _dialog, window) = sheet_over_window(&adw, None, true);
        let answered = Rc::new(std::cell::Cell::new(0_usize));
        handle.connect_closed(Rc::new({
            let answered = Rc::clone(&answered);
            move || answered.set(answered.get() + 1)
        }));

        press_keys(&window, &["Escape"]);
        // A dialog that closed itself would report it once its closing animation ends.
        pump_for(Duration::from_millis(600));

        assert_eq!(answered.get(), 1, "the page heard the Escape once");
        assert!(
            handle.is_open(),
            "the dialog stays open until the core answers the press"
        );
        handle.close();
        settle_until("the dialog closes", || !handle.is_open());
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_does_nothing_when_the_core_names_no_node() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("escape_does_nothing_when_the_core_names_no_node") else {
            return;
        };

        let (handle, _dialog, window) = sheet_over_window(&adw, None, false);
        let answered = Rc::new(std::cell::Cell::new(0_usize));
        handle.connect_closed(Rc::new({
            let answered = Rc::clone(&answered);
            move || answered.set(answered.get() + 1)
        }));

        press_keys(&window, &["Escape"]);
        pump_for(Duration::from_millis(600));

        assert_eq!(
            answered.get(),
            0,
            "no node to press: the page heard nothing"
        );
        assert!(handle.is_open(), "the look closes nothing on its own");
        handle.close();
        settle_until("the dialog closes", || !handle.is_open());
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_question_presses_the_cancel_the_core_names_on_escape() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("a_question_presses_the_cancel_the_core_names_on_escape") else {
            return;
        };
        let app = application();
        let pressed = Rc::new(RefCell::new(Vec::<(NodeId, Edit)>::new()));
        let sink: tessera_ui::toolkit::event::EventSink = Rc::new({
            let pressed = Rc::clone(&pressed);
            move |event| {
                if let UiEvent::Control { node, input } = event {
                    pressed.borrow_mut().push((node, input));
                }
            }
        });
        let factory = AdwFactory::new(adw, &app, Rc::new(en_localizer()), sink)
            .expect("libadwaita initializes");
        let mut realizer = Realizer::new(factory);
        let question = NodeId::root(Surface::Preferences).child("question");
        let tree = Tree::new(
            TreeNode::new(question.clone(), NodeKind::Question)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE))
                .with_child(TreeNode::new(question.child("cancel"), NodeKind::Button))
                .with_child(TreeNode::new(question.child("confirm"), NodeKind::Button)),
        )
        .expect("the ids are unique and nested");
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &en_localizer(),
                Placement::Containers,
            )
            .expect("a question realizes with container placement");
        let (window, anchor) = shown_window();
        let alert = realizer
            .factory()
            .dialog(&question)
            .expect("a question has the alert of the look");
        alert.present(anchor.upcast_ref());
        settle();
        // The question opens on its cancel button, as the question flow focuses it.
        realizer
            .factory()
            .native(&question.child("cancel"))
            .expect("the cancel button of the question")
            .grab_focus();
        settle();

        press_keys(&window, &["Escape"]);

        assert_eq!(
            *pressed.borrow(),
            [(question.child("cancel"), Edit::Press)],
            "Escape presses the button the core names, once"
        );
        assert!(alert.is_open(), "the core closes the alert, not the look");
        alert.close();
        settle_until("the alert closes", || !alert.is_open());
    });
}

/// The question of GNOME opens with its text and both buttons inside its alert. The content of
/// an alert is a guest of the dialog until the dialog presents it: a walker that takes the
/// floating reference of the wrapper holding it drops that wrapper, the question opens empty and
/// its Cancel is nowhere to press. No GTK and no Adwaita says CRITICAL while the question opens.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_question_shows_its_text_and_both_buttons_inside_the_alert_and_no_critical_while_it_opens() {
    static CRITICALS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    glib::log_set_writer_func(|level, fields| {
        if matches!(level, glib::LogLevel::Critical | glib::LogLevel::Error) {
            let said = fields
                .iter()
                .find(|field| field.key() == "MESSAGE")
                .and_then(glib::LogField::value_str)
                .unwrap_or("a critical with no message")
                .to_owned();
            CRITICALS
                .lock()
                .expect("the record of criticals")
                .push(said);
        }
        glib::LogWriterOutput::Unhandled
    });
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita(
            "a_question_shows_its_text_and_both_buttons_inside_the_alert_and_no_critical_while_it_opens",
        ) else {
            return;
        };
        let app = application();
        let factory = AdwFactory::new(adw, &app, Rc::new(en_localizer()), Rc::new(|_| {}))
            .expect("libadwaita initializes");
        let mut realizer = Realizer::new(factory);
        let question = NodeId::root(Surface::Preferences).child("question");
        let tree = Tree::new(
            TreeNode::new(question.clone(), NodeKind::Question)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE))
                .with_child(TreeNode::new(question.child("cancel"), NodeKind::Button))
                .with_child(TreeNode::new(question.child("confirm"), NodeKind::Button)),
        )
        .expect("the ids are unique and nested");
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &en_localizer(),
                Placement::Containers,
            )
            .expect("a question realizes with container placement");
        let (_host, anchor) = shown_window();
        let alert = realizer
            .factory()
            .dialog(&question)
            .expect("a question has the alert of the look");
        alert.present(anchor.upcast_ref());
        settle();

        let alert_type = glib::types::Type::from_name("AdwAlertDialog")
            .expect("libadwaita registers its alert dialog");
        let cancel = realizer
            .factory()
            .native(&question.child("cancel"))
            .expect("the cancel button of the question");
        let confirm = realizer
            .factory()
            .native(&question.child("confirm"))
            .expect("the confirm button of the question");
        let alert_widget = cancel
            .ancestor(alert_type)
            .expect("the cancel button of the question is inside its alert");
        assert!(
            confirm.ancestor(alert_type).is_some(),
            "the confirm button of the question is inside its alert"
        );
        let text = realizer
            .factory()
            .native(&question)
            .expect("the window of the question")
            .property::<Option<String>>("title")
            .unwrap_or_default();
        assert!(!text.is_empty(), "the question carries its text");
        assert_eq!(
            alert_widget.property::<String>("heading"),
            text,
            "the alert shows the text of the question"
        );
        let criticals = CRITICALS.lock().expect("the record of criticals");
        assert!(
            criticals.is_empty(),
            "no GTK or Adwaita says CRITICAL while the question opens: {criticals:?}"
        );
    });
}

/// A window holds no reference on its default widget: the window of a question names the button
/// the core makes its default, which the alert of the look holds, and lets go of it when the
/// button goes, or disposing the window touches the freed button.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_of_a_question_lets_go_of_its_default_when_the_button_goes() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) =
            libadwaita("the_window_of_a_question_lets_go_of_its_default_when_the_button_goes")
        else {
            return;
        };
        let app = application();
        let factory = AdwFactory::new(adw, &app, Rc::new(en_localizer()), Rc::new(|_| {}))
            .expect("libadwaita initializes");
        let mut realizer = Realizer::new(factory);
        let question = NodeId::root(Surface::Preferences).child("question");
        let tree = Tree::new(
            TreeNode::new(question.clone(), NodeKind::Question)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE))
                .with_child(TreeNode::new(question.child("cancel"), NodeKind::Button))
                .with_child(TreeNode::new(question.child("confirm"), NodeKind::Button)),
        )
        .expect("the ids are unique and nested");
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &en_localizer(),
                Placement::Containers,
            )
            .expect("a question realizes with container placement");
        let window = realizer
            .factory()
            .native(&question)
            .and_then(|widget| widget.downcast::<gtk4::Window>().ok())
            .expect("the question has its window");
        let built = realizer
            .factory()
            .control_of(&question.child("cancel"))
            .expect("the cancel button is built");
        assert_eq!(
            window.default_widget().as_ref(),
            Some(&built),
            "the window names the cancel button the core makes its default"
        );
        let cancel = built.downgrade();
        drop(built);

        drop(realizer);
        settle();
        assert!(cancel.upgrade().is_none(), "the cancel button is gone");
        // A critical on the freed default aborts the test instead of passing unseen; the mask is
        // process-wide, so the other tests of the process get theirs back.
        let fatal = glib::log_set_fatal_mask(Some("Gtk"), glib::LogLevels::LEVEL_CRITICAL);
        assert_eq!(
            window.default_widget(),
            None,
            "the window lets go of its default"
        );
        window.destroy();
        drop(window);
        settle();
        glib::log_set_fatal_mask(Some("Gtk"), fatal);
    });
}

/// The labels that say `text` and sit inside an `AdwToast` of `window`.
fn toasts_saying(window: &gtk4::Window, text: &str) -> usize {
    let mut found = 0;
    support::walk(window.upcast_ref(), &mut |widget| {
        let Some(label) = widget.downcast_ref::<gtk4::Label>() else {
            return;
        };
        let in_toast = std::iter::successors(widget.parent(), |parent| parent.parent())
            .any(|parent| parent.type_().name() == "AdwToastWidget");
        if label.text() == text && label.is_mapped() && in_toast {
            found += 1;
        }
    });
    found
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_toast_the_tree_drops_is_dismissed_through_its_own_handle() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("a_toast_the_tree_drops_is_dismissed_through_its_own_handle")
        else {
            return;
        };
        let app = application();
        let factory = AdwFactory::new(adw, &app, Rc::new(en_localizer()), Rc::new(|_| {}))
            .expect("libadwaita initializes");
        let mut realizer = Realizer::new(factory);
        let window = NodeId::root(Surface::Preferences).child("window");
        let toast = |key: &'static str, text: tessera_i18n::Message| {
            TreeNode::new(window.child(key), NodeKind::Toast)
                .with_text(TextRef::new(text))
                .with_live(tessera_ui::toolkit::component::Live::Polite)
        };
        let tree = |nodes: Vec<TreeNode>| {
            Tree::new(TreeNode::new(window.clone(), NodeKind::Window).with_children(nodes))
                .expect("the ids are unique and nested")
        };
        let realize = |realizer: &mut Realizer<AdwFactory>, tree: &Tree| {
            realizer
                .realize(
                    tree,
                    &DrawnValues::DEFAULT,
                    &en_localizer(),
                    Placement::Containers,
                )
                .expect("a toast tree realizes with container placement");
        };
        let english = en_localizer();
        let (first, second) = (
            english.text("ui-preferences-title"),
            english.text("ui-label-language"),
        );
        assert_ne!(first, second, "the two toasts say different things");

        realize(
            &mut realizer,
            &tree(vec![
                toast("first", tessera_i18n::ids::UI_PREFERENCES_TITLE),
                toast("second", tessera_i18n::ids::UI_LABEL_LANGUAGE),
            ]),
        );
        let window_widget: gtk4::Window = realizer
            .factory()
            .native(&window)
            .and_then(|widget| widget.downcast().ok())
            .expect("the window of the tree");
        window_widget.present();
        assert!(
            wait_until_within(Duration::from_secs(5), || toasts_saying(
                &window_widget,
                &first
            ) > 0),
            "the first toast is on screen"
        );
        assert_eq!(
            toasts_saying(&window_widget, &second),
            0,
            "the second waits behind the first in the queue of the overlay"
        );

        // The tree drops the queued toast: the toast on screen is not the one that goes.
        realize(
            &mut realizer,
            &tree(vec![toast(
                "first",
                tessera_i18n::ids::UI_PREFERENCES_TITLE,
            )]),
        );
        pump_for(Duration::from_secs(1));

        assert_eq!(
            toasts_saying(&window_widget, &first),
            1,
            "the toast on screen stays: only the dropped one was dismissed"
        );
        assert_eq!(
            toasts_saying(&window_widget, &second),
            0,
            "the dropped toast never shows"
        );

        // Keep the key and title. A change of level alone must restyle the
        // visible toast without presenting it (and speaking it) a second time.
        let pill = window_widget
            .child()
            .expect("toast overlay")
            .last_child()
            .expect("visible toast");
        assert_eq!(pill.type_().name(), "AdwToastWidget");
        use tessera_ui::toolkit::component::Level;
        for level in [Level::Info, Level::Failure, Level::Info] {
            realize(
                &mut realizer,
                &tree(vec![
                    toast("first", tessera_i18n::ids::UI_PREFERENCES_TITLE).with_level(level),
                ]),
            );
            settle();
            assert!(pill.is_mapped());
            assert_eq!(
                pill.has_css_class("tessera-failure"),
                level == Level::Failure
            );
        }

        realize(
            &mut realizer,
            &tree(vec![
                toast("failure", tessera_i18n::ids::UI_LABEL_LANGUAGE).with_level(Level::Failure),
            ]),
        );
        assert!(wait_until_within(Duration::from_secs(5), || {
            toasts_saying(&window_widget, &second) == 1
                && window_widget
                    .child()
                    .and_then(|overlay| overlay.last_child())
                    .is_some_and(|current| current.has_css_class("tessera-failure"))
        }));
    });
}

/// The help of a radio stands past the round control, by the inset the core declares: the
/// libadwaita look keeps the margin and does not reset it with the holders of a row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_help_of_a_radio_keeps_the_inset_the_core_declares() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("the_help_of_a_radio_keeps_the_inset_the_core_declares") else {
            return;
        };
        let app = application();
        let factory = AdwFactory::new(adw, &app, Rc::new(en_localizer()), Rc::new(|_| {}))
            .expect("libadwaita initializes");
        let mut realizer = Realizer::new(factory);
        let group = NodeId::root(Surface::Preferences).child("group");
        let help = group.child("help");
        let radio_id = group.child("radio");
        let radio = TreeNode::new(radio_id.clone(), NodeKind::Radio)
            .with_text(TextRef::verbatim("Option"))
            .with_described_by([help.clone()]);
        let note = TreeNode::new(help.clone(), NodeKind::Note).with_text(TextRef::verbatim("Help"));
        let tree = Tree::new(
            TreeNode::new(group, NodeKind::Group)
                .with_child(radio)
                .with_child(note),
        )
        .expect("the ids are unique and nested");
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &en_localizer(),
                Placement::Containers,
            )
            .expect("the option realizes");
        settle();
        let widget = realizer.factory().native(&help).expect("the help line");
        let inset = i32::try_from(Libadwaita.metric(Measure::RadioTitleInset)).unwrap();
        assert_eq!(widget.margin_start(), inset);
        let radio = realizer.factory().native(&radio_id).expect("the radio");
        assert_eq!(radio.margin_start(), 0, "the radio itself is not inset");
    });
}
