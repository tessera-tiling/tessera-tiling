// SPDX-License-Identifier: GPL-3.0-or-later
//! One `closed` handler per `AdwDialog`: presenting the same dialog again must neither run a
//! close callback twice nor leave another handler on the dialog behind.
//!
//! the `x11` live session runs `env TESSERA_REQUIRE_ADWAITA=1 cargo test -p tessera-ui-adwaita
//! --test chrome dialog_closed_once`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use crate::support;
use crate::support::{
    adwaita_look, application, find_named, libadwaita_or_unrun, press_keys,
    require_adwaita_display, settle, settle_until, wait_until,
};
use gtk4::glib::{
    self, gobject_ffi,
    translate::{IntoGlib, ToGlibPtr},
};
use gtk4::prelude::*;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::dialogs::{
    DialogRequest, DialogResult, DialogsState, default_button,
};
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{LayoutSpec, SizeRule};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::realize::Placement;
use tessera_ui_adwaita::preferences::widgets::dialogs::AdwDialogHandle;
use tessera_ui_gtk_toolkit::preferences::NativeDialog;
use tessera_ui_gtk_toolkit::preferences::TreeRealizer;
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;

const CYCLES: usize = 5;

/// The handlers connected to `closed` on `dialog`; they are disconnected by the count.
fn closed_handlers(dialog: &gtk4::Widget) -> u32 {
    // SAFETY: `dialog` is a live GObject for the whole call, `closed` is looked up on its own
    // type, and the null closure, func and data match "any" for the match mask.
    unsafe {
        let id = gobject_ffi::g_signal_lookup(c"closed".as_ptr(), dialog.type_().into_glib());
        assert_ne!(id, 0, "closed signal");
        gobject_ffi::g_signal_handlers_disconnect_matched(
            ToGlibPtr::<*mut gtk4::ffi::GtkWidget>::to_glib_none(dialog)
                .0
                .cast(),
            gobject_ffi::G_SIGNAL_MATCH_ID,
            id,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    }
}

/// An `AdwDialog` presents over an `AdwWindow`, as the Preferences window is.
fn window_with_anchor() -> (gtk4::Window, gtk4::Label) {
    let window: gtk4::Window = glib::Object::with_type(
        glib::Type::from_name("AdwWindow").expect("AdwWindow is registered"),
    )
    .downcast()
    .expect("an AdwWindow is a window");
    let anchor = gtk4::Label::new(Some("anchor"));
    window.set_property("content", &anchor);
    window.present();
    settle();
    (window, anchor)
}

/// The node declares the size of the dialog, as the core's dialog nodes do.
fn form_node() -> TreeNode {
    TreeNode::new(
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("dialog"),
        NodeKind::Dialog,
    )
    .with_layout(LayoutSpec {
        size: SizeRule::Metric(Measure::FormDialogWidth),
        min_height: Some(Measure::FormDialogMinHeight),
        ..LayoutSpec::of(NodeKind::Dialog)
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_dialog_presented_again_closes_once_with_one_handler() {
    if !libadwaita_or_unrun("a_dialog_presented_again_closes_once_with_one_handler") {
        return;
    }
    crate::support::synced(|| {
        let _look = adwaita_look();
        let (window, anchor) = window_with_anchor();
        let content = gtk4::Label::new(Some("form"));
        let adw = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .expect("libadwaita look is available")
            .adw();
        let node = form_node();
        let handle = AdwDialogHandle::new(
            &adw,
            &node,
            "Rule",
            "rule-editor",
            content.upcast_ref::<gtk4::Widget>(),
        )
        .expect("a centred dialog is realizable");
        let closes = Rc::new(Cell::new(0_usize));
        let counter = Rc::clone(&closes);
        handle.connect_closed(Rc::new(move || counter.set(counter.get() + 1)));

        let mut dialog = None;
        for cycle in 1..=CYCLES {
            handle.present(anchor.upcast_ref());
            let found = find_named(window.upcast_ref(), SHEET_LAYER_NAME).or_else(|| {
                find_named(
                    content
                        .upcast_ref::<gtk4::Widget>()
                        .root()
                        .unwrap()
                        .upcast_ref(),
                    SHEET_LAYER_NAME,
                )
            });
            dialog = dialog.or(found);
            handle.close();
            settle_until("the dialog closes", || !handle.is_open());
            assert_eq!(closes.get(), cycle, "one close callback per close");
        }
        let dialog = dialog.expect("the dialog was found while open");
        assert_eq!(
            closed_handlers(&dialog),
            1,
            "one `closed` handler on the dialog"
        );
    });
}

/// A form and an alert opened again have the keyboard as they had the first time: Escape reaches
/// them. Nothing here moves the focus into the dialog, as the page does for a question.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_reaches_every_dialog_that_is_opened_again() {
    if !require_adwaita_display("escape_reaches_every_dialog_that_is_opened_again") {
        return;
    }
    crate::support::synced(|| {
        let _look = adwaita_look();
        let adw = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .expect("libadwaita look is available")
            .adw();
        for label in ["form", "alert"] {
            let (window, anchor) = window_with_anchor();
            let content = gtk4::Button::with_label(label);
            let handle = if label == "form" {
                AdwDialogHandle::new(&adw, &form_node(), "Rule", label, content.upcast_ref())
                    .expect("a centred dialog is realizable")
            } else {
                AdwDialogHandle::alert(&adw, "Reset", label, content.upcast_ref())
            };
            let weak = Rc::downgrade(&handle);
            handle.on_escape(Rc::new(move || {
                if let Some(handle) = weak.upgrade() {
                    handle.close_now();
                }
            }));
            for turn in ["first", "second", "third"] {
                handle.present(anchor.upcast_ref());
                assert!(
                    wait_until(|| content.is_mapped()),
                    "{label}: the {turn} dialog is on screen"
                );
                support::pump_for(Duration::from_millis(800));
                press_keys(&window, &["Escape"]);
                assert!(
                    wait_until(|| !handle.is_open()),
                    "{label}: Escape closes the {turn} dialog"
                );
                // The closed dialog leaves the window once it has faded out.
                support::pump_for(Duration::from_millis(800));
            }
            window.destroy();
            settle();
        }
    });
}

/// How the reader closes the dialog.
#[derive(Clone, Copy, Debug)]
enum Route {
    /// The button that answers it: cancel for a question, close for a sheet.
    Button,
    /// The window the dialog sits over closes.
    Window,
}

/// What the dialogs of the Preferences window hold: a question and a sheet.
fn requests() -> [(&'static str, DialogRequest); 2] {
    [
        ("question", DialogRequest::ResetLayouts),
        (
            "sheet",
            DialogRequest::AddToCycle {
                custom: false,
                outside: Vec::new(),
                drawn: Box::new(DrawnValues::DEFAULT),
            },
        ),
    ]
}

/// The mapped layer the dialog is, once it is on screen.
fn layer(window: &gtk4::Window) -> Option<gtk4::Widget> {
    find_named(window.upcast_ref(), SHEET_LAYER_NAME).filter(|layer| layer.is_mapped())
}

/// One dialog of the core, realized and shown over an `AdwWindow`.
struct Session {
    state: Rc<RefCell<DialogsState>>,
    /// Keeps the peers (and the buttons Escape and the press answer through) alive.
    realizer: Option<Box<dyn TreeRealizer>>,
    native: Rc<dyn NativeDialog<gtk4::Widget>>,
    window: gtk4::Window,
    answer: NodeId,
    /// How often the native dialog reported its close.
    closes: Rc<Cell<usize>>,
    /// What the state answered to each of those reports.
    answers: Rc<RefCell<Vec<&'static str>>>,
}

impl Session {
    fn open(label: &str, request: DialogRequest) -> Self {
        // First: it initializes libadwaita, which registers `AdwWindow`.
        let look = adwaita_look();
        let app = application(format!("app.tesseratiling.test.dialogClosedOnce.{label}"));
        let state = Rc::new(RefCell::new(DialogsState::new()));
        state
            .borrow_mut()
            .open(request)
            .expect("nothing else is open");

        let (window, anchor) = window_with_anchor();

        let (root, kind, default, node) = {
            let state = state.borrow();
            let tree = state.tree().expect("the dialog is open");
            (
                tree.root().id.clone(),
                tree.root().kind,
                default_button(tree.root()),
                tree.root().clone(),
            )
        };
        let answer = root.child(if kind == NodeKind::Question {
            "cancel"
        } else {
            "close"
        });

        // A press of a button goes to the state, which answers; then the dialog goes.
        let native: Rc<RefCell<Option<Rc<dyn NativeDialog<gtk4::Widget>>>>> = Rc::default();
        let sink: EventSink = Rc::new({
            let state = Rc::clone(&state);
            let native = Rc::clone(&native);
            move |event| {
                let UiEvent::Control { node, input } = event else {
                    return;
                };
                if input != Edit::Press {
                    return;
                }
                let result = state.borrow_mut().on_event(&node, Edit::Press);
                if !matches!(result, DialogResult::Unchanged)
                    && let Some(native) = native.borrow().clone()
                {
                    native.close();
                }
            }
        });
        let mut realizer = look.realizer(&app, Rc::new(support::en_localizer()), sink);
        let mut first_focus = None;
        let (realizer, dialog) = if kind == NodeKind::Question {
            // A question is realized with the peers, which hand over its `AdwAlertDialog`.
            {
                let state = state.borrow();
                realizer
                    .realize(
                        state.tree().expect("the dialog is open"),
                        &DrawnValues::DEFAULT,
                        &support::en_localizer(),
                        Placement::Containers,
                    )
                    .expect("the dialog realizes");
            }
            let dialog = realizer
                .dialog(&root)
                .expect("the libadwaita look realizes the question as a native dialog");
            (Some(realizer), dialog)
        } else {
            // A sheet or a form is the `AdwDialog` the look's own dialogs make around its body,
            // as the sheet of the window asks for it.
            let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            let field = gtk4::Button::with_label("form");
            body.append(&field);
            first_focus = Some(field.upcast::<gtk4::Widget>());
            let dialog =
                look.dialogs()
                    .dialog(&node, "Add to the cycle", "add-to-cycle", body.upcast_ref());
            (None, dialog)
        };

        // What `tessera-ui-gtk` does with the close of the native dialog: the state answers.
        let closes = Rc::new(Cell::new(0));
        let answers = Rc::new(RefCell::new(Vec::new()));
        dialog.connect_closed(Rc::new({
            let state = Rc::clone(&state);
            let closes = Rc::clone(&closes);
            let answers = Rc::clone(&answers);
            let answer = answer.clone();
            move || {
                closes.set(closes.get() + 1);
                let result = state.borrow_mut().on_event(&answer, Edit::Press);
                answers.borrow_mut().push(match result {
                    DialogResult::Closed => "closed",
                    DialogResult::Unchanged => "unchanged",
                    _ => "other",
                });
            }
        }));
        *native.borrow_mut() = Some(Rc::clone(&dialog));

        if let Some(realizer) = &realizer
            && let Some(default) = default.and_then(|id| realizer.native(&id))
        {
            dialog.set_default_widget(&default);
        }
        dialog.present(anchor.upcast_ref());
        // The focus is in the dialog, as it is when its form or its buttons take it.
        if let Some(focus) = realizer
            .as_ref()
            .and_then(|realizer| realizer.native(&answer))
            .or(first_focus)
        {
            focus.grab_focus();
        }
        // AdwDialog maps before it sets its sheet's open property. Until then a
        // close would set an already false property to false and emit no close.
        let opened = wait_until(|| {
            layer(&window).is_some_and(|dialog| {
                support::widgets_under(&dialog).iter().any(|sheet| {
                    matches!(sheet.type_().name(), "AdwFloatingSheet" | "AdwBottomSheet")
                        && sheet.is_mapped()
                        && sheet.has_property("open")
                        && sheet.property::<bool>("open")
                })
            })
        });
        assert!(opened, "{label}: the mapped dialog sheet is open");
        assert!(dialog.is_open(), "{label}: the dialog says it is open");
        assert_eq!(closes.get(), 0, "{label}: nothing closed it yet");

        Self {
            state,
            realizer,
            native: dialog,
            window,
            answer,
            closes,
            answers,
        }
    }

    /// The reader presses the button that answers: the cancel button of the question, the close
    /// button of the header of the dialog.
    fn press_button(&self, label: &str) {
        let found = match &self.realizer {
            Some(realizer) => realizer.native(&self.answer),
            None => layer(&self.window).and_then(|layer| {
                support::widgets_under(&layer).into_iter().find(|widget| {
                    widget.downcast_ref::<gtk4::Button>().is_some_and(|button| {
                        button.has_css_class("close")
                            || button.icon_name().as_deref() == Some("window-close-symbolic")
                    })
                })
            }),
        };
        let button = found
            .and_then(|widget| widget.downcast::<gtk4::Button>().ok())
            .unwrap_or_else(|| {
                let widgets = layer(&self.window)
                    .map(|layer| {
                        support::widgets_under(&layer)
                            .iter()
                            .map(|widget| widget.type_().name())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                panic!("{label}: the dialog has the button that answers it; it holds {widgets:?}")
            });
        button.emit_clicked();
    }

    /// Closes it as the reader does and waits until the dialog is gone.
    fn close(&self, label: &str, route: Route) {
        match route {
            Route::Button => self.press_button(label),
            Route::Window => self.window.close(),
        }
        assert!(
            wait_until(|| !self.native.is_open()),
            "{label}/{route:?}: the dialog reported its close"
        );
        // Long enough for a second `closed` of the fade-out to arrive.
        for _ in 0..20 {
            settle();
        }
    }

    fn finish(self) {
        self.window.destroy();
        settle();
    }
}

fn closes_once(test: &str, route: Route) {
    if !require_adwaita_display(test) {
        return;
    }
    crate::support::synced(move || {
        for (label, request) in requests() {
            let session = Session::open(&format!("{label}.{route:?}"), request);
            let label = format!("{label}/{route:?}");

            session.close(&label, route);
            assert_eq!(
                session.closes.get(),
                1,
                "{label}: the close is reported once"
            );
            assert!(
                !session.state.borrow().is_open(),
                "{label}: the core's state knows the dialog is closed"
            );
            assert!(
                session.answers.borrow().len() == 1,
                "{label}: the state heard one answer"
            );
            // A press on the button of the question already answered the state, so the report
            // finds nothing left to answer; every other way is answered by the report itself.
            let expected = if label.starts_with("question/Button") {
                "unchanged"
            } else {
                "closed"
            };
            assert_eq!(
                session.answers.borrow()[0],
                expected,
                "{label}: how the state took the report"
            );

            // A second close, by every way there is, changes nothing.
            session.native.close();
            session.native.close();
            if !matches!(route, Route::Window) {
                press_keys(&session.window, &["Escape"]);
            }
            for _ in 0..20 {
                settle();
            }
            assert_eq!(
                session.closes.get(),
                1,
                "{label}: a second close reports nothing"
            );
            assert!(
                !session.native.is_open() && session.state.borrow().tree().is_none(),
                "{label}: still closed"
            );
            session.finish();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_button_closes_the_dialog_once() {
    closes_once("a_button_closes_the_dialog_once", Route::Button);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn closing_the_window_closes_the_dialog_once() {
    closes_once("closing_the_window_closes_the_dialog_once", Route::Window);
}
