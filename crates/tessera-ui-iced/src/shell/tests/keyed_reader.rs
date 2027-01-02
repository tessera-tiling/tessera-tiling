// SPDX-License-Identifier: GPL-3.0-or-later
//! The window driven by its keys, read through the tree the accessibility adapter gets.

use std::cell::RefCell;
use std::rc::Rc;

use accesskit::{Node, Toggled};
use iced::futures::{StreamExt as _, executor::block_on};
use iced::keyboard::{Modifiers, key::Named};
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::rules;
use tessera_ui::toolkit::component::{NodeState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui_test_support::conformance::{
    KeyedReader, ReadValue, area_rules, assert_changed_values_are_read, assert_moved_rule_is_heard,
    assert_rule_result_is_heard,
};
use tessera_ui_test_support::test_support::keeping_session::KeepingSession;

use super::super::{events::order_key, focus::landing};
use super::*;
use crate::input::IcedInput;
use crate::preferences::{Host, Services, content_id, window_id};
use crate::surface_draw::Widget;

const PAGE: u64 = crate::runtime::PREFERENCES_PANE;
const SHEET: u64 = PAGE + 1;

struct Reader {
    host: Host,
    panes: Rc<RefCell<Panes>>,
    /// The node the core last gave the keyboard.
    named: Rc<RefCell<Option<NodeId>>>,
}

impl Reader {
    fn new() -> Self {
        let panes = Rc::new(RefCell::new(Panes::default()));
        let paint = |panes: &Rc<RefCell<Panes>>, key: u64, parent: Option<u64>| {
            let panes = Rc::clone(panes);
            move |items: Vec<Item>, (width, height): (u32, u32), dark: bool| {
                let mut panes = panes.borrow_mut();
                let size = size(width as f32, height as f32);
                if panes.show(key, parent, size, dark, items).is_none() {
                    panes.opened(key, window::Id::unique());
                }
            }
        };
        let page = paint(&panes, PAGE, None);
        let sheet = paint(&panes, SHEET, Some(PAGE));
        let shown = Rc::clone(&panes);
        let named = Rc::new(RefCell::new(None));
        let asked = Rc::clone(&named);
        let services = Services {
            focus: Box::new(move |node| *asked.borrow_mut() = Some(node)),
            raise: Box::new(|| {}),
            copy: Box::new(|_| {}),
            run: Box::new(|_| {}),
            paint_dialog: Rc::new(move |painted, dark| match painted {
                Some((items, size)) => sheet(items, size, dark),
                None => {
                    shown.borrow_mut().close(SHEET);
                }
            }),
            after: Box::new(|_, _| {}),
            wake: Rc::new(|| {}),
        };
        let platform = tessera_ui::Platform::Linux;
        let session = KeepingSession::new(platform);
        let (saved, read, windows) = (session.clone(), session.clone(), session);
        let session = WindowSession::new(
            Rc::new(Localizer::with_locale("en")),
            Rc::new(move |change| saved.save(change)),
            Rc::new(move || read.model()),
            NoticesState::new(window_id(), content_id(), true, false),
        )
        .with_open_windows(Rc::new(move || windows.windows()));
        let mut host = Host::new(
            session,
            DrawnValues::DEFAULT,
            Box::new(page),
            Box::new(|| {}),
            services,
        );
        host.resized(1120, 900);
        Self { host, panes, named }
    }

    /// Runs `ask` on the pane that has the keyboard: the sheet while it is open.
    fn top<T>(&self, ask: impl FnOnce(&mut Scene, window::Id) -> T) -> T {
        let mut panes = self.panes.borrow_mut();
        let key = if panes.scenes.contains_key(&SHEET) {
            SHEET
        } else {
            PAGE
        };
        let scene = panes.scenes.get_mut(&key).expect("a page is painted");
        let window = scene.window.expect("the pane has its window");
        ask(scene, window)
    }

    fn press(&mut self, key: Named) {
        let task = self.top(|scene, window| scene.key(window, key, false));
        let Some(actions) = iced_runtime::task::into_stream(task) else {
            return;
        };
        for action in block_on(actions.collect::<Vec<_>>()) {
            if let iced_runtime::Action::Output(Message::Control(_, msg)) = action {
                self.report(msg);
            }
        }
    }

    /// Hands the host what a control reports, as the turn of the loop does.
    fn report(&mut self, Msg(node, input): Msg) {
        self.host.event(crate::input::to_neutral(&node, input));
        self.host.tick();
    }

    /// Presses Tab until `id` has the keyboard.
    fn focus(&mut self, id: &NodeId) {
        let stops = self.top(|scene, _| scene.items.len());
        for _ in 0..=stops {
            if self.top(|scene, _| scene.focus.as_ref() == Some(id)) {
                return;
            }
            self.press(Named::Tab);
        }
        panic!("Tab never reaches {id}");
    }

    /// The accessible node of `id`.
    fn node(&self, id: &NodeId) -> Option<Node> {
        let nodes = self.top(|scene, _| scene.tree().nodes);
        let wanted = a11y::node_id(id);
        nodes
            .into_iter()
            .find_map(|(id, node)| (id == wanted).then_some(node))
    }
}

impl KeyedReader for Reader {
    fn show(&mut self, section: SectionId) {
        self.host.open(section);
    }

    fn add_rule(&mut self) {
        let add = rules::new_id(&rules::page_id(&content_id()));
        self.focus(&add);
        self.press(Named::Space);
    }

    fn tree(&self) -> Tree {
        self.host.shown_tree()
    }

    fn change(&mut self, node: &TreeNode, typed: &str) {
        self.focus(&node.id);
        let last = match &node.state {
            NodeState::Number(number) => number.value >= number.high,
            _ => false,
        };
        let widget = self.top(|scene, _| {
            let item = scene.items.iter().find(|item| item.id == node.id);
            item.expect("the control is painted").widget.clone()
        });
        match widget {
            // The native field of iced reports its whole text.
            Widget::Entry { .. } => {
                self.report(Msg(node.id.clone(), IcedInput::Text(typed.to_owned())));
            }
            Widget::Choice { .. } => self.press(Named::ArrowDown),
            Widget::Slider { .. } if last => self.press(Named::ArrowLeft),
            Widget::Slider { .. } => self.press(Named::ArrowRight),
            Widget::Stepper { .. } if last => self.press(Named::ArrowDown),
            Widget::Stepper { .. } => self.press(Named::ArrowUp),
            _ => self.press(Named::Space),
        }
    }

    fn move_later(&mut self, row: &TreeNode) {
        let node = self
            .top(|scene, _| landing(&scene.items, &row.id).cloned())
            .expect("a control in the rule");
        self.focus(&node);
        let arrow = order_key(Named::ArrowDown, Modifiers::ALT).expect("Alt+Down moves a row");
        self.host.event(UiEvent::Reorder { node, arrow });
        self.host.tick();
        if let Some(node) = self.named.take() {
            self.top(|scene, _| scene.focus = landing(&scene.items, &node).cloned());
        }
    }

    fn value(&self, id: &NodeId) -> Option<ReadValue> {
        let node = self.node(id)?;
        if let Some(on) = node.toggled() {
            return Some(ReadValue::On(on == Toggled::True));
        }
        if let Some(number) = node.numeric_value() {
            return Some(ReadValue::Number(number as u32));
        }
        node.value().map(|text| ReadValue::Text(text.to_owned()))
    }

    fn heard(&mut self) -> Vec<String> {
        let panes = self.panes.borrow();
        let nodes = panes.scenes.values().flat_map(|scene| scene.tree().nodes);
        nodes
            .filter(|(_, node)| node.live().is_some())
            .filter_map(|(_, node)| node.label().or(node.value()).map(str::to_owned))
            .collect()
    }

    fn focused(&self) -> Option<NodeId> {
        // A row takes no keyboard itself: it has it while one of its controls has.
        let held = self.top(|scene, _| scene.focus.clone())?;
        let tree = self.tree();
        let row = area_rules(&tree)
            .into_iter()
            .find(|row| held.is_under(&row.id));
        Some(row.map_or(held, |row| row.id.clone()))
    }
}

/// Red when a control keeps its old value for a reader after the keys changed it, or gives none.
#[test]
fn a_reader_hears_the_new_value_of_a_control() {
    assert_changed_values_are_read(&mut Reader::new(), &Localizer::with_locale("en"));
}

/// Red when the result of the rule tester is no live text.
#[test]
fn a_reader_hears_the_result_of_the_rule_tester() {
    assert_rule_result_is_heard(&mut Reader::new(), &Localizer::with_locale("en"));
}

/// Red when Alt+Down on an area rule is not heard, leaves the rule without the keyboard, or says
/// nothing on the last one.
#[test]
fn a_reader_hears_the_new_place_of_a_moved_rule() {
    assert_moved_rule_is_heard(&mut Reader::new(), &Localizer::with_locale("en"));
}
