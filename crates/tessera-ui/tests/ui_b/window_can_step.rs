// SPDX-License-Identifier: GPL-3.0-or-later
//! The window answers whether a number can move for each of its two buttons while a library draws
//! the page.

use std::cell::Cell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{WindowController, WindowInput};
use tessera_ui::preferences::{PreferencesModel, SessionTerms, WindowSession};
use tessera_ui::toolkit::component::{NodeKind, NodeState};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui_test_support::assert_eq;

struct Kinds;

impl Profile for Kinds {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

#[test]
fn a_number_steps_to_its_limits_and_the_answer_reads_no_session() {
    let words = Rc::new(Localizer::with_locale("en"));
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let notices = || NoticesState::new(window.clone(), content.clone(), true, false);
    let model = PreferencesModel::new(&words);
    let reads = Rc::new(Cell::new(0));
    let counted = Rc::clone(&reads);
    let session = WindowSession::new(
        Rc::clone(&words),
        Rc::new(|_| Ok(())),
        Rc::new(move || {
            counted.set(counted.get() + 1);
            model.clone()
        }),
        notices(),
    );
    let pages = PageSet::<Kinds>::new(session, window.clone(), content.clone());
    let mut controller = WindowController::new(notices(), SessionTerms::default(), words)
        .with_pages(Box::new(pages));
    let mut host = Vec::new();
    controller.handle(WindowInput::Open { page: None }, &mut host);
    controller.handle(WindowInput::SectionPicked(SectionId::Layouts), &mut host);

    let page = controller.finished_page().expect("the page opens");
    let numbers: Vec<_> = page
        .nodes()
        .filter_map(|node| match &node.state {
            NodeState::Number(number) => Some((node, number)),
            _ => None,
        })
        .collect();
    assert!(!numbers.is_empty(), "the page has numbers");
    reads.set(0);
    for (node, number) in numbers {
        let id = node.id.to_string();
        for typed in [number.low, number.high] {
            let steps = [-1, 1].map(|by| controller.can_step(&id, by, &typed.to_string()));
            let expected = [typed > number.low, typed < number.high].map(|on| on && node.enabled);
            assert_eq!(steps, expected, "{id} at {typed}");
        }
    }
    assert!(
        !controller.can_step(&page.root().id.to_string(), 1, "1"),
        "a page is no number"
    );
    assert_eq!(reads.get(), 0, "reads of the session");
}
