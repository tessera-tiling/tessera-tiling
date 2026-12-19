// SPDX-License-Identifier: GPL-3.0-or-later
//! A question dialog comes only from the tree `DialogsState` declares (`pages/dialogs.rs`): the Qt
//! factory realizes its node as a dialog peer, the buttons are the tree's own nodes, and a press
//! on one reaches the state once. The peers hold no Qt type, so this runs offscreen like
//! `peer_factory`; the Kirigami prompt that draws the node is covered by `components::dialogs`.

use std::cell::RefCell;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::dialogs::{
    DialogRequest, DialogResult, DialogsState, behavior, question_id, window_id,
};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_qt::peers::factory::QtFactory;
use tessera_ui_qt::profile::QtProfile;

/// "Restore layouts?" open in a state and realized by the Qt factory, the way the page's bridge
/// does it. `pressed` holds the node a peer reported last, `changes` what the session was asked.
struct Asked {
    state: DialogsState,
    realizer: Realizer<QtFactory>,
    pressed: Rc<RefCell<Option<NodeId>>>,
    root: NodeId,
}

impl Asked {
    fn open() -> Self {
        let mut state = DialogsState::new();
        state
            .open(DialogRequest::ResetLayouts)
            .expect("nothing else is open");
        let pressed = Rc::new(RefCell::new(None));
        let held = Rc::clone(&pressed);
        let mut realizer = Realizer::new(QtFactory::new(Rc::new(move |event| {
            if let UiEvent::Control { node, .. } = event {
                *held.borrow_mut() = Some(node);
            }
        })));
        let tree = state.tree().expect("the question is open");
        realizer
            .realize(
                tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("a question realizes with container placement");
        Self {
            state,
            realizer,
            pressed,
            root: question_id(&window_id(), "reset-layouts"),
        }
    }

    /// The reader presses `name`: the peer reports it and the state answers, as the bridge does.
    fn press(&mut self, name: &'static str) -> DialogResult {
        self.realizer
            .factory()
            .send(&self.root.child(name), Edit::Press);
        let node = self
            .pressed
            .borrow_mut()
            .take()
            .expect("the peer reported the press");
        self.state.on_event(&node, Edit::Press)
    }
}

crate::support::qt_tests! {
    /// The question is one dialog peer of the tree's own id, with the tree's three parts under it
    /// in the tree's order.
    fn a_question_of_the_tree_is_a_dialog_peer_with_its_buttons() {
        let asked = Asked::open();
        assert_eq!(asked.state.tree().map(|tree| &tree.root().id), Some(&asked.root));
        let inventory = asked.realizer.factory().inventory();
        let root = &inventory[&asked.root];
        assert_eq!(root.kind, NodeKind::Question);
        assert_eq!(root.role, QtProfile::role(NodeKind::Question));
        let mut parts: Vec<_> = inventory
            .values()
            .filter(|record| record.parent.as_ref() == Some(&asked.root))
            .map(|record| (record.index, record.kind))
            .collect();
        parts.sort_by_key(|part| part.0);
        assert_eq!(
            parts.iter().map(|part| part.1).collect::<Vec<_>>(),
            [NodeKind::Note, NodeKind::Button, NodeKind::Button]
        );
    }

    /// A press on `confirm` reaches the state once: the session gets one change, the question is
    /// gone, and a second press on the same node does nothing.
    fn the_answer_of_a_question_reaches_the_state_once() {
        let mut asked = Asked::open();
        assert!(matches!(
            asked.press("confirm"),
            DialogResult::Submit(PreferencesChange::ResetLayouts)
        ));
        assert!(!asked.state.is_open(), "the answered question stays open");

        // The bridge drops the realizer once the tree is gone; before that a stray press on the
        // old peer still reports, and the state ignores it.
        assert!(matches!(asked.press("confirm"), DialogResult::Unchanged));
    }

    /// Cancel closes the question and asks the session for nothing.
    fn cancelling_a_question_asks_the_session_for_nothing() {
        let mut asked = Asked::open();
        assert!(matches!(asked.press("cancel"), DialogResult::Closed));
        assert!(!asked.state.is_open());
    }

    /// Escape on a question is the press of the button the core declares for it
    /// (`DialogBehavior::escape`): the peer reports that press and the state closes the question
    /// and asks the session for nothing. The library closes nothing itself.
    fn escape_presses_the_button_the_core_declares_and_the_state_closes_the_question() {
        let mut asked = Asked::open();
        let declared = behavior(asked.state.tree().expect("the question is open").root())
            .expect("a question declares how it acts as a window");
        assert!(declared.modal && !declared.resizable);
        let escape = declared.escape.expect("a question declares its Escape");
        assert_eq!(escape, asked.root.child("cancel"));

        asked.realizer.factory().send(&escape, Edit::Press);
        let pressed = asked
            .pressed
            .borrow_mut()
            .take()
            .expect("the peer reported the press");
        assert_eq!(pressed, escape);
        assert!(asked.state.is_open(), "the peer closed the question itself");
        assert!(matches!(
            asked.state.on_event(&pressed, Edit::Press),
            DialogResult::Closed
        ));
        assert!(!asked.state.is_open());
    }
}
