// SPDX-License-Identifier: Elastic-2.0
//! The Profiles page: where it sits, when it is offered, and what each control asks for.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::preferences::profiles::{self, SECTION};
use tessera_pro::preferences::profiles_pane::{ProfileChange, ProfileRow, ProfilesPaneModel};
use tessera_pro::preferences::profiles_state::ProfilesPageState;
use tessera_ui::extension::{contributed_change, page_state, set_page_state};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Compact, describes_row};

use crate::registered;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn model_with(access: FeatureAccess) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    tessera_pro::preferences::set_access(&mut model, &access);
    let rows = vec![
        ProfileRow {
            name: "docked".into(),
            priority: 10,
            changes: vec!["layouts".into()],
            error: None,
        },
        ProfileRow {
            name: "broken".into(),
            priority: 0,
            changes: Vec::new(),
            error: Some("refused".into()),
        },
    ];
    set_page_state(
        &mut model,
        SECTION,
        &ProfilesPaneModel {
            rows,
            active: Some("docked".into()),
            ..ProfilesPaneModel::default()
        },
    );
    model
}

/// `model` with what `edit` does to the state of the Profiles page.
fn with_profiles(
    mut model: PreferencesModel,
    edit: impl FnOnce(&mut ProfilesPaneModel),
) -> PreferencesModel {
    let mut profiles = page_state::<ProfilesPaneModel>(&model, SECTION);
    edit(&mut profiles);
    set_page_state(&mut model, SECTION, &profiles);
    model
}

fn use_profile(name: Option<&str>) -> PreferencesChange {
    contributed_change(SECTION, &ProfileChange::Use(name.map(str::to_owned)), false)
}

fn licensed() -> PreferencesModel {
    model_with(FeatureAccess::offered(ProStatus::Licensed { holder: None }))
}

fn free() -> PreferencesModel {
    model_with(FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)))
}

fn page() -> NodeId {
    profiles::page_id(&content())
}

fn node(tree: &Tree, id: &NodeId) -> TreeNode {
    tree.nodes()
        .find(|n| n.id == *id)
        .cloned()
        .unwrap_or_else(|| panic!("no node {id}"))
}

fn state(model: PreferencesModel) -> ProfilesPageState {
    ProfilesPageState::new(content(), Rc::new(move || model.clone()))
}

#[test]
fn profiles_closes_the_pro_group_with_its_slug() {
    registered();
    let all = SectionId::all();
    let at = all
        .iter()
        .position(|section| *section == SECTION)
        .expect("Profiles is a section");
    assert_eq!(
        all[at - 1],
        tessera_pro::preferences::window_sessions::SECTION
    );
    assert_eq!(all[at + 1], SectionId::About);
    assert_eq!(SECTION.id(), "profiles");
}

#[test]
fn the_section_is_hidden_only_where_context_profiles_are_not_offered() {
    assert!(!SECTION.offered(&model_with(FeatureAccess::unknown_platform())));
    assert!(SECTION.offered(&free()));
    assert!(SECTION.offered(&licensed()));
}

#[test]
fn with_access_the_switch_and_each_valid_profile_can_be_used() {
    let state = state(licensed());
    let tree = state.tree();
    let automatic = node(tree, &profiles::automatic_id(&page()));
    assert!(automatic.enabled);
    assert_eq!(automatic.state, NodeState::Checked(true));
    assert!(node(tree, &profiles::use_id(&page(), "docked")).enabled);
    // An invalid profile never activates, so its row has no button.
    let broken = profiles::use_id(&page(), "broken");
    assert!(!tree.nodes().any(|n| n.id == broken));
    assert!(
        !tree
            .nodes()
            .any(|n| n.id == profiles::requires_pro_id(&page()))
    );
}

#[test]
fn without_a_licence_the_controls_are_off_and_requires_pro_opens_support() {
    let mut state = state(free());
    let tree = state.tree().clone();
    assert!(!node(&tree, &profiles::automatic_id(&page())).enabled);
    assert!(!node(&tree, &profiles::use_id(&page(), "docked")).enabled);
    assert!(node(&tree, &profiles::open_config_id(&page())).enabled);
    let requires = profiles::requires_pro_id(&page());
    assert_eq!(
        node(&tree, &requires).opens,
        Some(tessera_pro::preferences::pro::SECTION)
    );
    assert_eq!(
        node(&tree, &requires).kind,
        NodeKind::Button,
        "the Pro gate ends with a button"
    );
    let gate = node(&tree, &page().child("locked"));
    assert_eq!(gate.kind, NodeKind::Banner);
    assert_eq!(gate.children.last().map(|n| &n.id), Some(&requires));
    assert_eq!(
        state
            .handle_event(&requires, Edit::Press)
            .expect("a bound control"),
        vec![PageEffect::Navigate(tessera_pro::preferences::pro::SECTION)]
    );
}

#[test]
fn each_control_asks_for_its_change() {
    let mut state = state(licensed());
    let submitted = |effects: Vec<PageEffect>| match effects.as_slice() {
        [PageEffect::Submit(change)] => change.clone(),
        other => panic!("expected one change, got {other:?}"),
    };
    let automatic = profiles::automatic_id(&page());
    assert_eq!(
        submitted(
            state
                .handle_event(&automatic, Edit::Toggle(true))
                .expect("a bound control")
        ),
        use_profile(None)
    );
    assert_eq!(
        submitted(
            state
                .handle_event(&automatic, Edit::Toggle(false))
                .expect("a bound control")
        ),
        use_profile(Some("docked"))
    );
    assert_eq!(
        submitted(
            state
                .handle_event(&profiles::use_id(&page(), "docked"), Edit::Press)
                .expect("a bound control")
        ),
        use_profile(Some("docked"))
    );
    assert_eq!(
        submitted(
            state
                .handle_event(&profiles::open_config_id(&page()), Edit::Press)
                .expect("a bound control")
        ),
        PreferencesChange::OpenConfigFolder
    );
}

#[test]
fn turning_automatic_off_with_no_profile_in_force_puts_the_switch_back() {
    let model = with_profiles(licensed(), |profiles| profiles.active = None);
    let mut state = state(model);
    let automatic = profiles::automatic_id(&page());
    let effects = state
        .handle_event(&automatic, Edit::Toggle(false))
        .expect("a bound control");
    assert!(effects.contains(&PageEffect::RefreshControl(automatic.clone())));
    assert_eq!(
        node(state.tree(), &automatic).state,
        NodeState::Checked(true)
    );
}

/// The status names why a profile applies; with none in force only a profile that waits is news.
#[test]
fn the_status_gives_no_reason_when_no_profile_applies() {
    use tessera_pro::preferences::profiles_pane::ProfileReason;
    let reason = |active: Option<&str>, reason| {
        let model = with_profiles(licensed(), |profiles| {
            profiles.active = active.map(str::to_owned);
            profiles.reason = reason;
        });
        state(model)
            .tree()
            .nodes()
            .any(|node| node.id.to_string().ends_with("copy/reason"))
    };
    assert!(!reason(None, ProfileReason::NoMatch));
    assert!(reason(None, ProfileReason::Settling));
    assert!(reason(None, ProfileReason::Held));
    assert!(reason(Some("docked"), ProfileReason::Matched));
}

#[test]
fn the_search_anchors_are_on_the_page() {
    let tree = state(licensed()).tree().clone();
    for anchor in ["profiles.automatic", "profiles.use"] {
        assert!(
            tree.nodes().any(|n| n.anchor.as_deref() == Some(anchor)),
            "{anchor}"
        );
    }
}

#[test]
fn the_search_offers_use_now_only_while_a_profile_row_draws_it() {
    registered();
    let localizer = Localizer::with_locale("en");
    let offers_use = |model: &PreferencesModel| {
        tessera_ui::preferences::navigation::build_search_index(&localizer)
            .offered(model)
            .entries()
            .iter()
            .any(|entry| entry.key == "profiles.use")
    };
    let model = licensed();
    assert!(offers_use(&model), "a configured profile draws Use now");
    let model = with_profiles(model, |profiles| {
        profiles.rows.clear();
        profiles.active = None;
    });
    assert!(
        !offers_use(&model),
        "no profile row, so no Use now to land on"
    );
}

/// The resolved text of every heading of the page in `locale`, in reading order.
fn headings(locale: &str) -> Vec<String> {
    tessera_pro::i18n::register();
    let localizer = Localizer::with_locale(locale);
    state(licensed())
        .tree()
        .nodes()
        .filter(|n| n.heading.is_some())
        .filter_map(|n| n.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect()
}

#[test]
fn the_page_title_shows_once_and_the_list_has_its_own_heading() {
    // The prototype (`pageProfiles`) titles the page "Context profiles" and heads the list "Profiles".
    let en = headings("en");
    assert!(en.contains(&"Profiles".to_owned()), "{en:?}");
    for locale in tessera_i18n::shipped_locales() {
        let shown = headings(locale);
        let mut unique = shown.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), shown.len(), "{locale}: {shown:?}");
    }
}

fn resolved(model: PreferencesModel) -> Vec<String> {
    tessera_pro::i18n::register();
    let localizer = Localizer::with_locale("en");
    state(model)
        .tree()
        .nodes()
        .filter_map(|n| n.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect()
}

#[test]
fn a_valid_row_joins_priority_and_changes_and_the_gate_button_is_the_brand() {
    let locked = resolved(free());
    assert!(
        locked.iter().any(|text| text == "Tessera Pro"),
        "{locked:?}"
    );
    assert!(
        locked
            .iter()
            .any(|text| text == "priority 10 · Changes layouts"),
        "{locked:?}"
    );
    assert!(
        !locked
            .iter()
            .any(|text| text == "priority 10" || text == "Open Tessera Pro"),
        "{locked:?}"
    );
    let open = resolved(licensed());
    assert!(
        open.iter()
            .any(|text| text == "priority 10 · Changes layouts"),
        "{open:?}"
    );
    assert!(!open.iter().any(|text| text == "Tessera Pro"), "{open:?}");
}

/// The line of a profile stands under its name, and the button stays at the end of the row in
/// the narrow window. A line that trails instead pushes the button out of the row.
#[test]
fn the_line_of_a_profile_describes_its_row_and_the_button_stays_beside_it() {
    let tree = state(licensed()).tree().clone();
    // An invalid profile offers no button.
    for (name, beside) in [("docked", &[NodeKind::Button][..]), ("broken", &[])] {
        let row = node(&tree, &profiles::row_id(&page(), name));
        let [line, rest @ ..] = row.children.as_slice() else {
            panic!("a profile row starts with its line: {row:?}");
        };
        assert!(describes_row(&row.id, &line.id, line.kind), "{}", line.id);
        assert_eq!(rest.iter().map(|n| n.kind).collect::<Vec<_>>(), beside);
        assert_eq!(row.layout.compact, Compact::Keep);
    }
}

/// In the narrow window the button stays at the end of its row and the text wraps beside it.
#[test]
fn a_profile_keeps_its_button_beside_the_text_when_narrow() {
    let model = model_with(FeatureAccess::offered(ProStatus::Licensed { holder: None }));
    let tree = Tree::new(profiles::page(&content(), &model)).expect("the page builds");
    let button = profiles::use_id(&profiles::page_id(&content()), "docked");
    let row = tree
        .nodes()
        .find(|node| node.children.iter().any(|child| child.id == button))
        .expect("the row of the profile");
    assert_eq!(row.kind, NodeKind::ListRow);
    assert_eq!(
        row.layout.compact,
        tessera_ui::toolkit::layout::Compact::Keep
    );
}

/// The rows of the page stand on cards, not in the columns of a form.
#[test]
fn every_card_of_the_page_is_a_list_of_rows() {
    registered();
    let page = profiles::page(&content(), &licensed());
    let cards: Vec<&TreeNode> = page
        .children
        .iter()
        .flat_map(|part| std::iter::once(part).chain(&part.children))
        .filter(|node| node.kind == NodeKind::Card)
        .collect();
    assert_eq!(cards.len(), 3, "status, Automatic and the profiles");
    for card in cards {
        assert_eq!(card.look, Look::RowList, "{}", card.id);
    }
}
