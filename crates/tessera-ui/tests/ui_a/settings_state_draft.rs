// SPDX-License-Identifier: GPL-3.0-or-later
//! A change the session could not write stays in the control that asked for it, and the failure
//! is still reported. The session is as it was, so the rows that depend on that value are too.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::{NotificationStyle, SmartGapsMode};
use tessera_ui::preferences::capture;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::preferences::{ChangeFailure, Margins, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TreeNode};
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

/// A session whose saved model and whose answers the test sets.
struct Session {
    saved: Rc<RefCell<PreferencesModel>>,
    answer: Rc<RefCell<Result<(), ChangeFailure>>>,
}

fn spacing_page<P: Profile>() -> (Rig<SettingsState<P>>, Session) {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    page_over(SectionId::Spacing, model)
}

/// The page `section` over a session that holds `model` and cannot write.
fn page_over<P: Profile>(
    section: SectionId,
    model: PreferencesModel,
) -> (Rig<SettingsState<P>>, Session) {
    let session = Session {
        saved: Rc::new(RefCell::new(model)),
        answer: Rc::new(RefCell::new(Err(not_saved()))),
    };
    let (saved, answer) = (Rc::clone(&session.saved), Rc::clone(&session.answer));
    let page = SettingsState::<P>::new(
        content(),
        section,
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

fn sides(top: u32) -> Margins {
    Margins {
        top,
        right: 5,
        bottom: 5,
        left: 5,
    }
}

/// The Spacing page with one distance per side, each saved as 5.
fn sides_page() -> (Rig<SettingsState<Plain>>, Session) {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.screen_padding = sides(5);
    let (mut page, session) = page_over(SectionId::Spacing, model);
    let _ = page.on_event(&sides_switch(), Edit::Toggle(true));
    (page, session)
}

fn sides_switch() -> NodeId {
    tessera_ui::preferences::pages::spacing::sides_id(&content())
}

fn set(page: &mut Rig<SettingsState<Plain>>, id: ControlId, value: u32) {
    let (node, _) = control(page, id, NodeKind::Number);
    let _ = page.on_event(&node, Edit::Number(value));
}

fn number(page: &SettingsState<Plain>, id: ControlId) -> u32 {
    let (node, _) = control(page, id, NodeKind::Number);
    match &page.tree().get(&node).expect("the field").state {
        NodeState::Number(number) => number.value,
        other => panic!("{other:?}"),
    }
}

/// The distances the page shows, as top, right, bottom and left.
fn distances(page: &SettingsState<Plain>) -> [u32; 4] {
    [
        ControlId::PaddingTop,
        ControlId::PaddingRight,
        ControlId::PaddingBottom,
        ControlId::PaddingLeft,
    ]
    .map(|side| number(page, side))
}

/// The change `input` on `node` asks the session for.
fn asked(page: &mut SettingsState<Plain>, node: &NodeId, input: Edit) -> Option<PreferencesChange> {
    let effects = page.on_event(node, input).expect("the page builds");
    effects.into_iter().find_map(|effect| match effect {
        PageEffect::Submit(change) => Some(change),
        _ => None,
    })
}

#[test]
fn an_unsaved_side_covers_no_other_side_the_session_changed() {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingLeft, 30);
    assert_eq!(page.refusals(), [not_saved()]);

    session.saved.borrow_mut().general.screen_padding = sides(10);
    page.session_changed().expect("the page builds");

    assert_eq!(distances(&page), [10, 5, 5, 30]);
    let (right, _) = control(&page, ControlId::PaddingRight, NodeKind::Number);
    let next = asked(&mut page.page, &right, Edit::Number(7));
    assert_eq!(
        next,
        Some(PreferencesChange::SetPaddingSides {
            top: 10,
            right: 7,
            bottom: 5,
            left: 30
        }),
        "the next change must not undo the distance at the top"
    );
}

#[test]
fn the_answer_to_its_retry_ends_an_unsaved_side_after_the_session_changed_another() {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingLeft, 30);
    session.saved.borrow_mut().general.screen_padding = sides(10);
    page.session_changed().expect("the page builds");

    // The band asks for the change as the page holds it by then.
    let retried = Margins {
        left: 30,
        ..sides(10)
    };
    session.saved.borrow_mut().general.screen_padding = retried;
    let change = PreferencesChange::SetPaddingSides {
        top: retried.top,
        right: retried.right,
        bottom: retried.bottom,
        left: retried.left,
    };
    let _ = page.change_answered(&change, &Ok(()));
    session.saved.borrow_mut().general.screen_padding = sides(5);
    page.session_changed().expect("the page builds");

    assert_eq!(distances(&page), [5, 5, 5, 5], "the kept input is gone");
}

#[test]
fn every_unsaved_side_stays_until_the_session_changes_that_side() {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingTop, 30);
    set(&mut page, ControlId::PaddingLeft, 12);
    set(&mut page, ControlId::PaddingRight, 7);
    assert_eq!(distances(&page), [30, 7, 5, 12]);

    session.saved.borrow_mut().general.screen_padding = sides(10);
    page.session_changed().expect("the page builds");

    assert_eq!(distances(&page), [10, 7, 5, 12]);
    let (bottom, _) = control(&page, ControlId::PaddingBottom, NodeKind::Number);
    let next = asked(&mut page.page, &bottom, Edit::Number(9));
    assert_eq!(
        next,
        Some(PreferencesChange::SetPaddingSides {
            top: 10,
            right: 7,
            bottom: 9,
            left: 12
        }),
        "the next change carries each side as the page shows it"
    );
}

#[test]
fn an_unsaved_size_does_not_turn_the_margins_on_again() {
    let (mut page, session) = spacing_page::<Plain>();
    session.saved.borrow_mut().general.window_margins = true;
    page.session_changed().expect("the page builds");
    set(&mut page, ControlId::TilingGap, 8);

    session.saved.borrow_mut().general.window_margins = false;
    page.session_changed().expect("the page builds");

    let (margins, _) = control(&page, ControlId::OuterMargins, NodeKind::Switch);
    let shown = &page.tree().get(&margins).expect("the switch").state;
    assert_eq!(*shown, NodeState::Checked(false));
}

/// The value each control of the rows shows; not whether the reader can set it.
fn values(page: &SettingsState<Plain>) -> BTreeMap<NodeId, (NodeState, Option<usize>)> {
    let holds_a_value = |node: &&TreeNode| {
        node.id.key("row").is_some()
            && matches!(
                node.kind,
                NodeKind::Switch | NodeKind::Radio | NodeKind::Choice | NodeKind::Number
            )
    };
    let nodes = page.tree().nodes().filter(holds_a_value);
    nodes
        .map(|node| (node.id.clone(), (node.state.clone(), node.selected)))
        .collect()
}

/// An input that gives the control `node` another value.
fn another_value(node: &TreeNode) -> Option<Edit> {
    match (node.kind, &node.state) {
        (NodeKind::Switch, NodeState::Checked(on)) => Some(Edit::Toggle(!on)),
        (NodeKind::Radio, NodeState::Checked(false)) => Some(Edit::Toggle(true)),
        (NodeKind::Choice, _) => {
            let next = node.selected.map_or(0, |at| at + 1);
            Some(Edit::Choice(next % node.options.len()))
        }
        (NodeKind::Number, NodeState::Number(number)) => {
            Some(Edit::Number(if number.value < number.high {
                number.value + 1
            } else {
                number.low
            }))
        }
        _ => None,
    }
}

/// Each value of a page is given by the user and not saved, and then the session changes each
/// other value of that page: the first stays, and the page shows the second as the session has it.
#[rstest::rstest]
#[case::application(SectionId::Application, false)]
#[case::spacing(SectionId::Spacing, false)]
#[case::spacing_by_side(SectionId::Spacing, true)]
#[case::mouse(SectionId::Mouse, false)]
fn an_unsaved_value_covers_no_other_value_of_its_page(
    #[case] section: SectionId,
    #[case] by_side: bool,
) {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.window_margins = true;
    model.general.window_margin_size = 5;
    model.general.screen_padding = sides(5);
    model.general.notification_style = NotificationStyle::Hud;
    let open = |model: &PreferencesModel| {
        let (mut page, session) = page_over::<Plain>(section, model.clone());
        if by_side {
            let _ = page.on_event(&sides_switch(), Edit::Toggle(true));
        }
        (page, session)
    };
    let kept_with = |change: &PreferencesChange| {
        let mut changed = model.clone();
        capture::keep(&mut changed, change);
        changed
    };
    let (page, _) = open(&model);
    let given: Vec<(NodeId, Edit, PreferencesModel)> = page
        .tree()
        .nodes()
        .filter(|node| node.enabled && node.id.key("row").is_some())
        .filter_map(|node| {
            let input = another_value(node)?;
            let change = asked(&mut open(&model).0.page, &node.id, input.clone())?;
            Some((node.id.clone(), input, kept_with(&change)))
        })
        .filter(|(_, _, changed)| *changed != model)
        .collect();
    assert!(given.len() > 3, "the page has {} values", given.len());

    for (own, input, _) in &given {
        for (other, _, changed) in &given {
            if own.key("row") == other.key("row") {
                continue;
            }
            let (mut page, session) = open(&model);
            let _ = page.on_event(own, input.clone());
            let kept = values(&page).remove(own);

            *session.saved.borrow_mut() = changed.clone();
            page.session_changed().expect("the page builds");

            let shown = values(&page);
            for (node, value) in values(&open(changed).0) {
                if node.key("row") != own.key("row")
                    && let Some(shown) = shown.get(&node)
                {
                    assert_eq!(*shown, value, "{own} covers {node} after {other} changed");
                }
            }
            if page.tree().get(own).is_some_and(|node| node.enabled) {
                assert_eq!(
                    shown.get(own),
                    kept.as_ref(),
                    "{own} is lost after {other} changed"
                );
            }
        }
    }
}

fn padding(sides: [u32; 4]) -> Margins {
    let [top, right, bottom, left] = sides;
    Margins {
        top,
        right,
        bottom,
        left,
    }
}

/// The file gets `sides` from somewhere else.
fn file_gets(page: &mut Rig<SettingsState<Plain>>, session: &Session, sides: [u32; 4]) {
    session.saved.borrow_mut().general.screen_padding = padding(sides);
    page.session_changed().expect("the page builds");
}

#[test]
fn a_retry_that_fails_again_covers_no_other_side() {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingLeft, 30);
    file_gets(&mut page, &session, [10, 5, 5, 5]);

    let retry = PreferencesChange::SetPaddingSides {
        top: 10,
        right: 5,
        bottom: 5,
        left: 30,
    };
    let _ = page.change_answered(&retry, &Err(not_saved()));

    assert_eq!(distances(&page), [10, 5, 5, 30]);
}

#[test]
fn escape_drops_the_last_side_and_not_the_one_before_it() {
    let (mut page, _session) = sides_page();
    set(&mut page, ControlId::PaddingTop, 30);
    set(&mut page, ControlId::PaddingLeft, 12);

    page.on_escape().expect("the page builds");
    assert_eq!(distances(&page), [30, 5, 5, 5]);
    page.on_escape().expect("the page builds");
    assert_eq!(distances(&page), [5; 4]);
}

#[test]
fn a_profile_between_two_unsaved_sides_shows_through() {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingLeft, 30);
    file_gets(&mut page, &session, [10, 5, 5, 5]);
    set(&mut page, ControlId::PaddingRight, 7);
    assert_eq!(distances(&page), [10, 7, 5, 30]);

    file_gets(&mut page, &session, [5; 4]);
    assert_eq!(distances(&page), [5, 7, 5, 30]);
    file_gets(&mut page, &session, [5, 5, 9, 5]);
    assert_eq!(distances(&page), [5, 7, 9, 30]);
}

#[test]
fn escape_on_a_size_and_its_switch_shows_the_file() {
    let (mut page, session) = sides_page();
    session.saved.borrow_mut().general.window_margins = false;
    page.session_changed().expect("the page builds");
    let (margins, _) = control(&page, ControlId::OuterMargins, NodeKind::Switch);
    let _ = page.on_event(&margins, Edit::Toggle(true));
    set(&mut page, ControlId::TilingGap, 8);

    page.on_escape().expect("the page builds");
    page.on_escape().expect("the page builds");

    let switch = &page.tree().get(&margins).expect("the switch").state;
    assert_eq!(*switch, NodeState::Checked(false));
}

#[test]
fn escape_on_a_side_given_twice_shows_the_file_and_not_the_first_value() {
    let (mut page, _session) = sides_page();
    set(&mut page, ControlId::PaddingTop, 30);
    set(&mut page, ControlId::PaddingLeft, 12);
    set(&mut page, ControlId::PaddingTop, 31);

    page.on_escape().expect("the page builds");
    assert_eq!(distances(&page), [5, 5, 5, 12]);
    page.on_escape().expect("the page builds");
    assert_eq!(distances(&page), [5; 4]);
}

#[test]
fn a_refused_side_shows_the_file_and_not_the_value_before_it() {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingTop, 30);
    set(&mut page, ControlId::PaddingLeft, 12);

    *session.answer.borrow_mut() = Err(ChangeFailure::Rejected("no".to_owned()));
    set(&mut page, ControlId::PaddingTop, 40);

    assert_eq!(distances(&page), [5, 5, 5, 12]);
}

#[rstest::rstest]
#[case::saved(Ok(()), [5; 4])]
#[case::not_saved(Err(not_saved()), [5; 4])]
#[case::refused(Err(ChangeFailure::Rejected("no".to_owned())), [5, 5, 5, 30])]
fn one_distance_takes_the_place_of_an_unsaved_side(
    #[case] answer: Result<(), ChangeFailure>,
    #[case] shown: [u32; 4],
) {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingLeft, 30);

    *session.answer.borrow_mut() = answer;
    let _ = page.on_event(&sides_switch(), Edit::Toggle(false));
    let _ = page.on_event(&sides_switch(), Edit::Toggle(true));

    assert_eq!(distances(&page), shown);
}

#[test]
fn an_unsaved_side_ends_with_the_change_that_saves_it() {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingLeft, 30);
    set(&mut page, ControlId::PaddingLeft, 31);

    *session.answer.borrow_mut() = Ok(());
    session.saved.borrow_mut().general.screen_padding = padding([5, 7, 5, 31]);
    set(&mut page, ControlId::PaddingRight, 7);
    assert_eq!(distances(&page), [5, 7, 5, 31]);

    file_gets(&mut page, &session, [5, 7, 5, 6]);
    assert_eq!(distances(&page), [5, 7, 5, 6]);
}

#[test]
fn a_saved_side_ends_the_one_distance_given_before_it() {
    let (mut page, session) = sides_page();
    set(&mut page, ControlId::PaddingTop, 3);
    let _ = page.on_event(&sides_switch(), Edit::Toggle(false));
    assert_eq!(distances(&page), [3; 4]);

    for side in &SIDES[..3] {
        set(&mut page, *side, 5);
    }
    *session.answer.borrow_mut() = Ok(());
    set(&mut page, SIDES[3], 5);

    assert_eq!(distances(&page), [5; 4]);
}

/// What the page Spacing must show, by the plainest rule: the file, and over it the value of each
/// control that was not saved, in the order they were given.
#[derive(Clone)]
struct Expected {
    file: PreferencesModel,
    unsaved: Vec<(NodeId, PreferencesChange, Own)>,
}

/// What one control sets.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Own {
    Margins(bool),
    Size(u32),
    Side(usize, u32),
    AllSides(u32),
}

const SIDES: [ControlId; 4] = [
    ControlId::PaddingTop,
    ControlId::PaddingRight,
    ControlId::PaddingBottom,
    ControlId::PaddingLeft,
];

/// The margins, their size and the four sides.
fn state_of(model: &PreferencesModel) -> (bool, u32, [u32; 4]) {
    let general = &model.general;
    let sides = general.screen_padding;
    (
        general.window_margins,
        general.window_margin_size,
        [sides.top, sides.right, sides.bottom, sides.left],
    )
}

impl Expected {
    fn shown(&self) -> (bool, u32, [u32; 4]) {
        let (mut on, mut size, mut sides) = state_of(&self.file);
        for (_, _, own) in &self.unsaved {
            match *own {
                Own::Margins(value) => on = value,
                Own::Size(value) => size = value,
                Own::Side(at, value) => sides[at] = value,
                Own::AllSides(value) => sides = [value; 4],
            }
        }
        (on, size, sides)
    }

    fn drop_input(&mut self, node: &NodeId) {
        self.unsaved.retain(|(id, _, _)| id != node);
    }

    /// The file holds `file` now: a value whose own setting changed gives way.
    fn file_is(&mut self, file: PreferencesModel) {
        let (was, is) = (state_of(&self.file), state_of(&file));
        self.file = file;
        self.unsaved.retain(|(_, _, own)| match *own {
            Own::Margins(_) => was.0 == is.0,
            Own::Size(_) => was.1 == is.1 && (is.0 || !was.0),
            Own::Side(at, _) => was.2[at] == is.2[at],
            Own::AllSides(_) => was.2 == is.2,
        });
        // The retry asks for the other sides as the session has them now.
        for (_, change, _) in &mut self.unsaved {
            if let PreferencesChange::SetPaddingSides {
                top,
                right,
                bottom,
                left,
            } = change
            {
                for (at, asked) in [top, right, bottom, left].into_iter().enumerate() {
                    if was.2[at] != is.2[at] {
                        *asked = is.2[at];
                    }
                }
            }
        }
    }

    fn answered(&mut self, given: (NodeId, PreferencesChange, Own), answer: Answer) {
        let (node, change, own) = given;
        let at = self.unsaved.iter().position(|(id, _, _)| *id == node);
        // A side that is saved takes the others with it, as the page showed them.
        let settles = match own {
            Own::AllSides(_) => answer != Answer::Refused,
            Own::Side(..) => answer == Answer::Saved,
            Own::Margins(_) | Own::Size(_) => false,
        };
        if settles {
            let older = at.unwrap_or(self.unsaved.len());
            let mut place = 0;
            self.unsaved.retain(|(_, _, own)| {
                place += 1;
                place > older || !matches!(own, Own::Side(..) | Own::AllSides(_))
            });
        }
        match answer {
            Answer::NotSaved => {
                if at.is_none() {
                    self.unsaved.push((node, change, own));
                }
            }
            Answer::Refused => self.drop_input(&node),
            Answer::Saved => {
                self.drop_input(&node);
                let mut file = self.file.clone();
                capture::keep(&mut file, &change);
                self.file_is(file);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    Saved,
    NotSaved,
    Refused,
}

impl Answer {
    fn outcome(self) -> Result<(), ChangeFailure> {
        match self {
            Self::Saved => Ok(()),
            Self::NotSaved => Err(not_saved()),
            Self::Refused => Err(ChangeFailure::Rejected("no".to_owned())),
        }
    }
}

/// Any order of inputs, answers, retries, Escapes and changes of the file.
#[test]
fn the_spacing_page_shows_the_file_and_each_unsaved_value_after_any_steps() {
    for seed in 1..=60_u64 {
        walk(seed);
    }
}

fn walk(seed: u64) {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut pick = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state >> 33).expect("31 bits") % below
    };
    let (mut page, session) = sides_page();
    let mut expected = Expected {
        file: session.saved.borrow().clone(),
        unsaved: Vec::new(),
    };
    // Few values bring the page back to what the file holds.
    let values = 2 + usize::try_from(seed % 5).expect("small");
    let mut steps = Vec::new();
    for _ in 0..40 {
        let answer = [
            Answer::NotSaved,
            Answer::NotSaved,
            Answer::Saved,
            Answer::Refused,
        ][pick(4)];
        let value = u32::try_from(pick(values)).expect("small") + 4;
        let (on, _, sides) = expected.shown();
        let asked_for = match pick(8) {
            0..=2 => {
                let side = pick(4);
                let (node, _) = control(&page, SIDES[side], NodeKind::Number);
                let own = Own::Side(side, value);
                Some((node, Edit::Number(value), own))
            }
            3 if on => {
                let (node, _) = control(&page, ControlId::TilingGap, NodeKind::Number);
                Some((node, Edit::Number(value), Own::Size(value)))
            }
            4 => {
                let (node, _) = control(&page, ControlId::OuterMargins, NodeKind::Switch);
                Some((node, Edit::Toggle(!on), Own::Margins(!on)))
            }
            5 => Some((sides_switch(), Edit::Toggle(false), Own::AllSides(sides[0]))),
            6 if !expected.unsaved.is_empty() => {
                let given = expected.unsaved[pick(expected.unsaved.len())].clone();
                let change = given.1.clone();
                // The page answers the first control that asked for this change.
                let first = expected
                    .unsaved
                    .iter()
                    .find(|(_, asked, _)| *asked == change);
                let given = first.expect("it is in the list").clone();
                steps.push(format!("retry {given:?}: {answer:?}"));
                expected.answered(given, answer);
                *session.saved.borrow_mut() = expected.file.clone();
                let _ = page.change_answered(&change, &answer.outcome());
                None
            }
            7 if pick(2) == 0 => {
                steps.push("Escape".to_owned());
                if let Escape::Refresh(node) = page.on_escape().expect("the page builds") {
                    expected.drop_input(&node);
                }
                None
            }
            _ => {
                let mut file = expected.file.clone();
                match pick(7) {
                    0 => file.general.window_margins ^= true,
                    1 => file.general.window_margin_size = value,
                    // A profile sets several of them at once.
                    2 => file.general.screen_padding = padding([value, 5, value, 5]),
                    at => {
                        let mut sides = state_of(&file).2;
                        sides[at - 3] = value;
                        file.general.screen_padding = padding(sides);
                    }
                }
                steps.push(format!("file {:?}", state_of(&file)));
                expected.file_is(file.clone());
                *session.saved.borrow_mut() = file;
                page.session_changed().expect("the page builds");
                None
            }
        };
        if let Some((node, input, own)) = asked_for {
            steps.push(format!("{own:?}: {answer:?}"));
            let change = asked(&mut page.page, &node, input).expect("a change");
            // The change carries the sides as the page shows them.
            if let Own::Side(at, value) = own {
                let mut sides = expected.shown().2;
                sides[at] = value;
                let [top, right, bottom, left] = sides;
                let carried = PreferencesChange::SetPaddingSides {
                    top,
                    right,
                    bottom,
                    left,
                };
                assert_eq!(change, carried, "seed {seed}: {steps:#?}");
            }
            expected.drop_input(&node);
            expected.answered((node, change.clone(), own), answer);
            *session.saved.borrow_mut() = expected.file.clone();
            let _ = page.change_answered(&change, &answer.outcome());
        }
        if !page.sides() {
            let _ = page.on_event(&sides_switch(), Edit::Toggle(true));
        }
        let (on, size, sides) = expected.shown();
        let (margins, _) = control(&page, ControlId::OuterMargins, NodeKind::Switch);
        let switch = &page.tree().get(&margins).expect("the switch").state;
        assert_eq!(*switch, NodeState::Checked(on), "seed {seed}: {steps:#?}");
        assert_eq!(distances(&page), sides, "seed {seed}: {steps:#?}");
        if on {
            let shown = number(&page, ControlId::TilingGap);
            assert_eq!(shown, size, "seed {seed}: {steps:#?}");
        }
    }
}
