// SPDX-License-Identifier: GPL-3.0-or-later
//! The Accessibility permissions page of the Preferences window, declared once:
//! where the grant stands, what it buys, the two ways to get it and the rule that lists the
//! page only while the grant is missing.
//!
//! The test drives the page as a window does: it presses a node, the page answers with the
//! request it means, and the window performs that request through the probe and feeds the
//! answer back.

use std::cell::Cell;
use std::fmt::Write as _;

use tessera_i18n::{Localizer, Message, shipped_locales};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::permission::{
    AccessStep, BENEFITS, PermissionPageState, PermissionPane, PermissionProbe, PermissionRequest,
    PermissionState, UnsupportedProbe, access_step, page_id, request_id, settings_id, should_poll,
    window_watched,
};
use tessera_ui::toolkit::component::{Level, Symbol, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

/// A probe that answers what the test tells it to and remembers whether it was asked to
/// prompt.
struct FakeProbe {
    trusted: Cell<bool>,
    prompt_answer: Cell<bool>,
    prompted: Cell<bool>,
}

impl FakeProbe {
    fn new(trusted: bool) -> Self {
        Self {
            trusted: Cell::new(trusted),
            prompt_answer: Cell::new(trusted),
            prompted: Cell::new(false),
        }
    }
}

impl PermissionProbe for FakeProbe {
    fn is_trusted(&self) -> bool {
        self.trusted.get()
    }

    fn is_trusted_prompting(&self) -> bool {
        self.prompted.set(true);
        self.prompt_answer.get()
    }
}

fn state_of(state: PermissionState) -> PermissionPageState {
    let mut page = PermissionPageState::new(&content());
    match state {
        PermissionState::Unknown => {}
        PermissionState::Granted => {
            page.observe(true);
        }
        PermissionState::Denied => {
            page.observe(false);
        }
        PermissionState::Revoked => {
            page.observe(true);
            page.observe(false);
        }
    }
    page
}

fn tree_of(state: PermissionState) -> Tree {
    Tree::new(state_of(state).tree()).expect("the page ids are unique and nested")
}

/// The window: it presses a node, performs the request the page answers with and reads the
/// grant again.
fn press(
    page: &mut PermissionPageState,
    probe: &FakeProbe,
    node: &NodeId,
) -> Option<PermissionRequest> {
    let request = page.on_event(node, Edit::Press);
    if request == Some(PermissionRequest::RequestAccess) {
        page.observe(probe.is_trusted_prompting());
    }
    request
}

fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map_or("", |text| text.id.as_str());
    let name = node
        .accessible_name
        .as_ref()
        .map_or("", |name| name.id.as_str());
    let symbol = node.symbol.map_or("none", |symbol| match symbol {
        Symbol::Copy => "copy",
        Symbol::StatusUnknown => "status-unknown",
        Symbol::StatusGranted => "status-granted",
        Symbol::StatusDenied => "status-denied",
        Symbol::StatusRevoked => "status-revoked",
        Symbol::BenefitArrange => "benefit-arrange",
        Symbol::BenefitNoRecording => "benefit-no-recording",
        Symbol::BenefitLocal => "benefit-local",
        Symbol::BrandMark => "brand-mark",
        Symbol::Section(_) => "section",
        Symbol::Permission => "permission",
        Symbol::Warning => "warning",
        Symbol::Disclosure => "disclosure",
        Symbol::Plus => "plus",
        Symbol::Edit => "edit",
        Symbol::Remove => "remove",
        Symbol::Monitor => "monitor",
        Symbol::Target => "target",
        Symbol::Grip => "grip",
        Symbol::Regex => "regex",
        Symbol::MoveEarlier => "move-earlier",
        Symbol::MoveLater => "move-later",
        Symbol::Search => "search",
        Symbol::Clear => "clear",
        Symbol::Notice => "notice",
        Symbol::Level(_) => "level",
        Symbol::Application(_) => "application",
        Symbol::OwnApplication => "own-application",
    });
    writeln!(
        out,
        "{}{} {:?} {:?} level={:?} symbol={symbol} enabled={} text={text} name={name}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role,
        node.level,
        node.enabled
    )
    .unwrap();
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

fn outlined(tree: &Tree) -> String {
    let mut out = String::new();
    outline(tree.root(), 0, &mut out);
    out
}

/// Every catalog text the tree names.
fn texts_of(node: &TreeNode, texts: &mut Vec<TextRef>) {
    if let Some(text) = &node.text {
        texts.push(text.clone());
    }
    if let Some(name) = &node.accessible_name {
        texts.push(name.clone());
    }
    for child in &node.children {
        texts_of(child, texts);
    }
}

#[test]
fn the_page_of_an_unread_grant_matches_the_golden() {
    insta::assert_snapshot!("unknown", outlined(&tree_of(PermissionState::Unknown)));
}

#[test]
fn the_page_of_a_granted_permission_matches_the_golden() {
    insta::assert_snapshot!("granted", outlined(&tree_of(PermissionState::Granted)));
}

#[test]
fn the_page_of_a_never_granted_permission_matches_the_golden() {
    insta::assert_snapshot!("denied", outlined(&tree_of(PermissionState::Denied)));
}

#[test]
fn the_page_of_a_withdrawn_permission_matches_the_golden() {
    insta::assert_snapshot!("revoked", outlined(&tree_of(PermissionState::Revoked)));
}

#[test]
fn the_first_read_denies_a_grant_that_is_not_there() {
    let mut page = PermissionPageState::new(&content());

    assert_eq!(page.state(), PermissionState::Unknown);
    assert!(page.observe(false));
    assert_eq!(page.state(), PermissionState::Denied);
}

#[test]
fn a_grant_that_stands_is_granted() {
    let mut page = PermissionPageState::new(&content());

    assert!(page.observe(true));
    assert_eq!(page.state(), PermissionState::Granted);
    assert!(!page.observe(true), "the state did not move");
}

#[test]
fn a_grant_that_goes_away_after_it_stood_is_revoked() {
    let mut page = PermissionPageState::new(&content());
    page.observe(true);

    assert!(page.observe(false));
    assert_eq!(page.state(), PermissionState::Revoked);
}

#[test]
fn a_grant_that_never_stood_is_never_revoked() {
    let mut page = PermissionPageState::new(&content());
    page.observe(false);

    assert!(!page.observe(false));
    assert_eq!(page.state(), PermissionState::Denied);
}

#[test]
fn the_request_button_asks_the_host_while_the_grant_is_missing() {
    let mut page = state_of(PermissionState::Denied);
    let probe = FakeProbe::new(false);

    let request = press(&mut page, &probe, &request_id(&content()));

    assert_eq!(request, Some(PermissionRequest::RequestAccess));
    assert!(probe.prompted.get(), "the host was asked to prompt");
}

#[test]
fn the_request_button_asks_nothing_once_the_grant_stands() {
    let mut page = state_of(PermissionState::Granted);
    let probe = FakeProbe::new(true);

    let request = press(&mut page, &probe, &request_id(&content()));

    assert_eq!(request, None);
    assert!(!probe.prompted.get(), "the host was never asked to prompt");
}

#[test]
fn the_settings_button_asks_the_window_to_open_the_settings() {
    let mut page = state_of(PermissionState::Revoked);

    let request = press(&mut page, &FakeProbe::new(false), &settings_id(&content()));

    assert_eq!(request, Some(PermissionRequest::OpenSystemSettings));
}

#[test]
fn another_node_asks_for_nothing() {
    let page = state_of(PermissionState::Denied);

    assert_eq!(
        page.on_event(&page_id(&content()).child("purpose"), Edit::Press),
        None
    );
    assert_eq!(
        page.on_event(&request_id(&content()), Edit::Toggle(true)),
        None,
        "a press is what a button takes"
    );
}

#[test]
fn the_page_is_listed_only_while_the_grant_is_missing() {
    let mut page = state_of(PermissionState::Denied);

    let listing = page.listing().expect("the page is listed");
    assert_eq!(listing.group, "ui-nav-label-general");
    assert_eq!(listing.title, tessera_i18n::ids::UI_PERMISSIONS_TITLE);
    assert_eq!(listing.slug, tessera_ui::PERMISSIONS_PAGE);

    page.observe(true);

    assert!(page.listing().is_none(), "the grant stands");
    assert!(!page.listed());
}

#[test]
fn the_granted_page_says_the_result_and_asks_for_nothing() {
    for (tiling, line) in [
        (true, "ui-permission-granted-tiling-on"),
        (false, "ui-permission-granted-tiling-off"),
    ] {
        let mut page = state_of(PermissionState::Granted);
        page.set_tiling(tiling);
        assert!(!page.set_tiling(tiling), "a repeat moves nothing");
        let tree = Tree::new(page.tree()).expect("the page ids are unique and nested");
        let id = page_id(&content());
        let band = tree
            .get(&id.keyed("banner", "status").child("text"))
            .expect("the band has its text");
        let said: Vec<&str> = band
            .children
            .iter()
            .filter_map(|line| line.text.as_ref())
            .map(|text| text.id.as_str())
            .collect();
        assert_eq!(said, ["ui-permission-granted", line]);
        for gone in [
            id.child("polling"),
            id.child("steps"),
            id.child("benefits"),
            request_id(&content()),
            settings_id(&content()),
        ] {
            assert!(tree.get(&gone).is_none(), "{gone} has nothing left to do");
        }
    }
    let denied = tree_of(PermissionState::Denied);
    assert!(denied.get(&request_id(&content())).expect("button").enabled);
}

#[test]
fn the_status_answers_with_a_symbol_and_a_tone_of_its_own() {
    let granted = tree_of(PermissionState::Granted);
    let status = granted
        .get(&page_id(&content()).keyed("banner", "status"))
        .expect("the status is declared");

    assert_eq!(status.symbol, Some(Symbol::Level(Level::Success)));
    assert_eq!(status.level, Level::Success);
    assert_eq!(
        status.accessible_name.as_ref().map(|name| name.id.as_str()),
        Some("ui-permission-granted")
    );

    let denied = tree_of(PermissionState::Denied);
    let status = denied
        .get(&page_id(&content()).keyed("banner", "status"))
        .expect("the status is declared");
    assert_eq!(status.symbol, Some(Symbol::Level(Level::Failure)));
    assert_eq!(status.level, Level::Failure);

    let revoked = tree_of(PermissionState::Revoked);
    let status = revoked
        .get(&page_id(&content()).keyed("banner", "status"))
        .expect("the status is declared");
    assert_eq!(status.symbol, Some(Symbol::Level(Level::Warning)));
    assert_eq!(status.level, Level::Warning);
}

#[test]
fn the_page_names_no_text_of_its_own() {
    let mut texts = Vec::new();
    texts_of(tree_of(PermissionState::Revoked).root(), &mut texts);
    let mut granted = state_of(PermissionState::Granted);
    texts_of(&granted.tree(), &mut texts);
    granted.set_tiling(true);
    texts_of(&granted.tree(), &mut texts);

    assert!(!texts.is_empty());
    for text in &texts {
        assert!(
            Message::new(text.id.clone()).is_ok(),
            "{} is not a catalog id of the shipped catalogs",
            text.id
        );
    }
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for text in &texts {
            let resolved = text.resolve(&localizer);
            assert_ne!(resolved, text.id, "{locale}: {} has no text", text.id);
        }
    }
}

#[test]
fn the_three_benefits_are_the_ones_the_catalog_holds() {
    let ids: Vec<Message> = BENEFITS.iter().map(|benefit| benefit.id).collect();

    assert_eq!(
        ids,
        [
            tessera_i18n::ids::UI_PERMISSION_BENEFIT_ARRANGE,
            tessera_i18n::ids::UI_PERMISSION_BENEFIT_NO_RECORDING,
            tessera_i18n::ids::UI_PERMISSION_BENEFIT_LOCAL
        ]
    );
}

#[test]
fn a_host_without_such_a_permission_withholds_nothing() {
    let probe = UnsupportedProbe;

    assert!(probe.is_trusted());
    assert!(probe.is_trusted_prompting());
}

#[test]
fn the_grant_is_read_again_while_the_window_shows_it_or_the_grant_is_missing() {
    assert!(should_poll(PermissionState::Granted, true));
    assert!(!should_poll(PermissionState::Granted, false));
    assert!(should_poll(PermissionState::Denied, false));
    assert!(should_poll(PermissionState::Revoked, false));
    assert!(should_poll(PermissionState::Unknown, false));
}

#[test]
fn a_minimized_window_stays_watched() {
    assert!(window_watched(false, true));
    assert!(window_watched(true, false));
    assert!(!window_watched(false, false));
}

#[test]
fn the_grant_is_read_again_every_second() {
    assert_eq!(
        tessera_ui::preferences::pages::permission::POLL_INTERVAL,
        std::time::Duration::from_secs(1)
    );
}

#[test]
fn the_pane_changes_at_macos_27_3_and_not_before() {
    assert_eq!(
        PermissionPane::for_macos(26, 9),
        PermissionPane::Accessibility
    );
    assert_eq!(
        PermissionPane::for_macos(27, 0),
        PermissionPane::Accessibility
    );
    assert_eq!(
        PermissionPane::for_macos(27, 2),
        PermissionPane::Accessibility
    );
    assert_eq!(
        PermissionPane::for_macos(27, 3),
        PermissionPane::AppProtectionOverride
    );
    assert_eq!(
        PermissionPane::for_macos(28, 0),
        PermissionPane::AppProtectionOverride
    );
}

#[test]
fn the_page_names_the_pane_its_host_injected_in_every_locale() {
    for (pane, name) in [
        (PermissionPane::Accessibility, None),
        (PermissionPane::AppProtectionOverride, Some("Override")),
    ] {
        let mut page = state_of(PermissionState::Denied);
        page.set_pane(pane);
        let mut texts = Vec::new();
        texts_of(&page.tree(), &mut texts);
        let ids: Vec<&str> = texts.iter().map(|text| text.id.as_str()).collect();

        assert!(
            ids.contains(&pane.step_2_id().as_str()),
            "{pane:?}: {ids:?}"
        );
        assert!(
            ids.contains(&pane.denied_hint_id().as_str()),
            "{pane:?}: {ids:?}"
        );
        let en = Localizer::with_locale("en");
        for id in [
            pane.step_2_id(),
            pane.denied_hint_id(),
            pane.translocated_id(),
            pane.unreadable_hint_id(),
            pane.window_list_stage_id(),
            pane.shortcut_needs_grant_log_id(),
        ] {
            assert_eq!(
                en.text(id.as_str()).contains("Override"),
                name.is_some(),
                "{id:?}"
            );
        }
    }
}

#[test]
fn welcome_window_permission_button_requires_grant_and_a_pending_choice() {
    let mut page = state_of(PermissionState::Denied);
    let offered = |page: &PermissionPageState| {
        page.tree()
            .children
            .iter()
            .any(|child| child.id == page_id(&content()).child("arrange"))
    };
    page.set_waiting(true);
    assert!(!offered(&page));
    page.observe(true);
    assert!(offered(&page));
    page.set_waiting(false);
    assert!(!offered(&page));
}

#[test]
fn the_next_step_follows_the_grant_and_what_was_asked() {
    for (state, asked, step) in [
        (PermissionState::Unknown, false, AccessStep::Prompt),
        (PermissionState::Denied, false, AccessStep::Prompt),
        (PermissionState::Revoked, false, AccessStep::Prompt),
        (PermissionState::Granted, false, AccessStep::Nothing),
        (PermissionState::Unknown, true, AccessStep::SettingsPane),
        (PermissionState::Denied, true, AccessStep::SettingsPane),
        (PermissionState::Revoked, true, AccessStep::SettingsPane),
        (PermissionState::Granted, true, AccessStep::Nothing),
    ] {
        assert_eq!(access_step(state, asked), step, "{state:?}, asked: {asked}");
    }
}

#[test]
fn one_press_asks_the_system_and_leaves_no_second_button() {
    let probe = FakeProbe::new(false);
    let panes = Cell::new(0);
    let mut page = PermissionPageState::new(&content());
    let mut press = || {
        probe.prompted.set(false);
        page.ask(&probe, || panes.set(panes.get() + 1));
        (probe.prompted.get(), panes.get(), page.asked())
    };
    // The system does not say whether it showed its prompt, so the same press opens the pane.
    assert_eq!(press(), (true, 1, true));
    assert_eq!(press(), (false, 2, true), "the prompt is asked for once");
    probe.trusted.set(true);
    assert_eq!(press(), (false, 2, false), "a grant leaves nothing to ask");
    probe.trusted.set(false);
    probe.prompt_answer.set(true);
    assert_eq!(press(), (true, 2, false), "a given grant opens no pane");
}
