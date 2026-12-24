// SPDX-License-Identifier: GPL-3.0-or-later
use super::{GtkLook, PreferencesServices, TreeRealizer};
use gtk4::{glib, prelude::*};
use std::{cell::RefCell, rc::Rc};
use tessera_ui::{
    preferences::{PreferencesChange as C, WelcomePress as P, welcome},
    toolkit::{
        component::{NodeKind, Tree},
        event::UiEvent,
        realize::Placement,
    },
};

#[cfg(test)]
#[test]
fn welcome_window_uses_one_scroll_body_and_a_fixed_footer() {
    let mut model = tessera_ui::preferences::PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &tessera_i18n::Localizer::with_locale("en"),
    );
    model.welcome = Some(tessera_ui::preferences::Welcome {
        can_arrange: true,
        start_at_login: Some(true),
        needs_permission: false,
    });
    let (body, footer) = parts(welcome::tree(&model).unwrap());
    assert!(body.nodes().any(|n| n.kind == NodeKind::Switch));
    assert!(footer.nodes().any(|n| n.id == welcome::main_button()));
}

fn parts(mut root: tessera_ui::toolkit::component::TreeNode) -> (Tree, Tree) {
    let mut footer = root.children.pop().expect("welcome footer");
    root.kind = NodeKind::Group;
    footer.kind = NodeKind::Group;
    (Tree::of(root), Tree::of(footer))
}

/// The window and what draws its parts.
type Open = (gtk4::ApplicationWindow, Vec<Box<dyn TreeRealizer>>);

pub(super) struct Host {
    install: RefCell<welcome::Install>,
    app: gtk4::Application,
    open: RefCell<Option<Open>>,
}
impl Host {
    pub(super) fn new(app: &gtk4::Application) -> Self {
        Self {
            app: app.clone(),
            install: RefCell::default(),
            open: RefCell::default(),
        }
    }
    pub(super) fn show(
        self: &Rc<Self>,
        services: &PreferencesServices,
        look: &Rc<dyn GtkLook>,
        raise: bool,
    ) -> bool {
        let model = services.current();
        let Some(root) = self.install.borrow().tree(&model) else {
            if let Some((window, _)) = self.open.borrow_mut().take() {
                window.destroy();
            }
            return false;
        };
        if !raise && self.open.borrow().is_none() {
            return false;
        }
        let words = Rc::new(model.localizer());
        let (body, footer) = parts(root);
        let mut slot = self.open.borrow_mut();
        if slot.is_none() {
            let window = gtk4::ApplicationWindow::builder()
                .application(&self.app)
                .default_width(640)
                .default_height(540)
                .build();
            let close = services.on_change().clone();
            window.connect_close_request(move |win| {
                if win.is_visible() {
                    win.set_visible(false);
                    let _ = close(C::PressWelcome(P::Closed));
                }
                glib::Propagation::Stop
            });
            let keys = gtk4::EventControllerKey::new();
            let weak = window.downgrade();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk4::gdk::Key::Escape
                    && let Some(window) = weak.upgrade()
                {
                    window.close();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            window.add_controller(keys);
            let _ = (services.on_change())(C::WelcomeShown);
            *slot = Some((window, Vec::new()));
        }
        let (window, peers) = slot.as_mut().expect("created");
        window.set_title(Some(&words.text(tessera_i18n::ids::UI_WELCOME_TITLE)));
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let mut focus = None;
        peers.clear();
        for (tree, scroll) in [(&body, true), (&footer, false)] {
            let sink = services.clone();
            let owner = Rc::downgrade(self);
            let theme = look.clone();
            let parent = window.downgrade();
            let mut view = look.realizer(
                &self.app,
                words.clone(),
                Rc::new(move |event| {
                    let UiEvent::Control { node, input } = event else {
                        return;
                    };
                    if node == welcome::main_button()
                        && matches!(input, tessera_ui::preferences::edit::Edit::Press)
                        && let Some(this) = owner.upgrade()
                        && let Some(win) = parent.upgrade()
                        && this.ask(&win, &sink, &theme)
                    {
                        return;
                    }
                    if let Some(state) = sink.current().welcome
                        && let Some(welcome::Action::Change(change)) =
                            welcome::event(state, &node, input)
                    {
                        let _ = (sink.on_change())(change);
                    }
                }),
            );
            view.realize(tree, &model.drawn, &words, Placement::Containers)
                .expect("native containers");
            view.show_miniatures(tree);
            let widget = view.native(&tree.root().id).expect("native group");
            if scroll {
                column.append(
                    &gtk4::ScrolledWindow::builder()
                        .vexpand(true)
                        .child(&widget)
                        .build(),
                );
            } else {
                focus = view.control(welcome::initial_focus(tree.root()));
                column.append(&widget);
            }
            peers.push(view);
        }
        let restore_focus = window.is_active();
        // GTK can defer clearing its unowned default until after paint. Release it
        // while the old footer still owns the button.
        window.set_default_widget(gtk4::Widget::NONE);
        window.set_child(Some(&column));
        if raise {
            window.present();
        }
        if let Some(button) = focus {
            // Also behind another window: Enter must work when the person comes back.
            window.set_default_widget(Some(&button));
            if raise || restore_focus {
                button.grab_focus();
            }
        }
        true
    }
}

impl Host {
    fn ask(
        self: &Rc<Self>,
        parent: &gtk4::ApplicationWindow,
        services: &PreferencesServices,
        look: &Rc<dyn GtkLook>,
    ) -> bool {
        let model = services.current();
        let Some(tree) = self.install.borrow_mut().ask(&model) else {
            return false;
        };
        let words = model.localizer();
        let title = |node: &tessera_ui::toolkit::component::TreeNode| {
            node.text
                .as_ref()
                .map(|t| t.resolve(&words))
                .unwrap_or_default()
        };
        let tree = tree.root();
        let [body, cancel, confirm] = tree.children.as_slice() else {
            self.install.borrow_mut().answer(&model, false);
            return true;
        };
        let dialog = gtk4::AlertDialog::builder()
            .modal(true)
            .message(title(tree))
            .detail(title(body))
            .buttons([title(cancel), title(confirm)])
            .default_button(0)
            .cancel_button(0)
            .build();
        let owner = Rc::downgrade(self);
        let services = services.clone();
        let look = look.clone();
        dialog.choose(
            Some(parent),
            None::<&gtk4::gio::Cancellable>,
            move |answer| {
                let Some(this) = owner.upgrade() else {
                    return;
                };
                if !this
                    .install
                    .borrow_mut()
                    .answer(&services.current(), matches!(answer, Ok(1)))
                {
                    return;
                }
                this.show(&services, &look, false);
                let owner = owner.clone();
                let services = services.clone();
                let look = look.clone();
                glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
                    let Some(this) = owner.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    if !this.install.borrow_mut().poll() {
                        return glib::ControlFlow::Continue;
                    }
                    this.show(&services, &look, false);
                    glib::ControlFlow::Break
                });
            },
        );
        true
    }
}
