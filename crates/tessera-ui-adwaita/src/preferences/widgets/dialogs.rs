// SPDX-License-Identifier: GPL-3.0-or-later
//! The dialogs of the libadwaita look: the rule editor is an `AdwDialog` and a question (the
//! consent, the reset of the layouts) an `AdwAlertDialog`, both presented over the Preferences
//! window, which libadwaita dims and holds while they are open.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::preferences::pages::dialogs::{DialogBehavior, DialogHeight, behavior};
use tessera_ui::provider::Design;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{
    Anchor, LayoutSpec, Size, child_hints, dialog_content_size_within, dialog_size_within,
};
use tessera_ui_gtk_toolkit::preferences::NativeDialog;
use tessera_ui_gtk_toolkit::preferences::widgets::{
    SHEET_LAYER_NAME, hide_sheet_chrome, pin_footer_in,
};

use super::helpers::new_widget;
use crate::platform::loader::Adw;
use tessera_ui_tables::adwaita::Libadwaita;

/// A declaration of the core that an `AdwDialog` cannot realize. The library keeps no dialog
/// then and says so; nothing is built and nothing is realized for it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum DialogError {
    /// The node is no question, sheet or dialog.
    #[error("a dialog host is given a sheet, a dialog or a question")]
    NotADialog,
    /// `AdwDialog` places itself centred over its parent window: the only placement it has.
    #[error("libadwaita realizes only a centred dialog: the core declared {0:?}")]
    Anchor(Anchor),
    /// An `AdwDialog` blocks the window it sits over.
    #[error("an AdwDialog is modal: the core declared a dialog that does not block its window")]
    NotModal,
    /// An `AdwDialog` keeps its size.
    #[error("an AdwDialog is fixed in size: the core declared a resizable dialog")]
    Resizable,
}

/// Whether an `AdwDialog` can be what the core declares: centred over its window, modal and
/// fixed in size.
pub(crate) fn require_realizable(
    anchor: Option<Anchor>,
    declared: &DialogBehavior,
) -> Result<(), DialogError> {
    // AdwDialog places itself centred over its parent window: the only placement it has.
    if let Some(anchor @ Anchor::BottomCenter(_)) = anchor {
        return Err(DialogError::Anchor(anchor));
    }
    if !declared.modal {
        return Err(DialogError::NotModal);
    }
    if declared.resizable {
        return Err(DialogError::Resizable);
    }
    Ok(())
}

/// An `AdwDialog` around a form that is built once and shown again. The node declares how the
/// dialog acts as a window (`DialogBehavior`), as the core's dialog nodes do; the handle only
/// realizes it.
pub struct AdwDialogHandle {
    me: Weak<Self>,
    adw: Adw,
    dialog: gtk4::Widget,
    title: gtk4::Widget,
    open: Rc<Cell<bool>>,
    /// Whether this presentation has shown its content. A window that hides has unmapped it by
    /// the time it says so.
    drawn: Rc<Cell<bool>>,
    /// Stops the close-with-window of the presentation that is open.
    release: RefCell<Option<Box<dyn FnOnce()>>>,
    closed: RefCell<Vec<Rc<dyn Fn()>>>,
    /// What Escape does: the owner of the dialog presses the node the core names. `None` where
    /// the core names none, and Escape then does nothing.
    escape: RefCell<Option<Rc<dyn Fn()>>>,
    /// The declared size of a form dialog, kept inside the work area when it is shown.
    sizing: Option<(LayoutSpec, DialogHeight)>,
    /// Holds the footer of a form under what scrolls, so its buttons stay in view.
    foot: Option<gtk4::Box>,
    /// The wrapper at the top of the content's chain of parents, held for the life of the
    /// handle ([`held_root`]).
    #[expect(
        dead_code,
        reason = "held only to keep the dialog content wrapper alive"
    )]
    held: gtk4::Widget,
}

impl AdwDialogHandle {
    /// A dialog over the window that holds `anchor`: `title` names it, `name` is the name its
    /// content carries, and `content` is the form it holds. The `node` declares its size and
    /// its Escape; a question is an alert.
    ///
    /// # Errors
    ///
    /// [`DialogError`]: `node` is no question, sheet or dialog, or declares a window that an
    /// `AdwDialog` cannot be. Nothing is built then; the look realizes the dialog another way.
    pub fn new(
        adw: &Adw,
        node: &TreeNode,
        title: &str,
        name: &str,
        content: &gtk4::Widget,
    ) -> Result<Rc<Self>, DialogError> {
        let declared = behavior(node).ok_or(DialogError::NotADialog)?;
        // Where a dialog sits is the same in either form.
        let gnome = DrawnValues::for_design(Design::Gnome);
        require_realizable(
            child_hints(node, false, &Libadwaita, &gnome).anchor,
            &declared,
        )?;
        let handle = if node.kind == NodeKind::Question {
            Self::alert(adw, title, name, content)
        } else {
            Self::form(adw, node, &declared, title, name, content)
        };
        // The page learns of the Escape as of a close and presses the node it holds for it
        // (the core names the same one); the dialog closes when the core answers the press.
        if declared.escape.is_some() {
            let weak = Rc::downgrade(&handle);
            handle.on_escape(Rc::new(move || {
                if let Some(handle) = weak.upgrade() {
                    handle.notify_closed();
                }
            }));
        }
        Ok(handle)
    }

    /// The `AdwDialog` of a sheet or a dialog. An `AdwDialog` blocks the window it sits over and
    /// keeps its size, which is how the core declares every dialog today (modal, not
    /// resizable); the width and the height come from the node.
    fn form(
        adw: &Adw,
        node: &TreeNode,
        declared: &DialogBehavior,
        title: &str,
        name: &str,
        content: &gtk4::Widget,
    ) -> Rc<Self> {
        // `new` proved the declaration realizable before it came here.
        content.set_widget_name(name);
        if node.kind == NodeKind::Sheet {
            hide_sheet_chrome(content);
            // The card asks for the declared size of the monitor; the dialog takes it kept inside
            // its window (`content-width`), which a narrower window would otherwise outgrow.
            content.set_size_request(-1, -1);
        }
        let dialog = new_widget("AdwDialog");
        dialog.set_property("title", title);
        // The declared size, not the content's: a row that appears or goes away never moves
        // the dialog. A content height leaves the height to the content (-1).
        dialog.set_property("follows-content-size", false);
        // The header bar shows the title and the close button of the dialog.
        let title_widget = new_widget("AdwWindowTitle");
        title_widget.set_property("title", title);
        let header = new_widget("AdwHeaderBar");
        header.set_property("title-widget", &title_widget);
        // What no longer fits the window scrolls inside the dialog, as the core declares.
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            // A content height takes the content's (a scrolling sheet such as the gallery would
            // collapse to a sliver otherwise); a declared height keeps the declared size.
            .propagate_natural_height(matches!(declared.height, DialogHeight::Content))
            .vexpand(true)
            .child(content)
            .build();
        let frame = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        frame.append(&header);
        frame.append(&scroll);
        let foot = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        frame.append(&foot);
        dialog.set_property("child", &frame);
        Self::wrap(
            adw,
            dialog,
            title_widget,
            Some((node.layout, declared.height)),
            Some(foot),
            held_root(content),
        )
    }

    /// An alert named `title` whose extra child is `content`, the page of a question (its
    /// text and its buttons).
    pub fn alert(adw: &Adw, title: &str, name: &str, content: &gtk4::Widget) -> Rc<Self> {
        content.set_widget_name(name);
        let alert = new_widget("AdwAlertDialog");
        alert.set_property("heading", title);
        alert.set_property("extra-child", content);
        Self::wrap(adw, alert.clone(), alert, None, None, held_root(content))
    }

    /// Makes Escape run `press`, which presses the node the core names
    /// (`DialogBehavior::escape`). The dialog closes nothing itself: the core answers the press
    /// and closes it.
    pub fn on_escape(&self, press: Rc<dyn Fn()>) {
        *self.escape.borrow_mut() = Some(press);
    }

    /// Runs the handlers of [`NativeDialog::connect_closed`].
    fn notify_closed(&self) {
        // Cloned out first: a handler may open the dialog again.
        let closed: Vec<_> = self.closed.borrow().clone();
        for closed in closed {
            closed();
        }
    }

    /// Tells the close of an open dialog to whoever listens.
    fn report_closed(&self) {
        // The fade-out can report `closed` again; one report per open.
        if !self.open.replace(false) {
            return;
        }
        // It stays in the tree while it fades out: no longer a layer of the window.
        self.dialog.set_widget_name("");
        if let Some(release) = self.release.take() {
            release();
        }
        self.notify_closed();
    }

    /// The handle of `dialog`, which tells its `closed` to whoever listens, and which keeps
    /// Escape for the core: the native dialog would close itself on it.
    fn wrap(
        adw: &Adw,
        dialog: gtk4::Widget,
        title: gtk4::Widget,
        sizing: Option<(LayoutSpec, DialogHeight)>,
        foot: Option<gtk4::Box>,
        held: gtk4::Widget,
    ) -> Rc<Self> {
        let handle = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            adw: adw.clone(),
            dialog,
            title,
            open: Rc::default(),
            drawn: Rc::default(),
            release: RefCell::new(None),
            closed: RefCell::new(Vec::new()),
            escape: RefCell::new(None),
            sizing,
            foot,
            held,
        });
        if let Some(child) = handle.dialog.property::<Option<gtk4::Widget>>("child") {
            let drawn = Rc::clone(&handle.drawn);
            child.connect_map(move |_| drawn.set(true));
        }
        let weak = Rc::downgrade(&handle);
        handle.dialog.connect_local("closed", false, {
            let weak = weak.clone();
            move |_| {
                if let Some(handle) = Weak::upgrade(&weak) {
                    handle.report_closed();
                }
                None
            }
        });
        let escape = gtk4::EventControllerKey::new();
        escape.set_propagation_phase(gtk4::PropagationPhase::Capture);
        escape.connect_key_pressed(move |_, key, _, _| {
            if key != gtk4::gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            // A dialog fading out has been reported closed already: Escape reaches no node.
            let press = Weak::upgrade(&weak)
                .filter(|handle| handle.open.get())
                .and_then(|handle| handle.escape.borrow().clone());
            if let Some(press) = press {
                press();
            }
            glib::Propagation::Stop
        });
        handle.dialog.add_controller(escape);
        handle
    }
}

/// The wrapper at the top of `content`'s chain of parents, held by the handle of its dialog.
/// Until the dialog presents it, `content` hangs under the wrapper of the dialog's content box,
/// which has no parent of its own and only its floating reference: a walker up the chain of
/// parents (the Tab stops around a control) takes that reference over and drops it, which
/// destroys the box and leaves the question of GNOME opening empty. Holding the wrapper here
/// gives the box the owner every other widget of the tree already has.
fn held_root(content: &gtk4::Widget) -> gtk4::Widget {
    let mut chain: Vec<gtk4::Widget> =
        std::iter::successors(Some(content.clone()), gtk4::Widget::parent).collect();
    chain.pop().unwrap_or_else(|| content.clone())
}

/// What a scrolling widget holds, however many scrolls and viewports wrap it: the scroll asks
/// for none of its own height, the form it holds asks for the height it needs.
fn scrolled_content(widget: &gtk4::Widget) -> gtk4::Widget {
    let mut held = widget.clone();
    loop {
        let inner = if let Some(scroll) = held.downcast_ref::<gtk4::ScrolledWindow>() {
            scroll.child()
        } else {
            held.downcast_ref::<gtk4::Viewport>()
                .and_then(gtk4::Viewport::child)
        };
        match inner {
            Some(inner) => held = inner,
            None => return held,
        }
    }
}

/// The height the header bar and the form ask for at `width`.
fn form_height(dialog: &gtk4::Widget, width: u32) -> u32 {
    let width = i32::try_from(width).unwrap_or(i32::MAX);
    let Some(frame) = dialog.property::<Option<gtk4::Widget>>("child") else {
        return 0;
    };
    let mut height = 0;
    let mut part = frame.first_child();
    while let Some(widget) = part {
        height += scrolled_content(&widget)
            .measure(gtk4::Orientation::Vertical, width)
            .1;
        part = widget.next_sibling();
    }
    u32::try_from(height).unwrap_or(0)
}

impl NativeDialog<gtk4::Widget> for AdwDialogHandle {
    fn set_title(&self, title: &str) {
        self.set_title_of(title);
    }

    fn set_default_widget(&self, widget: &gtk4::Widget) {
        self.set_default_widget_of(widget);
    }

    fn describe_by(&self, message: &gtk4::Widget) {
        // An `AdwAlertDialog` is described by the label of its own body, which stays empty: our
        // message is in its extra child.
        self.dialog
            .update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                message.upcast_ref()
            ])]);
    }

    fn present(&self, anchor: &gtk4::Widget) {
        self.present_over(anchor);
    }

    fn close(&self) {
        self.close_now();
    }

    fn is_open(&self) -> bool {
        self.is_open_now()
    }

    fn connect_closed(&self, closed: Rc<dyn Fn()>) {
        self.connect_closed_once(closed);
    }

    fn pin_footer(&self, footer: &gtk4::Widget) {
        if let Some(foot) = &self.foot {
            pin_footer_in(foot, footer);
        }
    }
}

impl AdwDialogHandle {
    /// Names the dialog.
    pub fn set_title_of(&self, title: &str) {
        self.dialog.set_property("title", title);
        self.title.set_property("title", title);
        // An alert shows its heading, not the title of an `AdwDialog`.
        if self.dialog.type_().name() == "AdwAlertDialog" {
            self.dialog.set_property("heading", title);
        }
    }

    /// The widget Enter activates while the dialog is open.
    pub fn set_default_widget_of(&self, widget: &gtk4::Widget) {
        self.dialog.set_property("default-widget", widget);
    }

    /// Disconnect on close so each presentation listens to its own window only.
    fn close_with_window(&self, anchor: &gtk4::Widget) -> Box<dyn FnOnce()> {
        let Some(window) = anchor.root().and_downcast::<gtk4::Window>() else {
            return Box::new(|| {});
        };
        let weak = self.me.clone();
        let hide = window.connect_hide(move |_| {
            if let Some(handle) = weak.upgrade() {
                handle.close_now();
            }
        });
        Box::new(move || window.disconnect(hide))
    }

    /// Shows the dialog over the window that holds `anchor`.
    pub fn present_over(&self, anchor: &gtk4::Widget) {
        if self.open.replace(true) {
            return;
        }
        self.drawn.set(is_drawn(&self.dialog));
        // The name `open_layer` finds it by, as it finds the layer of the plain look.
        self.dialog.set_widget_name(SHEET_LAYER_NAME);
        let mut refit = None;
        if let Some((layout, height)) = &self.sizing {
            let room = dialog_room(anchor);
            let size = match height {
                DialogHeight::Content => dialog_size_within(layout, &Libadwaita, room),
                // At least the declared height and as tall as the form; the work area caps it
                // and what is taller scrolls.
                DialogHeight::Least(_) => {
                    let width = dialog_size_within(layout, &Libadwaita, room).width;
                    refit = Some((*layout, room, width));
                    dialog_content_size_within(
                        layout,
                        &Libadwaita,
                        Size {
                            width,
                            height: form_height(&self.dialog, width),
                        },
                        room,
                    )
                }
            };
            self.dialog.set_property(
                "content-width",
                i32::try_from(size.width).unwrap_or(i32::MAX),
            );
            let height = match height {
                DialogHeight::Content => -1,
                DialogHeight::Least(_) => i32::try_from(size.height).unwrap_or(i32::MAX),
            };
            self.dialog.set_property("content-height", height);
        }
        let release = self.close_with_window(anchor);
        *self.release.borrow_mut() = Some(release);
        self.adw
            .present_dialog(self.dialog.upcast_ref::<glib::Object>(), anchor);
        // libadwaita moves the focus into a dialog only the first time it shows: later the keys,
        // Escape among them, would stay with the window under it.
        if is_drawn(&self.dialog) {
            self.dialog.grab_focus();
        }
        // The form measured before the dialog took its style asks for less than it needs once
        // drawn: the height is taken again from the styled form.
        if let Some((layout, room, width)) = refit {
            let dialog = self.dialog.clone();
            glib::idle_add_local_once(move || {
                let size = dialog_content_size_within(
                    &layout,
                    &Libadwaita,
                    Size {
                        width,
                        height: form_height(&dialog, width),
                    },
                    room,
                );
                dialog.set_property(
                    "content-height",
                    i32::try_from(size.height).unwrap_or(i32::MAX),
                );
            });
        }
    }

    /// Closes the dialog; a no-op when it is closed.
    pub fn close_now(&self) {
        if !self.open.get() {
            return;
        }
        if self.drawn.get() {
            self.adw
                .close_dialog(self.dialog.upcast_ref::<glib::Object>());
            return;
        }
        // An `AdwDialog` closed before it shows its content never shows it again, and the window
        // under it takes no input the next time: the native close waits for the content, unless
        // the dialog is opened again first. The tick owns what it needs, as the handle may go.
        let (adw, open) = (self.adw.clone(), Rc::clone(&self.open));
        self.dialog.add_tick_callback(move |dialog, _| {
            if open.get() {
                return glib::ControlFlow::Break;
            }
            if !is_drawn(dialog) {
                return glib::ControlFlow::Continue;
            }
            adw.close_dialog(dialog.upcast_ref::<glib::Object>());
            glib::ControlFlow::Break
        });
        self.report_closed();
    }

    /// Whether the dialog is on screen.
    pub fn is_open_now(&self) -> bool {
        self.open.get()
    }

    /// Runs `closed` every time the dialog closes, whoever closed it.
    pub fn connect_closed_once(&self, closed: Rc<dyn Fn()>) {
        self.closed.borrow_mut().push(closed);
    }
}

/// Whether `dialog` shows its content, which it does from its second frame on.
fn is_drawn(dialog: &gtk4::Widget) -> bool {
    dialog
        .property::<Option<gtk4::Widget>>("child")
        .is_some_and(|child| child.is_mapped())
}

/// The room of a dialog: the monitor area of the window that holds `anchor`, and no more than
/// that window, which an `AdwDialog` never outgrows. `None` when neither is known.
fn dialog_room(anchor: &gtk4::Widget) -> Option<Size> {
    let monitor = anchor
        .native()
        .and_then(|native| native.surface())
        .and_then(|surface| {
            let area = anchor.display().monitor_at_surface(&surface)?.geometry();
            Some(Size {
                width: area.width().unsigned_abs(),
                height: area.height().unsigned_abs(),
            })
        });
    let window = anchor
        .root()
        .and_downcast::<gtk4::Window>()
        .filter(|window| window.width() > 0 && window.height() > 0)
        .map(|window| Size {
            width: window.width().unsigned_abs(),
            height: window.height().unsigned_abs(),
        });
    match (monitor, window) {
        (Some(m), Some(w)) => Some(Size {
            width: m.width.min(w.width),
            height: m.height.min(w.height),
        }),
        (m, w) => m.or(w),
    }
}

#[cfg(test)]
mod tests {
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::EdgeGap;

    use super::*;

    /// The loaded libadwaita, initialized for the test display, or `None` where the suite runs
    /// without it (`widget_suite_look_or_unrun` already announced the run as one without it).
    fn initialized() -> Option<Adw> {
        gtk4::init().expect("GTK display is available");
        let adw = crate::test_support::widget_suite_look_or_unrun("dialogs tests")?.adw();
        adw.init().expect("libadwaita initializes");
        Some(adw)
    }

    /// A title the tree gives a dialog after it is built shows on it: an alert shows it as its
    /// heading, a sheet as its own title.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_title_given_later_shows_on_the_dialog() {
        if !crate::test_env::require_profile(
            "a_title_given_later_shows_on_the_dialog",
            crate::DISPLAY_PROFILES,
        ) {
            return;
        }
        gtk4::test_synced(|| {
            let Some(adw) = initialized() else {
                return;
            };

            let question = TreeNode::new(
                NodeId::root(Surface::Preferences).child("question"),
                NodeKind::Question,
            );
            let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0).upcast::<gtk4::Widget>();
            let alert = AdwDialogHandle::new(&adw, &question, "First", "question", &content)
                .expect("a centred question is realizable");
            alert.set_title_of("Second");
            assert_eq!(
                alert.dialog.property::<String>("heading"),
                "Second",
                "the alert shows the title the tree gives it later"
            );
            assert_eq!(alert.dialog.property::<String>("title"), "Second");

            let sheet_node = TreeNode::new(
                NodeId::root(Surface::Preferences).child("sheet"),
                NodeKind::Sheet,
            );
            let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0).upcast::<gtk4::Widget>();
            let sheet = AdwDialogHandle::new(&adw, &sheet_node, "First", "sheet", &body)
                .expect("a centred sheet is realizable");
            sheet.set_title_of("Second");
            assert_eq!(
                sheet.dialog.property::<String>("title"),
                "Second",
                "the sheet shows the title the tree gives it later"
            );
        });
    }

    /// A sheet that scrolls holds a scroll of its own: the dialog is sized from the form that
    /// scroll holds, not from the scroll, which asks for no height.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_sheet_that_scrolls_is_as_tall_as_its_form() {
        if !crate::test_env::require_profile(
            "a_sheet_that_scrolls_is_as_tall_as_its_form",
            crate::DISPLAY_PROFILES,
        ) {
            return;
        }
        gtk4::test_synced(|| {
            let Some(adw) = initialized() else {
                return;
            };
            let sheet_node = TreeNode::new(
                NodeId::root(Surface::Preferences).child("sheet"),
                NodeKind::Sheet,
            );
            let form = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            form.set_size_request(-1, 900);
            let inner = gtk4::ScrolledWindow::builder()
                .hscrollbar_policy(gtk4::PolicyType::Never)
                .child(&form)
                .build();
            let sheet =
                AdwDialogHandle::new(&adw, &sheet_node, "Sheet", "sheet", inner.upcast_ref())
                    .expect("a centred sheet is realizable");
            assert!(
                form_height(&sheet.dialog, 400) >= 900,
                "the dialog asks for the height of the form its scrolls hold"
            );
        });
    }

    fn behavior_of(modal: bool, resizable: bool) -> DialogBehavior {
        DialogBehavior {
            modal,
            attached_to_owner: true,
            resizable,
            escape: None,
            height: DialogHeight::Content,
        }
    }

    /// What an `AdwDialog` cannot be is answered, not dropped: another anchor, a window that
    /// does not block its own, a resizable one.
    #[test]
    fn a_declaration_an_adw_dialog_cannot_honour_is_answered_with_a_typed_error() {
        let top = Some(Anchor::BottomCenter(EdgeGap::Toast));
        assert_eq!(require_realizable(None, &behavior_of(true, false)), Ok(()));
        assert_eq!(
            require_realizable(Some(Anchor::Center), &behavior_of(true, false)),
            Ok(())
        );
        assert_eq!(
            require_realizable(top, &behavior_of(true, false)),
            Err(DialogError::Anchor(Anchor::BottomCenter(EdgeGap::Toast)))
        );
        assert_eq!(
            require_realizable(None, &behavior_of(false, false)),
            Err(DialogError::NotModal)
        );
        assert_eq!(
            require_realizable(None, &behavior_of(true, true)),
            Err(DialogError::Resizable)
        );
    }
}
