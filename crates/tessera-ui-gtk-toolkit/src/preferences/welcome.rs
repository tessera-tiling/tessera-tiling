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
        &Default::default(),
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
    (
        Tree::new(root).expect("welcome content"),
        Tree::new(footer).expect("welcome actions"),
    )
}

pub(super) struct Host {
    app: gtk4::Application,
    open: RefCell<Option<(gtk4::ApplicationWindow, Vec<Box<dyn TreeRealizer>>)>>,
}
impl Host {
    pub(super) fn new(app: &gtk4::Application) -> Self {
        Self {
            app: app.clone(),
            open: RefCell::default(),
        }
    }
    pub(super) fn show(
        &self,
        services: &PreferencesServices,
        look: &dyn GtkLook,
        raise: bool,
    ) -> bool {
        let model = services.current();
        let Some(root) = welcome::tree(&model) else {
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
                let _ = close(C::PressWelcome(P::Closed));
                win.set_visible(false);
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
            let mut view = look.realizer(
                &self.app,
                words.clone(),
                Rc::new(move |event| {
                    if let UiEvent::Control { node, input } = event
                        && let Some(state) = sink.current().welcome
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
                focus = view.control(&welcome::main_button());
                column.append(&widget);
            }
            peers.push(view);
        }
        window.set_child(Some(&column));
        if raise {
            window.present();
            if let Some(button) = focus {
                window.set_default_widget(Some(&button));
                button.grab_focus();
            }
        }
        true
    }
}
