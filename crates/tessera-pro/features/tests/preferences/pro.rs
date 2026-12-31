// SPDX-License-Identifier: Elastic-2.0
//! The Pro page of the Preferences window: the status line (Free with its reason, "Licensed to
//! <name>", the generic label), the feature list, the key field with Activate, the lease end,
//! Deactivate and Remove with confirmation, the Buy and Recover links, and the state machine
//! behind its inputs.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus, SeatRequest};
use tessera_pro::i18n::ids;
use tessera_pro::preferences::pro::{self, Action, KeyDraft};
use tessera_pro::preferences::pro_state::{ProEffect, ProPageState};
use tessera_ui::preferences::diagram::Shape;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::rows::stack_form_rows;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::provider::Design;
use tessera_ui::toolkit::component::{
    Level, NodeKind, NodeState, Symbol, TextArg, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Compact, SizeRule};
use tessera_ui::toolkit::names::Measure;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn model_with(status: ProStatus) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    tessera_pro::preferences::set_access(&mut model, &FeatureAccess::offered(status));
    model
}

fn free() -> PreferencesModel {
    model_with(ProStatus::Free(FreeReason::Absent))
}

fn licensed(holder: Option<&str>) -> PreferencesModel {
    model_with(ProStatus::Licensed {
        holder: holder.map(str::to_owned),
    })
}

fn tree_of(model: &PreferencesModel) -> Tree {
    Tree::new(pro::page(&content(), model, &KeyDraft::default())).expect("the pro page builds")
}

fn page_id() -> NodeId {
    pro::page_id(&content())
}

fn node(tree: &Tree, id: &NodeId) -> Option<TreeNode> {
    tree.nodes().find(|n| n.id == *id).cloned()
}

fn status_text(model: &PreferencesModel) -> TextRef {
    node(&tree_of(model), &pro::status_id(&page_id()))
        .expect("the status line")
        .text
        .expect("the status line has text")
}

#[test]
fn the_status_line_names_the_licence_holder_or_the_free_reason() {
    tessera_pro::i18n::register();
    assert_eq!(status_text(&free()), TextRef::new(ids::UI_PRO_STATUS_FREE));
    assert_eq!(
        status_text(&licensed(Some("Ana"))),
        TextRef::new(ids::UI_PRO_STATUS_LICENSED).arg(
            "name",
            tessera_ui::toolkit::component::TextArg::Data("Ana".into())
        )
    );
    assert_eq!(
        status_text(&licensed(None)),
        TextRef::new(ids::UI_PRO_STATUS_LICENSED_GENERIC)
    );
    let refused = model_with(ProStatus::Free(FreeReason::Refused(
        ids::ERROR_LICENSE_BAD_SIGNATURE.as_str().to_owned(),
    )));
    let reason = node(&tree_of(&refused), &pro::reason_id(&page_id())).expect("a reason line");
    assert_eq!(reason.level, Level::Failure);
    assert!(node(&tree_of(&free()), &pro::reason_id(&page_id())).is_none());
}

#[test]
fn activate_and_the_report_cover_every_pro_feature() {
    use strum::VariantArray;
    use tessera_pro::access::ProFeature;

    let tree = tree_of(&free());
    let card = node(&tree, &page_id().child("features").child("card")).expect("feature list");
    assert_eq!(card.children.len(), ProFeature::VARIANTS.len());

    let access = FeatureAccess::offered(ProStatus::Free(FreeReason::Absent));
    let report = tessera_pro::license_report(&access, None);
    let features = report["features"].as_object().expect("reported features");
    assert_eq!(features.len(), ProFeature::VARIANTS.len());
    for feature in ProFeature::VARIANTS {
        let key = feature.feature().0.replace('-', "_");
        assert_eq!(features[&key], "locked", "{feature:?}");
    }
}

#[test]
fn the_page_lists_all_six_pro_features() {
    let tree = tree_of(&free());
    let texts: Vec<_> = tree.nodes().filter_map(|n| n.text.as_ref()).collect();
    let places = [
        ids::UI_PRO_FEATURE_CUSTOM_LAYOUTS,
        ids::UI_PRO_FEATURE_MCP,
        ids::UI_PRO_FEATURE_PRESETS,
        ids::UI_PRO_FEATURE_CONTEXT_PROFILES,
        ids::UI_PRO_FEATURE_WINDOW_SESSIONS,
        ids::UI_PRO_FEATURE_WINDOW_SESSIONS_DETAIL,
        ids::UI_TAB_SYNC,
        ids::UI_PRO_FEATURE_SYNC_DETAIL,
    ]
    .map(|message| {
        let text = TextRef::new(message);
        texts
            .iter()
            .position(|shown| **shown == text)
            .unwrap_or_else(|| panic!("the feature list names {message:?}"))
    });
    assert!(
        places.is_sorted(),
        "the order of the approved screen: {places:?}"
    );
}

/// The feature titles and the Profiles tab read as the prototype names them, so the parity gate
/// finds them.
#[test]
fn the_feature_titles_match_the_prototype_in_english() {
    tessera_pro::i18n::register();
    let localizer = Localizer::with_locale("en");
    for (message, title) in [
        (ids::UI_PRO_FEATURE_CUSTOM_LAYOUTS, "Custom layout scripts"),
        (ids::UI_PRO_FEATURE_MCP, "MCP automation"),
        (ids::UI_PRO_FEATURE_PRESETS, "Saved layout presets"),
        (ids::UI_TAB_PROFILES, "Context profiles"),
        (ids::UI_TAB_SYNC, "Sync"),
        (
            ids::UI_PRO_FEATURE_SYNC_DETAIL,
            "Use the same settings on all your computers, through a folder of yours.",
        ),
        (
            ids::UI_PRO_FEATURE_WINDOW_SESSIONS_DETAIL,
            "Save what is open and where each window is, and open it all again later.",
        ),
    ] {
        assert_eq!(message.text(&localizer), title);
    }
}

#[test]
fn free_offers_the_key_field_and_licensed_offers_remove() {
    let page = page_id();
    let free_tree = tree_of(&free());
    assert!(node(&free_tree, &pro::key_field_id(&page)).is_some());
    assert!(node(&free_tree, &pro::activate_id(&page)).is_some());
    assert!(node(&free_tree, &pro::remove_id(&page)).is_none());
    let licensed_tree = tree_of(&licensed(Some("Ana")));
    assert!(node(&licensed_tree, &pro::key_field_id(&page)).is_none());
    assert!(node(&licensed_tree, &pro::remove_id(&page)).is_some());
    assert!(node(&free_tree, &pro::button_id(&page, Action::Buy)).is_some());
    assert!(node(&licensed_tree, &pro::button_id(&page, Action::Buy)).is_none());
    for tree in [&free_tree, &licensed_tree] {
        assert!(node(tree, &pro::button_id(&page, Action::Recover)).is_some());
    }
}

#[test]
fn the_links_lead_to_the_buy_and_recover_pages() {
    assert_eq!(Action::Buy.url(), "https://tesseratiling.app/buy");
    assert_eq!(
        Action::Recover.url(),
        "https://keys.tesseratiling.app/recover"
    );
    assert_eq!(
        pro::action_of(&page_id(), &pro::button_id(&page_id(), Action::Buy)),
        Some(Action::Buy)
    );
}

fn state(model: PreferencesModel) -> ProPageState {
    ProPageState::new(content(), Rc::new(move || model.clone()))
}

#[test]
fn the_key_field_sends_the_trimmed_key_and_the_links_open() {
    let page = page_id();
    let mut page_state = state(free());
    assert!(
        page_state
            .handle_event(&pro::activate_id(&page), Edit::Press)
            .expect("a bound control")
            .is_empty(),
        "an empty field activates nothing"
    );
    page_state
        .handle_event(
            &pro::key_field_id(&page),
            Edit::Text("  tessera.a.b \n".into()),
        )
        .expect("a bound control");
    assert_eq!(
        page_state
            .handle_event(&pro::activate_id(&page), Edit::Press)
            .expect("a bound control"),
        [ProEffect::Change(PreferencesChange::ActivateLicense(
            "tessera.a.b".into()
        ))]
    );
    assert_eq!(
        page_state
            .handle_event(&pro::button_id(&page, Action::Recover), Edit::Press)
            .expect("a bound control"),
        [ProEffect::Open(Action::Recover.url().to_owned())]
    );
}

#[test]
fn remove_asks_for_confirmation_before_the_change() {
    let page = page_id();
    let mut page_state = state(licensed(Some("Ana")));
    assert!(node(page_state.tree(), &pro::remove_confirm_id(&page)).is_none());
    assert!(!has_text(page_state.tree(), ids::UI_PRO_REMOVE_EFFECT));
    assert_eq!(
        page_state
            .handle_event(&pro::remove_id(&page), Edit::Press)
            .expect("a bound control"),
        [ProEffect::Realize]
    );
    assert!(node(page_state.tree(), &pro::remove_confirm_id(&page)).is_some());
    assert!(has_text(page_state.tree(), ids::UI_PRO_REMOVE_EFFECT));
    assert_eq!(
        page_state
            .handle_event(&pro::remove_confirm_id(&page), Edit::Press)
            .expect("a bound control"),
        [ProEffect::Change(PreferencesChange::RemoveLicense)]
    );
}

#[test]
fn deactivate_asks_for_confirmation_before_the_change() {
    let page = page_id();
    let mut page_state = state(licensed(Some("Ana")));
    assert!(node(page_state.tree(), &pro::deactivate_confirm_id(&page)).is_none());
    assert_eq!(
        page_state
            .handle_event(&pro::deactivate_id(&page), Edit::Press)
            .expect("a bound control"),
        [ProEffect::Realize]
    );
    assert!(node(page_state.tree(), &pro::deactivate_confirm_id(&page)).is_some());
    assert_eq!(
        page_state
            .handle_event(&pro::deactivate_confirm_id(&page), Edit::Press)
            .expect("a bound control"),
        [ProEffect::Change(PreferencesChange::DeactivateSeat)]
    );
}

/// On KDE Plasma the narrow window puts the controls of the licence under its words. The
/// confirmation that joins them must not bring the row back to one line under the pointer.
#[test]
fn the_licence_row_stacks_in_every_state_in_the_narrow_kde_window() {
    let page = page_id();
    let kde = DrawnValues::for_design(Design::Kde);
    let mut confirming = state(licensed(Some("Ana")));
    confirming
        .handle_event(&pro::deactivate_id(&page), Edit::Press)
        .expect("a bound control");
    for (tree, expected) in [
        (
            tree_of(&free()),
            vec![pro::key_field_id(&page), pro::activate_id(&page)],
        ),
        (
            tree_of(&licensed(Some("Ana"))),
            vec![pro::deactivate_id(&page)],
        ),
        (
            confirming.tree().clone(),
            vec![pro::deactivate_id(&page), pro::deactivate_confirm_id(&page)],
        ),
    ] {
        let tree = stack_form_rows(tree, &kde);
        let row = tree
            .nodes()
            .find(|node| {
                node.children.iter().any(|part| {
                    part.children
                        .iter()
                        .any(|control| control.id == expected[0])
                })
            })
            .expect("the row of the licence");
        assert_eq!(row.layout.compact, Compact::Stack, "{expected:?}");
        let [_, controls] = row.children.as_slice() else {
            panic!("the row is its words and one line of controls: {row:?}");
        };
        assert!(controls.layout.wrap, "the controls share a line that wraps");
        let found: Vec<_> = controls
            .children
            .iter()
            .map(|node| node.id.clone())
            .collect();
        assert_eq!(found, expected);
    }
}

#[test]
fn a_licensed_page_names_when_the_lease_ends_and_a_free_one_has_no_seat_controls() {
    let page = page_id();
    let mut model = licensed(None);
    let access = tessera_pro::preferences::access(&model).with_valid_until(1_801_592_000);
    tessera_pro::preferences::set_access(&mut model, &access);
    assert_eq!(
        node(&tree_of(&model), &pro::lease_id(&page))
            .expect("the lease line")
            .text,
        Some(
            TextRef::new(ids::UI_PRO_LEASE_UNTIL)
                .arg("time", TextArg::Data("2027-02-02 18:13 UTC".into()))
        )
    );
    let free = tree_of(&free());
    assert!(node(&free, &pro::lease_id(&page)).is_none());
    assert!(node(&free, &pro::deactivate_id(&page)).is_none());
}

#[test]
fn a_refused_key_keeps_the_text_and_shows_why_and_a_valid_one_empties_the_field() {
    let page = page_id();
    let mut page_state = state(free());
    page_state
        .handle_event(&pro::key_field_id(&page), Edit::Text("tessera.x.y".into()))
        .expect("a bound control");
    assert_eq!(
        page_state.activation_answered(Err("Bad key".into())),
        [ProEffect::Realize]
    );
    assert_eq!(
        node(page_state.tree(), &pro::reason_id(&page))
            .expect("the refusal")
            .level,
        Level::Failure
    );
    assert_eq!(
        node(page_state.tree(), &pro::key_field_id(&page))
            .expect("field")
            .state,
        NodeState::Text("tessera.x.y".into())
    );
    page_state.activation_answered(Ok(()));
    assert_eq!(
        node(page_state.tree(), &pro::key_field_id(&page))
            .expect("field")
            .state,
        NodeState::Text(String::new())
    );
}

/// The session answers the removal; a refusal says why, and both answers close the confirmation.
#[rstest::rstest]
#[case::refused(Err(ChangeFailure::Rejected("The license file could not be written".into())))]
#[case::removed(Ok(()))]
fn the_answer_to_a_removal_closes_its_confirmation_and_a_refusal_shows_why(
    #[case] answer: Result<(), ChangeFailure>,
) {
    use tessera_ui::preferences::pages::driver::PreferencesPage;
    let page = page_id();
    let mut page_state = state(licensed(Some("Ana")));
    page_state
        .handle_event(&pro::remove_id(&page), Edit::Press)
        .expect("a bound control");
    page_state
        .handle_event(&pro::remove_confirm_id(&page), Edit::Press)
        .expect("a bound control");
    PreferencesPage::change_answered(&mut page_state, &PreferencesChange::RemoveLicense, &answer);
    assert!(node(page_state.tree(), &pro::remove_confirm_id(&page)).is_none());
    let reason = node(page_state.tree(), &pro::reason_id(&page)).and_then(|node| node.text.clone());
    let expected = answer
        .err()
        .map(|failure| TextRef::verbatim(failure.message()));
    assert_eq!(reason, expected);
}

/// The page of a session whose access the test changes.
fn live_page(access: &Rc<std::cell::RefCell<FeatureAccess>>) -> ProPageState {
    let access = Rc::clone(access);
    ProPageState::new(
        content(),
        Rc::new(move || {
            let mut model = free();
            tessera_pro::preferences::set_access(&mut model, &access.borrow());
            model
        }),
    )
}

/// The session answers the change at once; the answer of the issuer comes with the access.
#[rstest::rstest]
#[case::refused(Some(SeatRequest::Refused("No seat is free".into())))]
#[case::granted(None)]
fn an_activation_waits_on_the_page_until_the_late_answer(#[case] answer: Option<SeatRequest>) {
    use tessera_ui::preferences::pages::driver::PreferencesPage;
    let page = page_id();
    let none = FeatureAccess::offered(ProStatus::Free(FreeReason::Absent));
    let access = Rc::new(std::cell::RefCell::new(none.clone()));
    let mut page_state = live_page(&access);
    page_state
        .handle_event(&pro::key_field_id(&page), Edit::Text("tessera.x.y".into()))
        .expect("a bound control");

    *access.borrow_mut() = none.clone().with_request(Some(SeatRequest::Waiting));
    PreferencesPage::change_answered(
        &mut page_state,
        &PreferencesChange::ActivateLicense("tessera.x.y".into()),
        &Ok(()),
    );
    page_state.session_changed();
    assert!(node(page_state.tree(), &pro::waiting_id(&page)).is_some());
    assert!(!at(page_state.tree(), &pro::activate_id(&page)).enabled);
    let typed = |page_state: &ProPageState| at(page_state.tree(), &pro::key_field_id(&page)).state;
    assert_eq!(typed(&page_state), NodeState::Text("tessera.x.y".into()));

    let refused = answer.is_some();
    *access.borrow_mut() = none.clone().with_request(answer);
    page_state.session_changed();
    // The next reading of the licence drops the refusal; the page still shows it.
    *access.borrow_mut() = none;
    page_state.session_changed();
    assert!(node(page_state.tree(), &pro::waiting_id(&page)).is_none());
    assert!(at(page_state.tree(), &pro::activate_id(&page)).enabled);
    assert_eq!(
        node(page_state.tree(), &pro::reason_id(&page)).is_some(),
        refused
    );
    let kept = if refused { "tessera.x.y" } else { "" };
    assert_eq!(typed(&page_state), NodeState::Text(kept.into()));
}

/// A window in its own process can read a model from before the request once more.
#[test]
fn a_model_from_before_the_request_does_not_hide_the_late_refusal() {
    let none = FeatureAccess::offered(ProStatus::Free(FreeReason::Absent));
    let waiting = none.clone().with_request(Some(SeatRequest::Waiting));
    let refused = none
        .clone()
        .with_request(Some(SeatRequest::Refused("No seat is free".into())));
    let access = Rc::new(std::cell::RefCell::new(waiting.clone()));
    let mut page_state = live_page(&access);
    for read in [none, waiting, refused] {
        *access.borrow_mut() = read;
        page_state.session_changed();
    }
    assert!(node(page_state.tree(), &pro::reason_id(&page_id())).is_some());
}

#[test]
fn a_page_opened_after_a_refusal_does_not_show_it_again() {
    let refused = FeatureAccess::offered(ProStatus::Free(FreeReason::Absent))
        .with_request(Some(SeatRequest::Refused("No seat is free".into())));
    let mut page_state = live_page(&Rc::new(std::cell::RefCell::new(refused)));
    assert!(node(page_state.tree(), &pro::reason_id(&page_id())).is_none());
    page_state.session_changed();
    assert!(node(page_state.tree(), &pro::reason_id(&page_id())).is_none());
}

/// The window was closed or showed another page while the request waited.
#[test]
fn a_page_opened_during_a_release_waits_and_shows_its_refusal() {
    let page = page_id();
    let held = FeatureAccess::offered(ProStatus::Licensed { holder: None });
    let access = Rc::new(std::cell::RefCell::new(
        held.clone().with_request(Some(SeatRequest::Waiting)),
    ));
    let mut page_state = live_page(&access);
    page_state
        .handle_event(&pro::remove_id(&page), Edit::Press)
        .expect("a bound control");
    assert!(node(page_state.tree(), &pro::remove_confirm_id(&page)).is_none());
    assert!(node(page_state.tree(), &pro::waiting_id(&page)).is_some());
    assert!(!at(page_state.tree(), &pro::deactivate_id(&page)).enabled);
    assert!(!at(page_state.tree(), &pro::remove_id(&page)).enabled);
    *access.borrow_mut() = held.with_request(Some(SeatRequest::Refused("No answer".into())));
    page_state.session_changed();
    assert_eq!(
        at(page_state.tree(), &pro::reason_id(&page)).text,
        Some(TextRef::verbatim("No answer"))
    );
}

fn index_of(tree: &Tree, id: &NodeId) -> usize {
    tree.nodes()
        .position(|node| node.id == *id)
        .unwrap_or_else(|| panic!("missing {id:?}"))
}

fn frames(node: &TreeNode) -> usize {
    node.diagram.as_ref().map_or(0, |diagram| {
        diagram
            .shapes
            .iter()
            .filter(|shape| matches!(shape, Shape::Frame { .. }))
            .count()
    })
}

/// Panel, then the benefits this platform offers, then license management.
#[test]
fn the_page_leads_with_the_panel_then_benefits_then_management() {
    let page = page_id();
    let free_tree = tree_of(&free());
    let panel = page.child("panel");
    let features = page.child("features");
    let key = pro::key_field_id(&page);
    let buy = pro::button_id(&page, Action::Buy);
    let recover = pro::button_id(&page, Action::Recover);
    assert!(index_of(&free_tree, &panel) < index_of(&free_tree, &features));
    assert!(index_of(&free_tree, &features) < index_of(&free_tree, &key));
    assert!(index_of(&free_tree, &pro::status_id(&page)) < index_of(&free_tree, &features));
    assert!(index_of(&free_tree, &buy) < index_of(&free_tree, &features));
    assert!(index_of(&free_tree, &features) < index_of(&free_tree, &recover));
    assert!(at(&free_tree, &buy).prominent);

    let name = free_tree
        .nodes()
        .find(|node| node.text.as_ref() == Some(&TextRef::new(ids::UI_PRO_HEADING)))
        .expect("the product name");
    assert!(name.heading.is_none(), "the shell already heads the page");
    assert!(
        free_tree
            .nodes()
            .any(|node| { node.text.as_ref() == Some(&TextRef::new(ids::UI_PRO_DESCRIPTION)) })
    );

    let art = free_tree
        .nodes()
        .find(|node| node.decorative && frames(node) == 3)
        .expect("three tiled windows");
    assert_eq!(art.kind, NodeKind::Diagram);
    assert!(
        art.symbol_ink.is_none(),
        "the drawing takes the toolkit accent, not a fixed ink"
    );
    assert!(index_of(&free_tree, &art.id) > index_of(&free_tree, &buy));

    let licensed_tree = tree_of(&licensed(Some("Ana")));
    assert!(node(&licensed_tree, &buy).is_none());
    assert!(index_of(&licensed_tree, &features) < index_of(&licensed_tree, &pro::remove_id(&page)));

    let mut unknown = PreferencesModel::new(&Localizer::with_locale("en"));
    tessera_pro::preferences::set_access(&mut unknown, &FeatureAccess::unknown_platform());
    assert!(node(&tree_of(&unknown), &buy).is_none());

    let mut windows = free();
    tessera_pro::preferences::set_access(
        &mut windows,
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
    );
    let windows_tree = tree_of(&windows);
    assert!(has_text(&windows_tree, ids::UI_PRO_FEATURE_MCP));
    assert!(has_text(&windows_tree, ids::UI_PRO_FEATURE_MCP_DETAIL));
    for (label, detail) in [
        (
            ids::UI_PRO_FEATURE_CUSTOM_LAYOUTS,
            ids::UI_PRO_FEATURE_CUSTOM_LAYOUTS_DETAIL,
        ),
        (
            ids::UI_PRO_FEATURE_PRESETS,
            ids::UI_PRO_FEATURE_PRESETS_DETAIL,
        ),
        (
            ids::UI_PRO_FEATURE_CONTEXT_PROFILES,
            ids::UI_PRO_FEATURE_CONTEXT_PROFILES_DETAIL,
        ),
    ] {
        assert!(has_text(&windows_tree, label), "{label:?}");
        assert!(has_text(&windows_tree, detail), "{detail:?}");
    }
    assert!(has_text(&free_tree, ids::UI_PRO_FEATURE_MCP_DETAIL));
    assert!(free_tree.nodes().all(|node| node.kind != NodeKind::Chip));
    assert!(free_tree.nodes().any(|node| {
        node.decorative
            && node.symbol == Some(Symbol::Section(tessera_pro::preferences::agents::SECTION))
    }));

    let refused = model_with(ProStatus::Free(FreeReason::Refused(
        ids::ERROR_LICENSE_BAD_SIGNATURE.as_str().to_owned(),
    )));
    let refused_tree = Tree::new(pro::page(
        &content(),
        &refused,
        &KeyDraft {
            text: "tessera.x.y".into(),
            error: Some("Bad key".into()),
            ..KeyDraft::default()
        },
    ))
    .expect("the refused page builds");
    let reason = at(&refused_tree, &pro::reason_id(&page));
    assert_eq!(reason.level, Level::Failure);
    assert!(reason.live.is_some());
    assert!(index_of(&refused_tree, &features) < index_of(&refused_tree, &reason.id));
    assert_eq!(
        at(&refused_tree, &key).state,
        NodeState::Text("tessera.x.y".into())
    );
}

fn at(tree: &Tree, id: &NodeId) -> TreeNode {
    node(tree, id).unwrap_or_else(|| panic!("missing {id:?}"))
}

fn has_text(tree: &Tree, message: tessera_i18n::Message) -> bool {
    tree.nodes()
        .any(|node| node.text.as_ref() == Some(&TextRef::new(message)))
}

#[test]
fn only_the_free_mode_asks_for_the_text_ink() {
    use tessera_ui::toolkit::names::Color;

    for (model, ink) in [(free(), Some(Color::Text)), (licensed(Some("Ada")), None)] {
        let tree = tree_of(&model);
        let status = node(&tree, &pro::status_id(&page_id())).expect("the status line");
        use tessera_ui::toolkit::component::{Look, TagTone};
        let tone = if ink.is_some() {
            TagTone::Muted
        } else {
            TagTone::Brand
        };
        assert_eq!((status.look, status.layout.ink), (Look::Tag(tone), ink));
    }
}

/// The status tag is as wide as its text, at the start of the copy column, not a pill across
/// the whole column, in both the wide and the narrow form.
#[rstest::rstest]
#[case::wide(1120, false)]
#[case::narrow(430, true)]
fn the_status_tag_hugs_its_text(#[case] width: u32, #[case] compact: bool) {
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
    use tessera_ui_test_support::test_support::TestTable;

    const TEXT: u32 = 120;
    for model in [free(), licensed(Some("Ada"))] {
        let tree = tree_of(&model);
        let viewport = Viewport {
            size: Size {
                width,
                height: 2000,
            },
            compact,
        };
        let frames = solve(
            &tree,
            &TestTable,
            viewport,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, room| Size {
                width: room.min(TEXT),
                height: 20,
            },
        );
        let rect = |id: &NodeId| {
            frames
                .iter()
                .find(|frame| frame.id == *id)
                .map(|frame| frame.rect)
                .expect("the node is laid out")
        };
        let status = rect(&pro::status_id(&page_id()));
        let column = rect(&page_id().child("panel").child("copy"));
        assert!(
            status.width < column.width,
            "status {status:?} spans the copy column {column:?}"
        );
        assert_eq!(status.x, column.x);
    }
}

/// `.pro-feature-icon { flex: 0 0 32px }`: the glyph of a feature stands in a square as wide as
/// the one of an application, so the texts of the card start past it.
#[test]
fn the_glyph_of_a_feature_takes_the_square_of_an_application_icon() {
    let tree = tree_of(&free());
    let glyphs: Vec<_> = tree
        .nodes()
        .filter(|node| node.id.name() == Some("glyph"))
        .map(|node| node.layout.size)
        .collect();
    assert_eq!(glyphs, [SizeRule::Metric(Measure::AppTileSize); 6]);
}

#[test]
fn activate_feature_rows_reserve_space_for_their_copy() {
    let tree = tree_of(&free());
    let card = at(&tree, &page_id().child("features").child("card"));
    assert_eq!(card.children.len(), 6);
    for row in &card.children {
        let height = row
            .layout
            .min_height
            .expect("each feature has a minimum height");
        assert_eq!(
            tessera_ui::toolkit::design_values::DesignValues::metric(height),
            Some(72)
        );
    }
}

#[test]
fn a_damaged_record_needs_a_separate_press() {
    let page = page_id();
    let none = FeatureAccess::offered(ProStatus::Free(FreeReason::Absent));
    let access = Rc::new(std::cell::RefCell::new(none.clone()));
    let mut state = live_page(&access);
    state
        .handle_event(&pro::key_field_id(&page), Edit::Text("key".into()))
        .unwrap();
    *access.borrow_mut() = none.clone().with_request(Some(SeatRequest::Waiting));
    state.session_changed();
    *access.borrow_mut() = none.with_request(Some(SeatRequest::ConfirmInstallation));
    state.session_changed();
    assert!(node(state.tree(), &pro::reason_id(&page)).is_some());
    assert_eq!(
        state
            .handle_event(&pro::confirm_installation_id(&page), Edit::Press)
            .unwrap(),
        [ProEffect::Change(PreferencesChange::ConfirmInstallation(
            "key".into()
        ))]
    );
}
