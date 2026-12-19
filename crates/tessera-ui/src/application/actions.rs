// SPDX-License-Identifier: GPL-3.0-or-later
//! Named actions the composition root registers and the shell triggers.

use std::cell::RefCell;
use std::rc::Rc;

/// The named actions of an application: registered by the composition root, run by
/// the shell (a menu entry, a second launch).
pub trait ActionBus {
    fn activate_action(&self, name: &str);
    fn add_action(&self, name: &str, callback: Rc<dyn Fn()>);
    fn has_action(&self, name: &str) -> bool;
}

type Callback = Rc<dyn Fn()>;

/// Named actions and activation listeners of a runtime, shared by the native
/// toolkits. A callback may register actions or listeners itself: no registry
/// borrow is held while one runs.
#[derive(Default)]
pub struct ActionRegistry {
    actions: RefCell<Vec<(String, Callback)>>,
    activations: RefCell<Vec<Callback>>,
}

impl ActionRegistry {
    /// Registers `callback` under `name`, replacing an earlier one.
    pub fn add(&self, name: &str, callback: Rc<dyn Fn()>) {
        let mut actions = self.actions.borrow_mut();
        if let Some(slot) = actions.iter_mut().find(|(existing, _)| existing == name) {
            slot.1 = callback;
        } else {
            actions.push((name.to_owned(), callback));
        }
    }

    /// Whether an action named `name` is registered.
    pub fn has(&self, name: &str) -> bool {
        self.actions
            .borrow()
            .iter()
            .any(|(existing, _)| existing == name)
    }

    /// Runs the action `name` if registered; an unknown name does nothing.
    pub fn run(&self, name: &str) {
        let found = self
            .actions
            .borrow()
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, callback)| Rc::clone(callback));
        if let Some(callback) = found {
            callback();
        }
    }

    /// Adds a listener run by every [`Self::activate`].
    pub fn connect(&self, callback: Rc<dyn Fn()>) {
        self.activations.borrow_mut().push(callback);
    }

    /// Runs every activation listener, in connection order.
    pub fn activate(&self) {
        let callbacks = self.activations.borrow().clone();
        for callback in callbacks {
            callback();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ActionRegistry;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn a_callback_may_register_actions_and_listeners_while_it_runs() {
        let registry = Rc::new(ActionRegistry::default());
        let opened = Rc::new(Cell::new(0));
        let listened = Rc::new(Cell::new(0));
        registry.add("open", {
            let registry = Rc::clone(&registry);
            let opened = Rc::clone(&opened);
            let listened = Rc::clone(&listened);
            Rc::new(move || {
                opened.set(opened.get() + 1);
                registry.add("late", Rc::new(|| {}));
                let listened = Rc::clone(&listened);
                registry.connect(Rc::new(move || listened.set(listened.get() + 1)));
            })
        });
        registry.run("open");
        registry.run("absent");
        assert_eq!(opened.get(), 1);
        assert!(registry.has("late"));
        registry.activate();
        assert_eq!(listened.get(), 1);
    }

    #[test]
    fn adding_under_a_known_name_replaces_the_callback() {
        let registry = ActionRegistry::default();
        let hits = Rc::new(Cell::new(0));
        registry.add("a", Rc::new(|| {}));
        let seen = Rc::clone(&hits);
        registry.add("a", Rc::new(move || seen.set(seen.get() + 1)));
        registry.run("a");
        assert_eq!(hits.get(), 1);
    }
}
