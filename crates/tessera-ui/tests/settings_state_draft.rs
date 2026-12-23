// SPDX-License-Identifier: GPL-3.0-or-later
//! A change the session could not write stays in the control that asked for it, and the failure
//! is still reported. The session is as it was, so the rows that depend on that value are too.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::SmartGapsMode;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, NodeState};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

use tessera_ui_test_support::test_support::session::Rig;
/// A profile that shows a choice of up to `LIMIT` options as radios, a longer one as a pop-up.
struct Few<const LIMIT: usize>;
type Plain = Few<{ usize::MAX }>;
type Popups = Few<0>;

impl<const LIMIT: usize> Profile for Few<LIMIT> {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = LIMIT;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn not_saved() -> ChangeFailure {
    ChangeFailure::NotSaved {
        message: "disk full".to_owned(),
        detail: "no space left".to_owned(),
    }
}

/// The Spacing page over a session that answers every change with `answer` and whose saved
/// model never changes.
fn appearance_state(answer: Result<(), ChangeFailure>) -> Rig<SettingsState<Plain>> {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.window_margins = false;
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model;
    let saved = PreferencesDraft::from_model(ui);
    let page = SettingsState::<Plain>::new(
        content(),
        SectionId::Spacing,
        Rc::new(localizer),
        Box::new(move || saved.clone()),
    )
    .expect("the page builds");
    Rig::new(page, move |_| answer.clone())
}

fn control(state: &SettingsState<Plain>, id: ControlId, kind: NodeKind) -> (NodeId, bool) {
    let node = state
        .tree()
        .nodes()
        .find(|node| node.kind == kind && node.id.key("row") == Some(id.id()))
        .unwrap_or_else(|| panic!("the page has a {kind:?} for {}", id.id()));
    (node.id.clone(), node.enabled)
}

#[test]
fn an_unsaved_value_of_a_switch_stays_and_moves_the_rows_that_depend_on_it() {
    let mut state = appearance_state(Err(not_saved()));
    let (margins, _) = control(&state, ControlId::OuterMargins, NodeKind::Switch);
    let (_, open) = control(&state, ControlId::SmartMargins, NodeKind::Switch);
    assert!(!open, "the smart switch starts off with the margins off");

    let effects = state.on_event(&margins, Edit::Toggle(true));

    assert_eq!(state.refusals(), [not_saved()]);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, PageEffect::RefreshControl(_)))
    );
    let shown = &state.tree().get(&margins).expect("the switch").state;
    assert_eq!(*shown, NodeState::Checked(true), "the value given stays");
    let (_, open) = control(&state, ControlId::SmartMargins, NodeKind::Switch);
    assert!(open, "the row follows the switch the page shows");
}

#[test]
fn a_change_the_session_refused_leaves_the_draft_as_it_was() {
    let failure = ChangeFailure::Rejected("no".to_owned());
    let mut state = appearance_state(Err(failure.clone()));
    let (margins, _) = control(&state, ControlId::OuterMargins, NodeKind::Switch);

    let effects = state.on_event(&margins, Edit::Toggle(true));

    assert_eq!(state.refusals(), [failure]);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        PageEffect::RefreshControl(node) if node == &margins
    )));
    let (_, open) = control(&state, ControlId::SmartMargins, NodeKind::Switch);
    assert!(!open, "a refused value moves nothing");
}

/// The Spacing page over a session whose saved model and whose answers the test sets.
struct Session {
    saved: Rc<RefCell<PreferencesModel>>,
    answer: Rc<RefCell<Result<(), ChangeFailure>>>,
}

fn spacing_page<P: Profile>() -> (Rig<SettingsState<P>>, Session) {
    let session = Session {
        saved: Rc::new(RefCell::new(PreferencesModel::new(
            &Localizer::with_locale("en"),
        ))),
        answer: Rc::new(RefCell::new(Err(not_saved()))),
    };
    let (saved, answer) = (Rc::clone(&session.saved), Rc::clone(&session.answer));
    let page = SettingsState::<P>::new(
        content(),
        SectionId::Spacing,
        Rc::new(Localizer::with_locale("en")),
        Box::new(move || {
            let mut ui = UiModel::for_locale("en");
            ui.preferences = saved.borrow().clone();
            PreferencesDraft::from_model(ui)
        }),
    )
    .expect("the page builds");
    let rig = Rig::new(page, move |_| answer.borrow().clone());
    (rig, session)
}

/// The option of "Smart gaps" the page shows as chosen: its radio or its place in the pop-up.
fn chosen_smart_gaps<P: Profile>(page: &SettingsState<P>) -> Option<usize> {
    let controls: Vec<_> = page
        .tree()
        .nodes()
        .filter(|node| node.id.key("row") == Some(ControlId::SmartGaps.id()))
        .collect();
    match controls.iter().find(|node| node.kind == NodeKind::Choice) {
        Some(choice) => choice.selected,
        None => {
            let radios: Vec<_> = controls
                .iter()
                .filter(|node| node.kind == NodeKind::Radio)
                .map(|node| node.state == NodeState::Checked(true))
                .collect();
            assert_eq!(
                radios.iter().filter(|on| **on).count(),
                1,
                "one radio is on"
            );
            radios.iter().position(|on| *on)
        }
    }
}

/// Picks the option `index` of "Smart gaps" the way the control of the profile reports it.
fn pick_smart_gaps<P: Profile>(page: &mut Rig<SettingsState<P>>, index: usize) {
    let (node, input) = {
        let of_kind = |kind| {
            page.tree()
                .nodes()
                .filter(move |node| {
                    node.kind == kind && node.id.key("row") == Some(ControlId::SmartGaps.id())
                })
                .map(|node| node.id.clone())
        };
        match of_kind(NodeKind::Choice).next() {
            Some(choice) => (choice, Edit::Choice(index)),
            None => (
                of_kind(NodeKind::Radio).nth(index).expect("the option"),
                Edit::Toggle(true),
            ),
        }
    };
    let _ = page.on_event(&node, input);
}

fn an_unsaved_choice_stays_until_its_retry_is_saved<P: Profile>() {
    let (mut page, session) = spacing_page::<P>();
    assert_eq!(chosen_smart_gaps(&page), Some(0), "smart gaps start off");

    pick_smart_gaps(&mut page, 1);

    assert_eq!(page.refusals(), [not_saved()]);
    assert_eq!(chosen_smart_gaps(&page), Some(1), "the picked choice stays");

    page.session_changed().expect("the page builds");
    assert_eq!(
        chosen_smart_gaps(&page),
        Some(1),
        "the saved value is still the old one"
    );

    let change = PreferencesChange::SetSmartGaps(SmartGapsMode::SingleTiled);
    let effects = page.change_answered(&change, &Err(not_saved()));
    assert!(effects.iter().all(|effect| *effect == PageEffect::Realize));
    assert_eq!(
        chosen_smart_gaps(&page),
        Some(1),
        "a retry that fails keeps it"
    );

    session.saved.borrow_mut().general.smart_gaps = SmartGapsMode::SingleTiled;
    let effects = page.change_answered(&change, &Ok(()));
    assert_eq!(effects, [PageEffect::Realize]);
    assert_eq!(
        chosen_smart_gaps(&page),
        Some(1),
        "the page shows the saved value"
    );

    session.saved.borrow_mut().general.smart_gaps = SmartGapsMode::Off;
    page.session_changed().expect("the page builds");
    assert_eq!(chosen_smart_gaps(&page), Some(0), "the kept input is gone");
}

#[test]
fn an_unsaved_value_of_a_radio_stays_until_its_retry_is_saved() {
    an_unsaved_choice_stays_until_its_retry_is_saved::<Plain>();
}

#[test]
fn an_unsaved_value_of_a_popup_stays_until_its_retry_is_saved() {
    an_unsaved_choice_stays_until_its_retry_is_saved::<Popups>();
}

#[test]
fn an_unsaved_value_gives_way_to_the_same_setting_changed_elsewhere() {
    let (mut page, session) = spacing_page::<Plain>();
    pick_smart_gaps(&mut page, 1);

    session.saved.borrow_mut().general.smart_gaps = SmartGapsMode::SingleOrZoomed;
    page.session_changed().expect("the page builds");

    assert_eq!(chosen_smart_gaps(&page), Some(2));
}

#[test]
fn an_unsaved_value_of_the_sides_switch_stays_and_its_retry_merges_the_sides() {
    let (mut page, _session) = spacing_page::<Plain>();
    let sides = tessera_ui::preferences::pages::spacing::sides_id(&content());
    let shown =
        |page: &SettingsState<Plain>| page.tree().get(&sides).expect("the switch").state.clone();
    let _ = page.on_event(&sides, Edit::Toggle(true));

    let _ = page.on_event(&sides, Edit::Toggle(false));

    assert_eq!(page.refusals(), [not_saved()]);
    assert_eq!(shown(&page), NodeState::Checked(false));
    assert!(
        page.sides(),
        "the four distances stay until the session takes one"
    );

    let top = PreferencesModel::new(&Localizer::with_locale("en"))
        .general
        .screen_padding
        .top;
    let _ = page.change_answered(&PreferencesChange::SetPadding(top), &Ok(()));
    assert!(
        !page.sides(),
        "the retry finishes what the switch asked for"
    );
    assert_eq!(shown(&page), NodeState::Checked(false));
}

#[test]
fn a_switch_that_was_saved_is_not_undone_by_an_unsaved_size() {
    let (mut page, session) = spacing_page::<Plain>();
    session.saved.borrow_mut().general.window_margins = true;
    page.session_changed().expect("the page builds");
    let (size, _) = control(&page, ControlId::TilingGap, NodeKind::Number);
    let _ = page.on_event(&size, Edit::Number(8));
    assert_eq!(page.refusals(), [not_saved()]);

    *session.answer.borrow_mut() = Ok(());
    session.saved.borrow_mut().general.window_margins = false;
    let (margins, _) = control(&page, ControlId::OuterMargins, NodeKind::Switch);
    let _ = page.on_event(&margins, Edit::Toggle(false));

    let shown = &page.tree().get(&margins).expect("the switch").state;
    assert_eq!(
        *shown,
        NodeState::Checked(false),
        "the page shows what was saved"
    );
}
