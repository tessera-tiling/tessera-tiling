// SPDX-License-Identifier: GPL-3.0-or-later
use super::{GtkLook, PreferencesServices, TreeRealizer};
use crate::peers::px;
use gtk4::{glib, prelude::*};
use std::{cell::RefCell, rc::Rc};
use tessera_ui::{
    preferences::{PreferencesChange as C, welcome},
    toolkit::{
        component::Tree, event::UiEvent, layout::TranslationTable, names::Spacing,
        realize::Placement,
    },
};
use tessera_ui_tables::gtk::GnomeHig;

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
    let (body, footer, ..) = parts(welcome::tree(&model).unwrap());
    assert!(body.nodes().any(|n| n.id == welcome::id().child("picture")));
    // A low window still shows the login choice and both buttons.
    for id in [
        welcome::login(),
        welcome::later_button(),
        welcome::main_button(),
    ] {
        assert!(footer.nodes().any(|n| n.id == id), "{id}");
        assert!(body.nodes().all(|n| n.id != id), "{id}");
    }
}

/// The content, the answers, the margin around both and the space between them.
fn parts(root: tessera_ui::toolkit::component::TreeNode) -> (Tree, Tree, i32, i32) {
    let (body, footer, margin) = welcome::split(root).expect("welcome footer");
    let gap = welcome::footer_gap(&footer);
    (Tree::of(body), Tree::of(footer), space(margin), space(gap))
}

fn space(name: Option<Spacing>) -> i32 {
    name.map_or(0, |name| px(GnomeHig.spacing(name)))
}

/// The window and what draws its parts.
struct Open {
    window: gtk4::ApplicationWindow,
    body: Box<dyn TreeRealizer>,
    footer: Box<dyn TreeRealizer>,
}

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
            if let Some(open) = self.open.borrow_mut().take() {
                open.window.destroy();
            }
            return false;
        };
        if !raise && self.open.borrow().is_none() {
            return false;
        }
        let words = Rc::new(model.localizer());
        let (body, footer, margin, gap) = parts(root);
        let mut slot = self.open.borrow_mut();
        if slot.is_none() {
            let window = gtk4::ApplicationWindow::builder()
                .application(&self.app)
                .default_width(welcome::WIDTH as i32)
                .default_height(welcome::HEIGHT as i32)
                .build();
            look.dress(&window, &model.drawn);
            super::style::install(
                &window,
                &model.drawn,
                tessera_ui::color_scheme::SchemeChoice::from(model.general.theme),
            );
            let close = services.on_change().clone();
            window.connect_close_request(move |win| {
                if win.is_visible() {
                    win.set_visible(false);
                    let _ = close(welcome::closed());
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
            let make_view = || {
                let sink = services.clone();
                let owner = Rc::downgrade(self);
                let theme = look.clone();
                let parent = window.downgrade();
                look.realizer(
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
                )
            };
            *slot = Some(Open {
                body: make_view(),
                footer: make_view(),
                window,
            });
        }
        let open = slot.as_mut().expect("created");
        let window = &open.window;
        let title = words.text(tessera_i18n::ids::UI_WELCOME_TITLE);
        if window.title().as_deref() != Some(title.as_str()) {
            window.set_title(Some(&title));
        }
        let restore_focus = window.is_active();
        for (view, tree) in [(&mut open.body, &body), (&mut open.footer, &footer)] {
            view.realize(tree, &model.drawn, &words, Placement::Containers)
                .expect("native containers");
            view.show_miniatures(tree);
        }
        let content = open.body.native(&body.root().id).expect("native body");
        let answers = open
            .footer
            .native(&footer.root().id)
            .expect("native footer");
        for widget in [&content, &answers] {
            widget.set_margin_start(margin);
            widget.set_margin_end(margin);
        }
        content.set_margin_top(margin);
        answers.set_margin_top(gap);
        answers.set_margin_bottom(margin);
        // Unparenting a button cancels GTK's pending keyboard activation.
        // Both group roots are stable, so mount them only once.
        if window.child().is_none() {
            let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            // The scroll area is no Tab stop: it has no control and no name. The page keys
            // still move it, from whichever answer has the focus.
            let scroll = gtk4::ScrolledWindow::builder()
                .vexpand(true)
                .can_focus(false)
                .child(&content)
                .build();
            let keys = gtk4::EventControllerKey::new();
            let position = scroll.vadjustment();
            keys.connect_key_pressed(move |_, key, _, _| {
                let page = match key {
                    gtk4::gdk::Key::Page_Down => position.page_increment(),
                    gtk4::gdk::Key::Page_Up => -position.page_increment(),
                    _ => return glib::Propagation::Proceed,
                };
                position.set_value(position.value() + page);
                glib::Propagation::Stop
            });
            window.add_controller(keys);
            column.append(&scroll);
            column.append(&answers);
            window.set_child(Some(&column));
        }
        if raise {
            window.present();
        }
        if let Some(button) = open.footer.control(welcome::initial_focus(footer.root())) {
            let changed = window.default_widget().as_ref() != Some(&button);
            if changed {
                // Also behind another window: Enter must work when the person comes back.
                window.set_default_widget(Some(&button));
            }
            if raise || (changed && restore_focus) {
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
        use tessera_ui::preferences::pages::dialogs::{
            behavior, confirm_button_id, default_button,
        };
        let buttons = [cancel, confirm];
        let button_index = |id| {
            buttons
                .iter()
                .position(|node| node.id == id)
                .map_or(-1, |index| index as i32)
        };
        let behavior = behavior(tree).expect("the consent node declares dialog behavior");
        let confirm_index = button_index(confirm_button_id(&tree.id));
        let dialog = gtk4::AlertDialog::builder()
            .modal(behavior.modal)
            .message(title(tree))
            .detail(title(body))
            .buttons(buttons.map(title))
            .default_button(default_button(tree).map_or(-1, button_index))
            .cancel_button(behavior.escape.map_or(-1, button_index))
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
                if !this.install.borrow_mut().answer(
                    &services.current(),
                    answer.is_ok_and(|index| index == confirm_index),
                ) {
                    return;
                }
                this.show(&services, &look, false);
                let owner = owner.clone();
                let services = services.clone();
                let look = look.clone();
                glib::timeout_add_local(tessera_ui::application::GTK_WELCOME_POLL, move || {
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

#[cfg(test)]
mod margins;
#[cfg(test)]
mod tests;
