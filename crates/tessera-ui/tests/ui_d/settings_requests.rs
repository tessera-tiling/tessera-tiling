// SPDX-License-Identifier: GPL-3.0-or-later
//! What a press or a refusal on the settings pages asks of the window or the session, decided
//! in the core: the test notice and the failure of the session under the row that asked. Every case sends the node the tree
//! declares through `on_event`, as a library does.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::{McpMode, NotificationStyle};
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::{
    ChangeFailure, McpListenerState, McpToolRow, PreferencesChange, PreferencesModel, SessionTerms,
};
use tessera_ui::toolkit::component::{Level, NodeKind, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Axis};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::SettingsRequest;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_test_support::test_support::session::Rig;

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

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

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn localizer() -> Localizer {
    Localizer::with_locale("en")
}

fn model(allowed: &[&str]) -> PreferencesModel {
    let mut model = PreferencesModel::new(&localizer());
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.general.mcp_enabled = true;
    model.general.mcp_listener = McpListenerState::Running;
    model.general.mcp_mode = McpMode::Control;
    model.general.mcp_tools = [("list_windows", false), ("move_window", true)]
        .map(|(name, mutates)| McpToolRow {
            name: name.to_owned(),
            mutates,
        })
        .to_vec();
    model.general.mcp_allowed_tools = allowed
        .iter()
        .map(|tool| (*tool).to_owned())
        .collect::<Vec<_>>()
        .into();
    model.general.notification_style = NotificationStyle::Hud;
    model
}

/// What the session answers to the next change, and every change it was asked for.
struct Session {
    answer: Rc<RefCell<Result<(), ChangeFailure>>>,
    asked: Rc<RefCell<Vec<PreferencesChange>>>,
}

fn state_of(model: &PreferencesModel, section: SectionId) -> (Rig<SettingsState<Plain>>, Session) {
    let session = Session {
        answer: Rc::new(RefCell::new(Ok(()))),
        asked: Rc::new(RefCell::new(Vec::new())),
    };
    let (answer, asked) = (Rc::clone(&session.answer), Rc::clone(&session.asked));
    let mut ui = UiModel::for_locale("en");
    ui.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    ui.preferences = model.clone();
    let draft = PreferencesDraft::from_model(ui);
    let page = SettingsState::<Plain>::new(
        content(),
        section,
        Rc::new(localizer()),
        Box::new(move || draft.clone()),
    )
    .expect("the page builds");
    (
        Rig::new(page, move |change| {
            asked.borrow_mut().push(change);
            answer.borrow().clone()
        }),
        session,
    )
}

/// The node of the row `control` that has `kind`: its control.
fn control_of(state: &SettingsState<Plain>, control: ControlId, kind: NodeKind) -> NodeId {
    state
        .tree()
        .nodes()
        .find(|node| node.kind == kind && node.id.key("row") == Some(control.id()))
        .unwrap_or_else(|| panic!("the page declares a {kind:?} of {}", control.id()))
        .id
        .clone()
}

/// The refusal line under the row of `control`, as the tree declares it.
fn refusal_of(state: &SettingsState<Plain>, control: ControlId) -> Option<&TreeNode> {
    let row = state
        .tree()
        .nodes()
        .find(|node| node.kind == NodeKind::ListRow && node.id.key("row") == Some(control.id()))?;
    state.tree().get(&row.id.child("error"))
}

fn shown(node: &TreeNode) -> String {
    node.text
        .as_ref()
        .expect("the refusal line has a text")
        .resolve(&localizer())
}

#[test]
fn the_test_notification_button_asks_the_session_for_the_test_change_and_says_where_it_showed() {
    for (style, said) in [
        (
            NotificationStyle::Hud,
            tessera_i18n::ids::UI_TEST_NOTIFICATION_SHOWN,
        ),
        (
            NotificationStyle::System,
            tessera_i18n::ids::UI_TEST_NOTIFICATION_SENT,
        ),
    ] {
        let mut model = model(&[]);
        model.general.notification_style = style;
        let (mut state, session) = state_of(&model, SectionId::Application);
        let button = control_of(&state, ControlId::TestNotification, NodeKind::Button);

        let request = state.on_event(&button, Edit::Press);

        assert!(
            request.iter().any(|effect| matches!(
                effect,
                PageEffect::Settings(SettingsRequest::Notice(id)) if *id == said
            )),
            "{style:?}: the window says {said:?}: {request:?}"
        );
        assert_eq!(
            session.asked.borrow().as_slice(),
            [PreferencesChange::TestNotification]
        );
    }
}

#[test]
fn a_test_notice_the_session_refused_is_not_said_to_be_shown() {
    let (mut state, session) = state_of(&model(&[]), SectionId::Application);
    let button = control_of(&state, ControlId::TestNotification, NodeKind::Button);
    *session.answer.borrow_mut() = Err(ChangeFailure::Rejected("Not now.".to_owned()));

    let effects = state.on_event(&button, Edit::Press);

    assert_eq!(
        state.refusals(),
        [ChangeFailure::Rejected("Not now.".to_owned())]
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, PageEffect::Settings(SettingsRequest::Notice(_))))
    );
}

#[test]
fn a_refused_value_stays_under_the_row_that_asked_until_a_change_succeeds() {
    let (mut state, session) = state_of(&model(&[]), SectionId::Application);
    let switch = control_of(&state, ControlId::Autostart, NodeKind::Switch);
    *session.answer.borrow_mut() = Err(ChangeFailure::Rejected(
        "The file could not be saved.".to_owned(),
    ));

    let effects = state.on_event(&switch, Edit::Toggle(true));

    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            PageEffect::RefreshControl(node) if node == &switch
        )),
        "the rejected value asks the host to restore the control: {effects:?}"
    );
    assert_eq!(
        state.refusals(),
        [ChangeFailure::Rejected(
            "The file could not be saved.".to_owned()
        )]
    );
    let line = refusal_of(&state, ControlId::Autostart).expect("the row shows the failure");
    assert_eq!(shown(line), "The file could not be saved.");

    *session.answer.borrow_mut() = Ok(());
    state.on_event(&switch, Edit::Toggle(true));

    assert!(
        refusal_of(&state, ControlId::Autostart).is_none(),
        "a later success clears the failure"
    );
}

#[test]
fn a_rejected_value_shows_the_reason_the_session_gave() {
    let (mut state, session) = state_of(&model(&[]), SectionId::Application);
    let switch = control_of(&state, ControlId::Autostart, NodeKind::Switch);
    *session.answer.borrow_mut() = Err(ChangeFailure::Rejected("Not now.".to_owned()));

    let _ = state.on_event(&switch, Edit::Toggle(true));

    let line = refusal_of(&state, ControlId::Autostart).expect("the row shows the reason");
    assert_eq!(shown(line), "Not now.");
}

#[test]
fn a_save_that_failed_keeps_the_value_and_the_band_offers_the_retry() {
    let (mut state, session) = state_of(&model(&[]), SectionId::Application);
    let switch = control_of(&state, ControlId::Autostart, NodeKind::Switch);
    *session.answer.borrow_mut() = Err(ChangeFailure::NotSaved {
        message: "The file could not be saved.".to_owned(),
        detail: "/home/reader/.config: read-only".to_owned(),
    });

    let effects = state.on_event(&switch, Edit::Toggle(true));

    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, PageEffect::RefreshControl(_))),
        "a failed save keeps the value the reader entered"
    );
    assert!(
        refusal_of(&state, ControlId::Autostart).is_none(),
        "the band owns the failure, not the row"
    );

    let (change, outcome) = state
        .take_answer()
        .expect("the change the session answered");
    assert_eq!(change, PreferencesChange::SetAutostart(true));
    assert!(
        matches!(&outcome, Err(ChangeFailure::NotSaved { detail, .. }) if detail.contains("read-only")),
        "the detail travels with the failure: {outcome:?}"
    );

    let mut notices = NoticesState::new(window(), content(), true, true);
    notices.record(&change, &outcome, SessionTerms::default());
    let band = notices.band().expect("the band of the failed save");
    assert_eq!(band.level, Level::Failure);
    assert!(
        band.children
            .iter()
            .any(|child| child.kind == NodeKind::Button),
        "the band offers the retry"
    );
}

#[test]
fn the_retry_of_the_band_sends_the_change_again_and_clears_the_band() {
    let (mut state, session) = state_of(&model(&[]), SectionId::Application);
    let switch = control_of(&state, ControlId::Autostart, NodeKind::Switch);
    *session.answer.borrow_mut() = Err(ChangeFailure::NotSaved {
        message: "The file could not be saved.".to_owned(),
        detail: "/home/reader/.config: read-only".to_owned(),
    });
    let _ = state.on_event(&switch, Edit::Toggle(true));
    let (change, outcome) = state
        .take_answer()
        .expect("the change the session answered");
    let mut notices = NoticesState::new(window(), content(), true, true);
    notices.record(&change, &outcome, SessionTerms::default());
    assert!(notices.band().is_some(), "the band shows the failed save");

    *session.answer.borrow_mut() = Ok(());
    let effects = state.resend(change.clone());
    state.settle(effects);

    let (again, outcome) = state.take_answer().expect("the retry");
    assert_eq!(again, change, "the retry sends the very same change");
    assert!(outcome.is_ok(), "the session takes it now");
    notices.record(&again, &outcome, SessionTerms::default());
    assert!(notices.band().is_none(), "the saved change clears the band");
}

#[test]
fn every_button_of_the_settings_pages_asks_for_something() {
    for section in [SectionId::Application, SectionId::Spacing, SectionId::Mouse] {
        let (mut state, session) = state_of(&model(&["list_windows", "move_window"]), section);
        let buttons = state
            .tree()
            .nodes()
            .filter(|node| node.kind == NodeKind::Button)
            .map(|node| node.id.clone())
            .collect::<Vec<_>>();

        for button in buttons {
            session.asked.borrow_mut().clear();
            let request = state.on_event(&button, Edit::Press);
            assert!(
                !request.is_empty() || !session.asked.borrow().is_empty(),
                "{button} asks for nothing"
            );
        }
    }
}

#[test]
fn the_button_of_the_test_notice_says_what_it_does() {
    let (state, _) = state_of(&model(&[]), SectionId::Application);
    let button = control_of(&state, ControlId::TestNotification, NodeKind::Button);
    let node = state.tree().get(&button).expect("the button is declared");

    assert_eq!(
        node.text.as_ref().map(|text| text.id.as_str()),
        Some("ui-button-test-notification"),
        "the button names what it does; the title of the row names the control"
    );
}

#[test]
fn the_row_of_the_notice_channel_stacks_the_choice_and_its_sample() {
    let (state, _) = state_of(&model(&[]), SectionId::Application);
    let row = state
        .tree()
        .nodes()
        .find(|node| {
            node.kind == NodeKind::ListRow
                && node.id.key("row") == Some(ControlId::NotificationStyle.id())
        })
        .expect("the page declares the row of the channel");

    assert_eq!(
        row.layout.axis,
        Axis::Vertical,
        "the choice and the sample sit in one column"
    );
    assert_eq!(
        row.layout.align,
        Align::Stretch,
        "the help of a radio has the width of the row"
    );
}
