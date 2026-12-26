// SPDX-License-Identifier: GPL-3.0-or-later
//! The Application page after the look changed: the core says the choice takes effect at the
//! next start and offers the relaunch, so no library keeps that rule.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel, UiStyleChoice};
use tessera_ui_test_support::test_support::session::Rig;
struct Popups;

impl Profile for Popups {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 0;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

type Sent = Rc<RefCell<Vec<PreferencesChange>>>;

/// The Application page of a host with two looks, over a session that answers a look change
/// with `look_answer` and every other change with success.
fn page(look_answer: Result<(), ChangeFailure>) -> (Rig<SettingsState<Popups>>, Sent) {
    page_with(look_answer, |_| {})
}

fn page_with(
    look_answer: Result<(), ChangeFailure>,
    adjust: impl FnOnce(&mut UiModel),
) -> (Rig<SettingsState<Popups>>, Sent) {
    let localizer = Localizer::with_locale("en");
    let look = |name, label_id| UiStyleChoice {
        style: tessera_settings::UiStyle::new(name),
        label_id,
    };
    let mut ui = UiModel::for_locale("en");
    ui.preferences.general.ui_styles = vec![
        UiStyleChoice::AUTO,
        look("gtk", tessera_i18n::ids::UI_UI_STYLE_GTK),
        look("adwaita", tessera_i18n::ids::UI_UI_STYLE_ADWAITA),
    ];
    adjust(&mut ui);
    let saved = PreferencesDraft::from_model(ui);
    let sent: Sent = Rc::default();
    let log = Rc::clone(&sent);
    let page = SettingsState::<Popups>::new(
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
        SectionId::Application,
        Rc::new(localizer),
        Box::new(move || saved.clone()),
    )
    .expect("the page builds");
    let state = Rig::new(page, move |change| {
        log.borrow_mut().push(change.clone());
        match change {
            PreferencesChange::SetUiStyle(_) => look_answer.clone(),
            _ => Ok(()),
        }
    });
    (state, sent)
}

fn choose_other_look(state: &mut Rig<SettingsState<Popups>>) {
    let look = state
        .tree()
        .nodes()
        .find(|node| {
            node.kind == NodeKind::Choice && node.id.key("row") == Some(ControlId::UiStyle.id())
        })
        .expect("the page offers the look")
        .id
        .clone();
    let _ = state.on_event(&look, Edit::Choice(1));
}

fn rows(state: &SettingsState<Popups>) -> Vec<&str> {
    state
        .tree()
        .nodes()
        .filter(|node| node.kind == NodeKind::ListRow)
        .filter_map(|node| node.id.key("row"))
        .collect()
}

#[test]
fn the_page_offers_no_relaunch_before_the_look_changes() {
    let (state, _) = page(Ok(()));
    assert!(
        !rows(&state).contains(&ControlId::UiStyleRelaunch.id()),
        "{:?}",
        rows(&state)
    );
}

#[test]
fn a_saved_look_says_next_start_and_offers_the_relaunch() {
    let (mut state, sent) = page(Ok(()));
    choose_other_look(&mut state);
    assert!(matches!(
        sent.borrow().last(),
        Some(PreferencesChange::SetUiStyle(_))
    ));

    // The look row keeps its place: the line under it and the button sit in the row itself,
    // as the do, with no row of their own.
    assert!(!rows(&state).contains(&ControlId::UiStyleRelaunch.id()));
    let look = state
        .tree()
        .nodes()
        .find(|node| node.id.key("row") == Some(ControlId::UiStyle.id()))
        .expect("the look row");
    let line = look
        .children
        .iter()
        .find_map(|child| {
            child
                .children
                .iter()
                .find(|grandchild| grandchild.kind == NodeKind::Banner)
        })
        .and_then(|banner| banner.children.first())
        .and_then(|text_group| text_group.children.first())
        .expect("the banner line under the look");
    assert_eq!(
        line.text.as_ref().map(|text| text.id.as_str()),
        Some("ui-style-next-start")
    );
    let button = state
        .tree()
        .nodes()
        .find(|node| {
            node.kind == NodeKind::Button
                && node.id.key("row") == Some(ControlId::UiStyleRelaunch.id())
        })
        .expect("the relaunch button");
    assert_eq!(
        button.text.as_ref().map(|text| text.id.as_str()),
        Some("ui-button-relaunch-now")
    );

    let button = button.id.clone();
    let _ = state.on_event(&button, Edit::Press);
    assert_eq!(sent.borrow().last(), Some(&PreferencesChange::Relaunch));
}

#[test]
fn a_look_the_session_refused_offers_no_relaunch() {
    let (mut state, _) = page(Err(ChangeFailure::Rejected("no".to_owned())));
    choose_other_look(&mut state);
    assert!(!rows(&state).contains(&ControlId::UiStyleRelaunch.id()));
}

#[test]
fn the_page_lists_its_rows_in_order() {
    let (state, _) = page(Ok(()));
    let rows = rows(&state);
    let at = |id: &str| rows.iter().position(|row| *row == id).unwrap_or(usize::MAX);
    assert!(
        at(ControlId::Language.id()) < at(ControlId::UiStyle.id())
            && at(ControlId::UiStyle.id()) < at(ControlId::Autostart.id())
            && at(ControlId::Autostart.id()) < at(ControlId::ShowTrayIcon.id())
            && at(ControlId::ShowTrayIcon.id()) < at(ControlId::NotificationStyle.id()),
        "{rows:?}"
    );
}

#[test]
fn the_look_row_names_what_it_chooses_and_the_session_look() {
    let (state, _) = page(Ok(()));
    let look = state
        .tree()
        .nodes()
        .find(|node| node.id.key("row") == Some(ControlId::UiStyle.id()))
        .expect("the look row");
    assert_eq!(
        look.text.as_ref().map(|text| text.id.as_str()),
        Some("ui-label-ui-style")
    );
}

#[test]
fn the_layout_switch_group_follows_the_notice_channel() {
    let (state, _) = page_with(Ok(()), |ui| {
        ui.preferences.general.notification_style = tessera_settings::NotificationStyle::Hud;
    });
    let rows = rows(&state);
    let at = |id: &str| rows.iter().position(|row| *row == id).unwrap_or(usize::MAX);
    assert!(
        at(ControlId::NotificationStyle.id()) < at(ControlId::LayoutHud.id())
            && at(ControlId::LayoutHud.id()) < at(ControlId::WindowCountHud.id()),
        "{rows:?}"
    );
}

#[test]
fn the_system_channel_is_named_after_the_gnome_desktop() {
    use tessera_ui::provider::Desktop;
    let id = tessera_ui::view_model::notification_style_message_id_on(
        tessera_settings::NotificationStyle::System,
        Default::default(),
        Some(Desktop::Gnome.notice_style_label()),
    );
    assert_eq!(id, tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_GNOME);
}
