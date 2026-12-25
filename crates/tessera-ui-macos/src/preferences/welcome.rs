// SPDX-License-Identifier: GPL-3.0-or-later
use super::PrefsController;
use crate::peers::AppKitFactory;
use objc2::{MainThreadMarker, MainThreadOnly, Message, rc::Retained};
use objc2_app_kit::{NSButton, NSScreen, NSWindow};
use std::{rc::Rc, sync::Arc};
use tessera_ui::preferences::{
    PreferencesChange as Change, WelcomePress, pages::state::Escape, welcome,
};
use tessera_ui::toolkit::{
    component::{Tree, TreeNode},
    event::UiEvent,
    id::NodeId,
    realize::{Placement, Realizer},
};

pub(super) struct Surface {
    window: Retained<NSWindow>,
    body: Realizer<AppKitFactory>,
}

impl PrefsController {
    /// One press asks the system for the permission. An open first window then says what to do
    /// in System Settings; it is drawn after the press, which one of its buttons can hold.
    pub(crate) fn ask_permission(self: &Rc<Self>) {
        self.app.ask_permission();
        let this = Rc::clone(self);
        crate::platform::runloop::once_after(
            std::time::Duration::ZERO,
            Box::new(move || {
                this.welcome(false);
            }),
        );
    }

    pub(crate) fn welcome(self: &Rc<Self>, open: bool) -> bool {
        let model = (self.host.snapshot)();
        let asked = {
            let mut permission = self.host.permission.borrow_mut();
            permission.set_waiting(model.welcome.is_some());
            permission.page().asked()
        };
        let Some(root) = welcome::permission_tree(&model, asked) else {
            if let Some(shown) = self.welcome.borrow_mut().take() {
                shown.window.orderOut(None);
                crate::preferences::widgets::sync_activation_policy(
                    shown.window.mtm(),
                    Some(&shown.window),
                    None,
                );
            }
            return false;
        };
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let tree = Tree::of(root);
        let mut slot = self.welcome.borrow_mut();
        if slot.is_none() && !open {
            return false;
        }
        if slot.is_none() {
            let weak = Rc::downgrade(self);
            let escape = weak.clone();
            let factory = AppKitFactory::new(
                mtm,
                Arc::new(tessera_ui::UnsupportedOpener),
                Rc::new(move |event| {
                    if let UiEvent::Control { node, input } = event
                        && let Some(this) = weak.upgrade()
                        && let Some(state) = (this.host.snapshot)().welcome
                        && let Some(action) = welcome::event(state, &node, input)
                    {
                        match action {
                            welcome::Action::Change(c) => {
                                let _ = (this.host.on_change)(c);
                            }
                            welcome::Action::AskPermission => this.ask_permission(),
                        }
                    }
                }),
            )
            .with_localizer(model.localizer().into())
            .with_escape(Rc::new(move || {
                if let Some(this) = escape.upgrade() {
                    let _ = (this.host.on_change)(Change::PressWelcome(WelcomePress::Closed));
                }
                Escape::Closed
            }));
            let mut body = Realizer::new(factory);
            if body
                .realize(
                    &tree,
                    &model.drawn,
                    &model.localizer(),
                    Placement::Containers,
                )
                .is_err()
            {
                return false;
            }
            let Some(window) = body.factory().peers().iter().find_map(|peer| {
                peer.object
                    .as_ref()?
                    .downcast_ref::<NSWindow>()
                    .map(|w| w.retain())
            }) else {
                return false;
            };
            if let Some(screen) = NSScreen::mainScreen(mtm) {
                let mut size = screen.visibleFrame().size;
                size.width = size.width.min(f64::from(welcome::WIDTH));
                size.height -= 48.;
                crate::preferences::widgets::fit_over_footer(&window, &tree.root().layout, size);
            }
            window.setTitle(&objc2_foundation::NSString::from_str(
                &model.localizer().text(tessera_i18n::ids::UI_WELCOME_TITLE),
            ));
            window.setBackgroundColor(Some(&crate::preferences::widgets::page_color(&model.drawn)));
            window.center();
            *slot = Some(Surface { window, body });
            let _ = (self.host.on_change)(Change::WelcomeShown);
        } else if let Some(shown) = slot.as_mut() {
            let _ = shown.body.realize(
                &tree,
                &model.drawn,
                &model.localizer(),
                Placement::Containers,
            );
        }
        if let Some(shown) = slot.as_ref() {
            let Some(footer) = tree.get(&welcome::footer()) else {
                return false;
            };
            assign_return(footer, |id, key| {
                if let Some(view) = shown.body.factory().view_of(id)
                    && let Some(button) = view.downcast_ref::<NSButton>()
                {
                    button.setKeyEquivalent(&objc2_foundation::NSString::from_str(key));
                }
            });
            if open {
                // A menu bar application is not active at its start: only ordering the
                // window leaves it behind the windows of other applications.
                if welcome::PRESENTATION.activates() {
                    crate::preferences::widgets::bring_to_front(&shown.window);
                }
                if let Some(main) = shown.body.factory().view_of(welcome::initial_focus(footer)) {
                    shown.window.makeFirstResponder(Some(&main));
                }
            }
        }
        true
    }
}

fn assign_return(footer: &TreeNode, mut assign: impl FnMut(&NodeId, &'static str)) {
    let default = welcome::initial_focus(footer);
    for button in &footer.children {
        assign(&button.id, if &button.id == default { "\r" } else { "" });
    }
}

#[test]
fn welcome_window_return_tracks_refresh_and_reopen() {
    let mut model = tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    let mut keys = std::collections::HashMap::new();
    for can_arrange in [false, true, true, false] {
        model.welcome = Some(tessera_ui::preferences::Welcome {
            can_arrange,
            needs_permission: false,
            start_at_login: Some(false),
        });
        let root = welcome::tree(&model).unwrap();
        let footer = root.children.last().unwrap().children.last().unwrap();
        assign_return(footer, |id, key| {
            keys.insert(id.clone(), key);
        });
        assert_eq!(keys.values().filter(|key| **key == "\r").count(), 1);
        assert_eq!(keys[welcome::initial_focus(footer)], "\r");
    }
}
