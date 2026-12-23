// SPDX-License-Identifier: GPL-3.0-or-later
//! The question host of the Preferences window: the consent of the integration group, the
//! confirmation of the reset of the layouts and the chooser of a layout to add.
//!
//! The question belongs to `tessera_ui`: the controller decides when it is asked and holds its
//! state and its tree ([`WindowController::question`](tessera_ui::preferences::window_controller::WindowController::question)).
//! This file only shows that tree as a modal alert of the look, gives the cancel button the
//! focus (Enter never installs or removes by accident), reports the presses of its buttons as
//! [`WindowInput`]s and ends when the controller closes it.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::dialogs::{DialogRequest, behavior, default_button};
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::child_form;
use tessera_ui::toolkit::realize::Placement;

use super::super::chrome::{DialogHost, GtkLook, TreeRealizer};
use super::super::sheet::NativeDialog;
use super::page::Post;

/// The name of the question's window, for the tests to find it.
pub const CONSENT_DIALOG_NAME: &str = "tessera-integration-consent";

/// The question of the window: the peers of the look draw the controller's tree of it.
pub(super) struct Question {
    session: WindowSession,
    post: Post,
    /// The peers of the question's tree.
    realizer: RefCell<Box<dyn TreeRealizer>>,
    /// Host for sheet/form dialogs (`NodeKind::Sheet`).
    host: Rc<dyn DialogHost>,
    /// The dialog of the look the closing is wired to, when the look has one.
    native: RefCell<Option<Rc<dyn NativeDialog<gtk4::Widget>>>>,
    /// Native dialogs whose close signal was already connected.
    wired_natives: RefCell<Vec<Weak<dyn NativeDialog<gtk4::Widget>>>>,
    /// The window whose close request is wired.
    wired: RefCell<glib::WeakRef<gtk4::Window>>,
    /// Whether a question is on screen: a dialog the program closes asks nothing of the window.
    open: Cell<bool>,
    me: Weak<Question>,
}

impl Question {
    /// The question host of a window that speaks as `session` does, drawn with the peers of
    /// `look`, reporting through `post`.
    pub(super) fn new(
        look: &dyn GtkLook,
        app: &gtk4::Application,
        session: &WindowSession,
        post: &Post,
    ) -> Rc<Self> {
        let sink: EventSink = {
            let post = Rc::clone(post);
            Rc::new(move |event| {
                if let UiEvent::Control { node, input } = event {
                    post(WindowInput::Edit(node, input));
                }
            })
        };
        Rc::new_cyclic(|me| Self {
            session: session.clone(),
            post: Rc::clone(post),
            realizer: RefCell::new(look.realizer(app, session.spoken(), sink)),
            host: look.dialogs(),
            native: RefCell::default(),
            wired_natives: RefCell::default(),
            wired: RefCell::default(),
            open: Cell::new(false),
            me: me.clone(),
        })
    }

    /// Brings the peers to the question `tree` again, as the controller declares it now.
    pub(super) fn follow(&self, tree: &Tree) {
        if !self.open.get() {
            return;
        }
        let drawn = (self.session.snapshot_provider)().drawn;
        if let Ok(mut realizer) = self.realizer.try_borrow_mut() {
            let _ = realizer.realize(tree, &drawn, &self.session.spoken(), Placement::Containers);
            realizer.mounted();
        }
    }

    /// Shows the question `request` names, whose tree is `tree`, over `parent`.
    pub(super) fn show(&self, request: &DialogRequest, tree: &Tree, parent: Option<&gtk4::Window>) {
        let owner_hosted = matches!(request, DialogRequest::AddToCycle { .. });
        let root_node = tree.root().clone();
        let root = root_node.id.clone();
        let default = default_button(&root_node);
        let escape_target = behavior(&root_node)
            .and_then(|declared| declared.escape)
            .unwrap_or_else(|| root.child("cancel"));
        let drawn = (self.session.snapshot_provider)().drawn;
        let spoken = self.session.spoken();
        let realized =
            self.realizer
                .borrow_mut()
                .realize(tree, &drawn, &spoken, Placement::Containers);
        let mut native = self.realizer.borrow().dialog(&root);
        let window = self
            .realizer
            .borrow()
            .native(&root)
            .and_then(|widget| widget.downcast::<gtk4::Window>().ok());
        self.open.set(true);
        let parent_widget = parent.map(|parent| parent.clone().upcast::<gtk4::Widget>());
        let (Ok(()), Some(parent_widget)) = (realized, parent_widget) else {
            // Nothing to show it on: the question cannot be shown, so the answer is "no".
            self.answer(&escape_target);
            return;
        };
        if native.is_none() && root_node.kind == NodeKind::Sheet {
            let Some(body) = self.realizer.borrow().native(&root) else {
                self.answer(&escape_target);
                return;
            };
            body.set_visible(true);
            let title = root_node
                .text
                .as_ref()
                .map(|text| text.resolve(&spoken))
                .unwrap_or_default();
            let name = root_node.id.key("sheet").unwrap_or_default();
            let host = if owner_hosted {
                self.host.owner_dialog(&root_node, &title, name, &body)
            } else {
                self.host.dialog(&root_node, &title, name, &body)
            };
            native = Some(host);
        }
        // Keep the action row outside the scroll area even for a long list of keys.
        let scroller = root_node
            .children
            .iter()
            .map(|n| (n, child_form(&n.layout, false)))
            .find(|(_, hint)| hint.scrolls)
            .and_then(|(n, hint)| {
                let body = self.realizer.borrow().native(&n.id)?;
                let column = body.parent()?.downcast::<gtk4::Box>().ok()?;
                let previous = body.prev_sibling();
                let scroll = gtk4::ScrolledWindow::new();
                scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
                scroll.set_propagate_natural_height(true);
                if let Some(height) = hint.max_height {
                    scroll.set_max_content_height(height as i32);
                }
                column.remove(&body);
                scroll.set_child(Some(&body));
                column.insert_child_after(&scroll, previous.as_ref());
                scroll.set_focusable(true);
                Some(scroll.upcast::<gtk4::Widget>())
            });
        let focus = scroller.or_else(|| {
            self.realizer
                .borrow()
                .native(&escape_target)
                .or_else(|| self.realizer.borrow().native(&root.child("cancel")))
        });
        let default = default.and_then(|id| self.realizer.borrow().native(&id));
        let focus = focus.or(default.clone());
        let speech = (root_node.kind == NodeKind::Question).then(|| {
            let words = std::iter::once(&root_node)
                .chain(
                    root_node
                        .children
                        .iter()
                        .filter(|node| node.id == escape_target),
                )
                .filter_map(|node| node.text.as_ref())
                .map(|text| text.resolve(&spoken).to_string())
                .collect::<Vec<_>>()
                .join(" ");
            move |target: &gtk4::Widget| crate::platform::announce(target, &words)
        });
        let mounted = || {
            self.realizer.borrow_mut().mounted();
        };
        if let Some(native) = native {
            self.wire_native(&native);
            if let Some(default) = &default {
                native.set_default_widget(default);
            }
            present_dialog(
                || native.present(&parent_widget),
                mounted,
                focus.as_ref(),
                speech,
            );
            return;
        }
        let (Some(window), Some(parent)) = (window, parent) else {
            self.answer(&escape_target);
            return;
        };
        window.set_widget_name(CONSENT_DIALOG_NAME);
        window.set_transient_for(Some(parent));
        self.wire(&window);
        window.set_default_widget(default.as_ref());
        present_dialog(|| window.present(), mounted, focus.as_ref(), speech);
    }

    /// The question ends without a reader's answer (nothing to show it on): the cancel button is
    /// pressed as the reader would.
    fn answer(&self, node: &NodeId) {
        (self.post)(WindowInput::Edit(node.clone(), Edit::Press));
    }

    /// The reader closed the dialog of the look by its own way (its close button, Escape of the
    /// look): the controller hears it, unless the program closed it.
    fn dismissed(&self) {
        if self.open.replace(false) {
            self.hide();
            (self.post)(WindowInput::QuestionClosed);
        }
    }

    /// The dialog of the look closes through its own signal: that is the reader's close.
    fn wire_native(&self, native: &Rc<dyn NativeDialog<gtk4::Widget>>) {
        *self.native.borrow_mut() = Some(Rc::clone(native));
        let weak = Rc::downgrade(native);
        let mut wired = self.wired_natives.borrow_mut();
        wired.retain(|entry| entry.strong_count() > 0);
        if wired.iter().any(|entry| Weak::ptr_eq(entry, &weak)) {
            return;
        }
        wired.push(weak);
        drop(wired);
        let question = self.me.clone();
        // A sheet hosted in its owner only asks to close (Escape): the reader's close takes it down.
        native.connect_closed(Rc::new(move || {
            if let Some(question) = question.upgrade() {
                question.dismissed();
            }
        }));
    }

    /// Closing `window` is the reader's close of the question.
    fn wire(&self, window: &gtk4::Window) {
        if self.wired.borrow().upgrade().as_ref() == Some(window) {
            return;
        }
        *self.wired.borrow_mut() = window.downgrade();
        window.connect_close_request({
            let question = self.me.clone();
            move |_| {
                if let Some(question) = question.upgrade() {
                    question.dismissed();
                }
                glib::Propagation::Stop
            }
        });
    }

    /// The controller closed the question: the window goes.
    pub(super) fn close(&self) {
        self.open.set(false);
        self.hide();
    }

    fn hide(&self) {
        let native = self.native.borrow_mut().take();
        if let Some(native) = native {
            native.close();
        }
        let window = self.wired.borrow().upgrade();
        if let Some(window) = window {
            window.set_visible(false);
        }
    }
}

/// Both looks present first and keep the same initial focus. The focused
/// button can join the accessibility tree later, during the native map.
pub(super) fn present_dialog(
    present: impl FnOnce(),
    mounted: impl FnOnce(),
    focus: Option<&gtk4::Widget>,
    speech: Option<impl FnOnce(&gtk4::Widget) + 'static>,
) {
    present();
    mounted();
    if let Some(target) = focus {
        target.grab_focus();
        if let Some(speak) = speech {
            crate::platform::when_mapped(target, speak);
        }
    }
}
