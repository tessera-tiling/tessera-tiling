// SPDX-License-Identifier: GPL-3.0-or-later
//! Leaving the Rules page ends the pick by click its editor armed.

use super::*;
use tessera_ui::preferences::pages::driver::PreferencesPage;

fn picking_page(picker: &Rc<Picker>) -> Rig<RulesPageState> {
    let (mut state, _) = Session {
        picker: Some(Rc::clone(picker)),
        ..Session::default()
    }
    .page();
    new_rule(&mut state);
    state.begin_pick(Box::new(|_| {}));
    state
}

#[test]
fn leaving_during_a_pick_cancels_it_once() {
    let picker = Rc::new(Picker::default());
    let mut state = picking_page(&picker);

    PreferencesPage::leave(&mut state.page);
    assert!(picker.cancelled.get(), "the armed pick ends");

    picker.cancelled.set(false);
    PreferencesPage::leave(&mut state.page);
    assert!(!picker.cancelled.get(), "a second leave cancels nothing");
}

#[test]
fn leaving_without_a_pick_cancels_nothing() {
    let picker = Rc::new(Picker::default());
    let (mut state, _) = Session {
        picker: Some(Rc::clone(&picker)),
        ..Session::default()
    }
    .page();
    PreferencesPage::leave(&mut state.page);
    new_rule(&mut state);
    PreferencesPage::leave(&mut state.page);
    assert!(!picker.cancelled.get());
}

#[test]
fn leaving_after_a_pick_that_could_not_start_cancels_nothing() {
    let picker = Rc::new(Picker::default());
    picker.refuse.set(true);
    let mut state = picking_page(&picker);
    PreferencesPage::leave(&mut state.page);
    assert!(!picker.cancelled.get());
}
