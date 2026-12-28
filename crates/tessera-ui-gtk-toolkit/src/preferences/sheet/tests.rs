// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::Cell;

use super::*;
use crate::preferences::test_support::display_available;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;

/// These tests assert on a real window: without a display they fail instead of passing
/// silently; run them through the `x11` live session.
fn require_display(test: &str) {
    assert!(
        display_available(test),
        "{test} needs a display: run it through the x11 live session"
    );
}

/// A shown window with a titlebar, as the plain look builds one.
fn window() -> gtk4::Window {
    let window = gtk4::Window::new();
    window.set_titlebar(Some(&gtk4::HeaderBar::new()));
    window.set_child(Some(&gtk4::Label::new(None)));
    window.present();
    window
}

fn node() -> TreeNode {
    tessera_ui::preferences::pages::dialogs::sheet(
        &tessera_ui::preferences::pages::dialogs::window_id(),
        "test",
        tessera_ui::toolkit::component::TextRef::new(tessera_i18n::ids::UI_BUTTON_CLOSE),
        [],
    )
}

fn sheet() -> Rc<Sheet> {
    Sheet::new(&PlainDialogs, &node(), "Title", "test.sheet")
}

/// The sheet of the plain look is a modal window of its own over the window: the window
/// (titlebar included) is held by the toolkit's modal, and the window gets it back on close.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_plain_sheet_is_a_modal_window_over_the_window() {
    require_display("an_open_plain_sheet_is_a_modal_window_over_the_window");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = window();
        let sheet = sheet();
        sheet.present(&window);
        assert!(sheet.is_open());
        let dialog = open_layer(&window)
            .and_downcast::<gtk4::Window>()
            .expect("the plain look's dialog is a window");
        assert!(dialog.is_modal());
        assert_eq!(dialog.transient_for().as_ref(), Some(&window));
        sheet.close();
        assert!(!sheet.is_open());
        assert!(open_layer(&window).is_none());
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reused_sheet_keeps_its_content_after_closing() {
    require_display("a_reused_sheet_keeps_its_content_after_closing");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = window();
        let sheet = sheet();
        let label = gtk4::Label::new(Some("retained content"));
        sheet.set_child(&label);
        sheet.present(&window);
        sheet.close();
        sheet.present(&window);
        assert!(
            label.is_mapped(),
            "the original content is visible after reopening"
        );
        sheet.close();
        window.destroy();
    });
}

/// The core declares the sheet fixed in size and answers Escape: the plain dialog tells the
/// page the user asked to close (the page presses the button the core names) and stays open
/// until the core closes it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_asks_the_page_to_close_and_leaves_the_closing_to_the_core() {
    require_display("escape_asks_the_page_to_close_and_leaves_the_closing_to_the_core");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = window();
        let sheet = sheet();
        let asked = Rc::new(Cell::new(0));
        sheet.connect_closed({
            let asked = Rc::clone(&asked);
            move || asked.set(asked.get() + 1)
        });
        sheet.present(&window);
        let dialog = open_layer(&window)
            .and_downcast::<gtk4::Window>()
            .expect("the plain look's dialog is a window");
        assert!(!dialog.is_resizable(), "the core declares it fixed in size");

        let controllers = dialog.observe_controllers();
        for at in 0..controllers.n_items() {
            if let Some(key) = controllers
                .item(at)
                .and_then(|item| item.downcast::<gtk4::EventControllerKey>().ok())
            {
                key.emit_by_name::<bool>(
                    "key-pressed",
                    &[
                        &gtk4::gdk::Key::Escape,
                        &0_u32,
                        &gtk4::gdk::ModifierType::empty(),
                    ],
                );
            }
        }

        assert_eq!(asked.get(), 1, "Escape asks the page to close once");
        assert!(sheet.is_open(), "the dialog closes when the core says so");
        sheet.close();
        window.destroy();
    });
}

/// A look's dialog that only counts what the sheet asks of it.
#[derive(Default)]
struct FakeDialog {
    closes: Cell<u32>,
    presents: Cell<u32>,
}

impl NativeDialog<gtk4::Widget> for FakeDialog {
    fn set_title(&self, _title: &str) {}
    fn set_default_widget(&self, _widget: &gtk4::Widget) {}
    fn present(&self, _anchor: &gtk4::Widget) {
        self.presents.set(self.presents.get() + 1);
    }
    fn close(&self) {
        self.closes.set(self.closes.get() + 1);
    }
    fn is_open(&self) -> bool {
        self.presents.get() > self.closes.get()
    }
    fn connect_closed(&self, _closed: Rc<dyn Fn()>) {}
    fn pin_footer(&self, _footer: &gtk4::Widget) {}
}

struct FakeHost(Rc<FakeDialog>);

impl DialogHost for FakeHost {
    fn dialog(
        &self,
        _node: &TreeNode,
        _title: &str,
        _name: &str,
        _body: &gtk4::Widget,
    ) -> Rc<dyn NativeDialog<gtk4::Widget>> {
        self.0.clone()
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_sheet_closes_through_its_host() {
    require_display("a_sheet_closes_through_its_host");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = window();
        let dialog = Rc::new(FakeDialog::default());
        let sheet = Sheet::new(
            &FakeHost(Rc::clone(&dialog)),
            &node(),
            "Title",
            "test.sheet",
        );
        sheet.present(&window);
        assert!(sheet.is_open(), "the host shows the sheet");
        assert!(open_layer(&window).is_none(), "nothing of the toolkit");
        sheet.close();
        assert_eq!(dialog.closes.get(), 1, "the host closed the sheet once");
        assert!(!sheet.is_open());
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hiding_the_window_closes_the_sheet_once() {
    require_display("hiding_the_window_closes_the_sheet_once");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = window();
        let sheet = sheet();
        let closed = Rc::new(Cell::new(0));
        sheet.connect_closed({
            let closed = Rc::clone(&closed);
            move || closed.set(closed.get() + 1)
        });
        sheet.present(&window);

        window.set_visible(false);

        assert_eq!(closed.get(), 1, "the sheet answered its close");
        assert!(!sheet.is_open());
        window.destroy();
    });
}

/// A plain sheet is a window of its own: destroying the window it was shown over takes it
/// away too, so a rebuilt window leaves no hidden dialog behind.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn destroying_the_window_destroys_its_plain_sheet() {
    require_display("destroying_the_window_destroys_its_plain_sheet");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = window();
        let sheet = sheet();
        sheet.present(&window);
        let dialog = open_layer(&window).expect("the sheet is open");

        window.destroy();
        drop(window);
        let context = gtk4::glib::MainContext::default();
        while context.iteration(false) {}

        assert!(
            !gtk4::Window::list_toplevels().contains(&dialog),
            "the sheet goes with the window it was shown over"
        );
    });
}

fn declared_width() -> i32 {
    let width = tessera_ui::toolkit::layout::dialog_size(&node().layout, &GnomeHig).width;
    assert!(width > 0, "the core declares a width for the sheet");
    i32::try_from(width).expect("a width in range")
}

/// An owner on no monitor limits nothing: the sheet opens at the size the core declares,
/// and the library names no area of its own for it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_sheet_over_an_owner_on_no_monitor_opens_at_the_declared_size() {
    require_display("a_sheet_over_an_owner_on_no_monitor_opens_at_the_declared_size");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        // Never shown: no surface, so no monitor holds it.
        let owner = gtk4::Window::new();
        assert_eq!(
            visible_area(&owner),
            None,
            "an owner with no monitor has no area"
        );
        let sheet = sheet();
        sheet.present(&owner);
        let dialog = open_layer(&owner)
            .and_downcast::<gtk4::Window>()
            .expect("the plain look's dialog is a window");
        assert_eq!(dialog.default_width(), declared_width());
        sheet.close();
        owner.destroy();
    });
}

/// A long wrapped form does not increase the dialog's natural width past the work-area cap.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_sheet_caps_its_natural_width_to_the_area_it_is_given() {
    require_display("a_sheet_caps_its_natural_width_to_the_area_it_is_given");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let text = gtk4::Label::new(Some(&"A wrapped setting description. ".repeat(256)));
        text.set_wrap(true);
        text.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        text.set_size_request(640, 900);
        body.append(&text);
        let footer = gtk4::Button::with_label("Save");
        body.append(&footer);
        let dialog = PlainDialog::new(&node(), "Title", "test.sheet", body.upcast_ref())
            .expect("sheet node builds a plain dialog");
        dialog.pin_footer(footer.upcast_ref());
        dialog
            .window
            .as_ref()
            .expect("a plain dialog has a window")
            .child()
            .and_then(|column| column.first_child())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("the form lives in a scrolled window")
            .set_propagate_natural_height(true);
        let room = 320;
        dialog.fit(Some(Size {
            width: room,
            height: 360,
        }));
        let natural_width = dialog
            .window
            .as_ref()
            .expect("a plain dialog has a window")
            .child()
            .expect("the window holds its form")
            .measure(gtk4::Orientation::Horizontal, -1)
            .1;
        let natural_height = dialog
            .window
            .as_ref()
            .expect("a plain dialog has a window")
            .child()
            .expect("form")
            .measure(gtk4::Orientation::Vertical, room as i32)
            .1;
        assert!(
            natural_height <= 360,
            "the form stays within the 360px height cap; got {natural_height}px"
        );
        assert!(
            natural_width <= room as i32,
            "the form's natural width ({natural_width}px) stays within the {room}px cap"
        );
        assert_eq!(footer.parent().as_ref(), Some(dialog.foot.upcast_ref()));
        dialog
            .window
            .as_ref()
            .expect("a plain dialog has a window")
            .destroy();
    });
}

/// A form taller than the declared least height does not grow the window: the window keeps
/// that height and the taller form scrolls (`DialogHeight::Least`).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_tall_form_scrolls_instead_of_growing_the_declared_height() {
    require_display("a_tall_form_scrolls_instead_of_growing_the_declared_height");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let id = tessera_ui::preferences::pages::dialogs::window_id();
        let node = TreeNode::new(
            id.child("dialog"),
            tessera_ui::toolkit::component::NodeKind::Dialog,
        )
        .with_layout(LayoutSpec {
            size: tessera_ui::toolkit::layout::SizeRule::Metric(Measure::FormDialogWidth),
            min_height: Some(Measure::FormDialogMinHeight),
            ..LayoutSpec::of(tessera_ui::toolkit::component::NodeKind::Dialog)
        });
        // A form taller than the least height: the window keeps the least height and scrolls.
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        body.set_size_request(-1, 2_000);
        let dialog = PlainDialog::new(&node, "Title", "test.tall", body.upcast_ref())
            .expect("a dialog node builds a plain dialog");
        let scrolled = dialog
            .window
            .as_ref()
            .expect("a plain dialog has a window")
            .child()
            .expect("the window holds the form");
        let natural = scrolled.measure(gtk4::Orientation::Vertical, -1).1;
        assert_eq!(
            natural,
            i32::try_from(GnomeHig.metric(Measure::FormDialogMinHeight)).expect("fits"),
            "the dialog keeps the least height the core declares and scrolls the taller form"
        );
        dialog
            .window
            .as_ref()
            .expect("a plain dialog has a window")
            .destroy();
    });
}

/// The footer of a form taller than the window leaves the scrolled form for the line under it,
/// so its buttons stay in view.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_pinned_footer_leaves_the_scrolled_form() {
    require_display("a_pinned_footer_leaves_the_scrolled_form");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let id = tessera_ui::preferences::pages::dialogs::window_id();
        let node = TreeNode::new(
            id.child("dialog"),
            tessera_ui::toolkit::component::NodeKind::Dialog,
        )
        .with_layout(LayoutSpec::of(
            tessera_ui::toolkit::component::NodeKind::Dialog,
        ));
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        body.append(&footer);
        let dialog = PlainDialog::new(&node, "Title", "test.footer", body.upcast_ref())
            .expect("a dialog node builds a plain dialog");
        dialog.pin_footer(footer.upcast_ref());
        assert_eq!(footer.parent().as_ref(), Some(dialog.foot.upcast_ref()));
        assert!(body.first_child().is_none(), "the form no longer holds it");
        dialog
            .window
            .as_ref()
            .expect("a plain dialog has a window")
            .destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_non_dialog_node_does_not_panic_and_stays_closed() {
    require_display("a_non_dialog_node_does_not_panic_and_stays_closed");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = window();
        let non_dialog = TreeNode::new(
            tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Preferences)
                .child("not-a-dialog"),
            tessera_ui::toolkit::component::NodeKind::Button,
        );
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        assert!(PlainDialog::new(&non_dialog, "Title", "test.other", body.upcast_ref()).is_none());
        let sheet = Sheet::new(&PlainDialogs, &non_dialog, "Title", "test.other");
        sheet.present(&window);
        assert!(!sheet.is_open());
        assert!(open_layer(&window).is_none());
        sheet.close();
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn closing_a_plain_sheet_returns_focus_to_the_opener() {
    require_display("closing_a_plain_sheet_returns_focus_to_the_opener");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = gtk4::Window::new();
        let opener = gtk4::Button::with_label("Open");
        window.set_child(Some(&opener));
        window.present();
        crate::preferences::test_support::pump_until("window mapped", || window.is_mapped());
        opener.grab_focus();
        assert!(opener.is_focus());

        let sheet = sheet();
        sheet.present(&window);
        assert!(sheet.is_open());
        sheet.close();
        assert!(!sheet.is_open());
        assert!(
            opener.is_focus(),
            "closing the sheet returns focus to the control that opened it"
        );
        window.destroy();
    });
}

/// Removing an owner-hosted sheet unrealizes its form, and a form widget's handler may ask the
/// dialog whether it is open (a text field reports `changed` when it is unrealized): closing
/// answers it instead of aborting on a borrowed cell.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_handler_run_while_an_owner_sheet_closes_sees_it_closed() {
    require_display("a_handler_run_while_an_owner_sheet_closes_sees_it_closed");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = gtk4::Window::new();
        let surface = gtk4::Overlay::new();
        surface.set_widget_name(OWNER_SURFACE_NAME);
        let opener = gtk4::Button::with_label("Open");
        surface.set_child(Some(&opener));
        window.set_child(Some(&surface));
        window.present();
        crate::preferences::test_support::pump_until("window mapped", || window.is_mapped());

        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let dialog = PlainDialog::new_mode(&node(), "Title", "test.sheet", body.upcast_ref(), true)
            .expect("a dialog node");
        let seen = Rc::new(Cell::new(None));
        body.connect_unrealize({
            let (dialog, seen) = (Rc::downgrade(&dialog), Rc::clone(&seen));
            move |_| seen.set(dialog.upgrade().map(|dialog| dialog.is_open()))
        });
        dialog.present(opener.upcast_ref());
        assert!(dialog.is_open(), "the sheet opens in its owner");
        crate::preferences::test_support::pump_until("form realized", || body.is_realized());
        dialog.close();
        assert_eq!(
            seen.get(),
            Some(false),
            "the handler ran and saw the sheet closed"
        );
        assert!(!dialog.is_open());
        window.destroy();
    });
}

/// A handler run while an owner-hosted sheet closes may ask for the sheet again (the page follows
/// the core, which still holds the editor open until the close reaches it): the sheet finishes
/// closing and gives the owner its input back instead of opening a second time inside the close.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_handler_that_presents_while_an_owner_sheet_closes_leaves_it_closed() {
    require_display("a_handler_that_presents_while_an_owner_sheet_closes_leaves_it_closed");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = gtk4::Window::new();
        let surface = gtk4::Overlay::new();
        surface.set_widget_name(OWNER_SURFACE_NAME);
        let opener = gtk4::Button::with_label("Open");
        surface.set_child(Some(&opener));
        window.set_child(Some(&surface));
        window.present();
        crate::preferences::test_support::pump_until("window mapped", || window.is_mapped());

        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let dialog = PlainDialog::new_mode(&node(), "Title", "test.sheet", body.upcast_ref(), true)
            .expect("a dialog node");
        body.connect_unrealize({
            let (dialog, opener) = (Rc::downgrade(&dialog), opener.clone());
            move |_| {
                if let Some(dialog) = dialog.upgrade() {
                    dialog.present(opener.upcast_ref());
                }
            }
        });
        dialog.present(opener.upcast_ref());
        crate::preferences::test_support::pump_until("form realized", || body.is_realized());
        dialog.close();
        assert!(!dialog.is_open(), "the sheet stays closed");
        assert!(
            dialog
                .owner_layer
                .as_ref()
                .is_some_and(|layer| layer.parent().is_none()),
            "the sheet layer is out of its owner"
        );
        assert!(opener.is_sensitive(), "the owner input is restored");
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_owner_sheet_keeps_only_the_late_card_title_and_surface() {
    require_display("an_owner_sheet_keeps_only_the_late_card_title_and_surface");
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let dialog = PlainDialog::new_mode(&node(), "", "test.sheet", body.upcast_ref(), true)
            .expect("owner sheet");
        let card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let title = gtk4::Label::new(Some("New profile"));
        let close = gtk4::Button::new();
        card.append(&title);
        card.append(&close);
        dialog.set_title("New profile");
        body.append(&card);
        assert!(dialog.owner_title.is_none());
        assert!(!dialog.column.has_css_class("background"));
        assert!(title.is_visible() && close.is_visible());
    });
}
