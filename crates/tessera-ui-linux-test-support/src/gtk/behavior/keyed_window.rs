// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window as the suite of the edits by keyboard drives it: real key events, and
//! the values its widgets give an assistive technology.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::{Platform, SectionId};
use tessera_ui_gtk_toolkit::preferences::{GtkLook, NativeWindow, PreferencesServices};
use tessera_ui_test_support::conformance::{KeyedReader, ReadValue, model_value};
use tessera_ui_test_support::test_support::keeping_session::KeepingSession;

use super::super::atspi::Announcements;
use super::super::{
    KeyboardInput, accessible_has_state, accessible_number, accessible_state_is, ancestors,
    find_typed, is_shown, open_rule_form, wait_until,
};
use super::{descendants, settle_layout};

/// The window of a look over a session that saves its changes. It needs the accessibility
/// registry: see [`registry_or_unrun`](super::super::atspi::registry_or_unrun).
pub struct KeyedWindow {
    native: NativeWindow,
    announced: Announcements,
    words: Localizer,
}

impl KeyedWindow {
    #[must_use]
    pub fn new(app: &gtk4::Application, look: Rc<dyn GtkLook>) -> Self {
        let session = KeepingSession::new(Platform::Linux);
        let (read, windows) = (session.clone(), session.clone());
        let services = PreferencesServices::new(
            Rc::new(move || read.model()),
            Rc::new(move |change| session.save(change)),
        )
        .with_open_windows(Rc::new(move || windows.windows()));
        let native = NativeWindow::new(app, look, &services);
        native.open(None);
        settle_layout();
        Self {
            native,
            announced: Announcements::listen(),
            words: Localizer::with_locale("en"),
        }
    }

    fn window(&self) -> gtk4::ApplicationWindow {
        self.native.window().expect("the window is open")
    }

    fn control(&self, id: &NodeId) -> gtk4::Widget {
        self.native
            .control(id)
            .unwrap_or_else(|| panic!("{id} has no control"))
    }

    /// Gives the control of `id` the keyboard, and the route its keys take.
    fn focus(&self, id: &NodeId) -> KeyboardInput {
        let control = self.control(id);
        assert!(
            control.grab_focus() || control.child_focus(gtk4::DirectionType::TabForward),
            "{id} takes no focus"
        );
        KeyboardInput::new(&toplevel(&control))
    }

    /// Picks another colour of the palette in the dialog of the toolkit.
    fn pick_color(&self, keys: &KeyboardInput) {
        let main = self.window();
        keys.press("space");
        let mut dialog = None;
        assert!(
            wait_until(|| {
                dialog = gtk4::Window::list_toplevels()
                    .into_iter()
                    .filter_map(|window| window.downcast::<gtk4::Window>().ok())
                    .find(|window| {
                        window.is_mapped() && window != main.upcast_ref::<gtk4::Window>()
                    });
                dialog.is_some()
            }),
            "the button opens the colours"
        );
        let dialog = dialog.expect("the colours are open");
        let swatch = descendants(dialog.upcast_ref()).into_iter().find(|widget| {
            widget.type_().name() == "GtkColorSwatch"
                && widget.is_mapped()
                && !widget.state_flags().contains(gtk4::StateFlags::SELECTED)
        });
        assert!(
            swatch.is_some_and(|swatch| swatch.grab_focus()),
            "a colour takes the focus"
        );
        let keys = KeyboardInput::new(&dialog);
        keys.press("space");
        let confirm = dialog.default_widget().expect("the dialog has its answer");
        assert!(confirm.grab_focus(), "the answer takes the focus");
        keys.press("space");
    }
}

fn toplevel(widget: &gtk4::Widget) -> gtk4::Window {
    widget
        .root()
        .and_downcast()
        .expect("the control stands in a window")
}

/// The labels of `root` that show a text, in the order of the screen.
pub(super) fn drawn(root: &gtk4::Widget) -> impl Iterator<Item = gtk4::Label> {
    descendants(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
        .filter(|label| label.is_mapped() && !label.text().is_empty())
}

impl KeyedReader for KeyedWindow {
    fn show(&mut self, section: SectionId) {
        self.native.open(Some(section.id()));
        assert!(
            wait_until(|| self.native.section() == Some(section)),
            "{section:?} is on screen"
        );
        settle_layout();
    }

    fn add_rule(&mut self) {
        open_rule_form(&self.window());
    }

    fn tree(&self) -> Tree {
        self.native.tree().expect("the window shows a page")
    }

    fn change(&mut self, node: &TreeNode, typed: &str) {
        let before = model_value(node, &self.words);
        let keys = self.focus(&node.id);
        match (node.kind, &node.state) {
            (NodeKind::Switch, _) => keys.press("space"),
            (NodeKind::Color, _) => self.pick_color(&keys),
            (NodeKind::Choice, _) => {
                let last = node.selected.is_some_and(|at| at + 1 == node.options.len());
                keys.press("space");
                keys.press(if last { "Up" } else { "Down" });
                keys.press("Return");
            }
            (_, NodeState::Number(number)) => {
                keys.press(if number.value < number.high {
                    "Up"
                } else {
                    "Down"
                });
            }
            _ => {
                for letter in typed.chars() {
                    keys.press(&letter.to_string());
                }
            }
        }
        let now = || {
            let tree = self.tree();
            model_value(tree.get(&node.id)?, &self.words)
        };
        let typed = ReadValue::Text(typed.to_owned());
        assert!(
            wait_until(|| now().is_some_and(|now| {
                Some(&now) != before.as_ref() && (node.kind != NodeKind::Entry || now == typed)
            })),
            "the keys do not change {}: {:?}",
            node.id,
            now()
        );
        settle_layout();
    }

    fn move_later(&mut self, node: &TreeNode) {
        self.focus(&node.id).press("alt+Down");
        settle_layout();
    }

    fn value(&self, id: &NodeId) -> Option<ReadValue> {
        let control = self.native.control(id)?;
        let parts = descendants(&control);
        // GTK names a colour in words, so the colour itself is the one the button holds.
        if let Some(button) = find_typed::<gtk4::ColorDialogButton>(&control) {
            let color = button.rgba();
            let byte = |channel: f32| (channel * 255.0).round() as u8;
            let color = [color.red(), color.green(), color.blue()].map(byte);
            return Some(ReadValue::Text(tessera_ui::accent::to_hex(color)));
        }
        let checked = gtk4::AccessibleState::Checked;
        if let Some(switch) = parts
            .iter()
            .find(|part| accessible_has_state(*part, checked))
        {
            return Some(ReadValue::On(accessible_state_is(switch, checked, true)));
        }
        if let Some(number) = parts.iter().find_map(accessible_number) {
            return Some(ReadValue::Number(number.round() as u32));
        }
        if let Some(entry) = find_typed::<gtk4::Text>(&control) {
            let text = entry.text();
            // The box of a stepper is a text a reader hears as a number.
            return if matches!(self.tree().get(id)?.state, NodeState::Number(_)) {
                text.parse().ok().map(ReadValue::Number)
            } else {
                Some(ReadValue::Text(text.into()))
            };
        }
        // The row of a choice holds its title too, in a box of its own.
        let titled = |label: &gtk4::Label| {
            ancestors(label.upcast_ref())
                .take_while(|above| *above != control)
                .any(|above| above.has_css_class("title"))
        };
        drawn(&control)
            .find(|label| !label.has_css_class("title") && !titled(label))
            .map(|label| ReadValue::Text(label.text().into()))
    }

    fn heard(&mut self) -> Vec<String> {
        settle_layout();
        let statuses = descendants(self.window().upcast_ref())
            .into_iter()
            .filter(|widget| {
                is_shown(widget)
                    && matches!(
                        widget.accessible_role(),
                        gtk4::AccessibleRole::Status | gtk4::AccessibleRole::Alert
                    )
            })
            .map(|status| {
                let words: Vec<String> = drawn(&status).map(|label| label.text().into()).collect();
                words.join("\n")
            });
        let announced = self.announced.all().into_iter().map(|(text, _)| text);
        let heard = announced.chain(statuses).collect();
        self.announced.clear();
        heard
    }

    fn focused(&self) -> Option<NodeId> {
        let focus = gtk4::prelude::RootExt::focus(&self.window())?;
        self.tree()
            .nodes()
            .filter(|node| {
                self.native
                    .control(&node.id)
                    .is_some_and(|control| focus == control || focus.is_ancestor(&control))
            })
            .last()
            .map(|node| node.id.clone())
    }
}
