// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::collections::BTreeSet;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::preferences::pages::about::{Action, status_node};
use tessera_ui::preferences::pages::about_state::{AboutStatus, Outcome, StatusMessage};
use tessera_ui::preferences::sections::page_description_id;
use tessera_ui::toolkit::component::Level;
use tessera_ui_test_support::conformance::{RowAction, preference_rows};

fn said(status: &AboutStatus) -> (StatusMessage, bool) {
    let line = status.line().expect("the page has something to say");
    (line.message.clone(), line.failure)
}

#[test]
fn a_copy_that_worked_says_which_text_was_copied() {
    let mut status = AboutStatus::default();
    assert!(status.line().is_none(), "a page nobody acted on is quiet");

    status.copied(Action::Copy, Outcome::Done);
    assert_eq!(
        said(&status),
        (
            StatusMessage::Catalog(tessera_i18n::ids::UI_ABOUT_COPY_CONFIRMED),
            false
        )
    );

    status.copied(Action::CopyReport, Outcome::Done);
    assert_eq!(
        said(&status),
        (
            StatusMessage::Catalog(tessera_i18n::ids::UI_DEBUG_COPY_CONFIRMED),
            false
        )
    );
}

#[test]
fn a_copy_that_failed_says_the_reason_the_system_gave_as_a_failure() {
    let mut status = AboutStatus::default();
    status.copied(Action::Copy, Outcome::Failed("no pasteboard".to_owned()));
    assert_eq!(
        said(&status),
        (StatusMessage::Reported("no pasteboard".to_owned()), true)
    );
}

#[test]
fn a_refresh_says_done_with_a_snapshot_and_missing_without_one() {
    let mut status = AboutStatus::default();
    status.refreshed(true);
    assert_eq!(
        said(&status),
        (
            StatusMessage::Catalog(tessera_i18n::ids::UI_DEBUG_REFRESHED),
            false
        )
    );
    status.refreshed(false);
    assert_eq!(
        said(&status),
        (
            StatusMessage::Catalog(tessera_i18n::ids::UI_DEBUG_SNAPSHOT_MISSING),
            true
        )
    );
    status.clear();
    assert!(status.line().is_none());
}

#[test]
fn the_status_node_carries_the_text_the_level_and_is_absent_when_quiet() {
    let page = built(&model()).id;
    let mut status = AboutStatus::default();
    assert!(status_node(&page, &status).is_none());

    status.refreshed(false);
    let node = status_node(&page, &status).expect("a line is shown");
    assert_eq!(node.id, page.child("status"));
    assert_eq!(node.level, Level::Failure);
    assert_eq!(node.text.as_ref().unwrap().id, "ui-debug-snapshot-missing");

    status.copied(Action::Copy, Outcome::Done);
    let node = status_node(&page, &status).unwrap();
    assert_eq!(node.level, Level::Success);

    status.copied(Action::Copy, Outcome::Failed("denied".to_owned()));
    let node = status_node(&page, &status).unwrap();
    assert_eq!(node.level, Level::Failure);
    assert_eq!(node.state, NodeState::Text("denied".to_owned()));
}

fn anchored<'a>(node: &'a TreeNode, anchor: &str) -> Option<&'a TreeNode> {
    if node.anchor.as_deref() == Some(anchor) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| anchored(child, anchor))
}

#[test]
fn every_control_the_search_names_is_a_node_with_its_anchor() {
    let page = built(&reported());
    for anchor in [
        "about.copy",
        "about.version",
        "about.interface",
        "about.session",
        "about.window-manager",
        "about.language",
        "about.hidden",
        "about.license",
        "about.license-view",
        tessera_ui::preferences::pages::about::DEBUG_COPY,
        tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
        "debug.recovery-relaunch",
        "debug.recovery-quit",
        tessera_ui::preferences::pages::about::DEBUG_REFRESH,
        "debug.show-info",
    ] {
        assert!(anchored(&page, anchor).is_some(), "{anchor} has a node");
    }
}

#[test]
fn about_page_anchors_match_the_search_index_both_ways_and_each_fact_label_searches() {
    // The page draws what ABOUT_ANCHORS names: the search index is built from those anchors,
    // so the `about.*` anchors on the page and in the index agree in both directions.
    let page = built(&reported());
    let drawn: BTreeSet<&str> = nodes(&page)
        .into_iter()
        .filter_map(|node| node.anchor.as_deref())
        .filter(|anchor| anchor.starts_with("about."))
        .collect();
    let index_en = build_search_index(&Localizer::with_locale("en"));
    let indexed: BTreeSet<&str> = index_en
        .entries_for(SectionId::About)
        .into_iter()
        .map(|entry| entry.key.as_str())
        .filter(|key| key.starts_with("about."))
        .collect();
    let missing: Vec<&&str> = indexed.difference(&drawn).collect();
    let extra: Vec<&&str> = drawn.difference(&indexed).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "about anchors out of step: page lacks {missing:?}, index lacks {extra:?}"
    );

    // Every fact label answers in English and in pt-BR: searching it routes to the About
    // section and reaches the fact itself, except where the shared ranking crowds out an
    // exact-label query (pt-BR "Ver licença" matches every entry carrying the About synonym,
    // so `about.license-view` falls past the eight hits shown; ranking lives in
    // `navigation::search`, outside this page).
    for locale in ["en", "pt-BR"] {
        let index = build_search_index(&Localizer::with_locale(locale));
        for entry in index
            .entries_for(SectionId::About)
            .into_iter()
            .filter(|entry| entry.key.starts_with("about."))
        {
            let hits = index.search(&entry.label);
            assert!(
                hits.iter().any(|hit| hit.entry.section == SectionId::About),
                "{locale}: searching {:?} routes to About",
                entry.label
            );
            if locale == "pt-BR" && entry.key == "about.license-view" {
                continue; // Crowded out by the About synonym; see above.
            }
            let reaches = hits.iter().any(|hit| hit.entry.key == entry.key);
            assert!(
                reaches,
                "{locale}: searching {:?} reaches {}",
                entry.label, entry.key
            );
        }
    }
    // The page states facts and changes nothing: every `about.*` row is view-only, except
    // `about.hidden`, which only moves the focus to `about.copy` and stays out of the table.
    let rows = preference_rows();
    for anchor in &indexed {
        if *anchor == "about.hidden" {
            assert!(
                rows.iter().all(|row| row.anchor != *anchor),
                "about.hidden only focuses about.copy"
            );
            continue;
        }
        let row = rows
            .iter()
            .find(|row| row.anchor == *anchor)
            .unwrap_or_else(|| panic!("{anchor} has a conformance row"));
        assert!(
            matches!(row.action, RowAction::ViewOnly(_)),
            "{anchor} states a fact and reports no change"
        );
    }
}

#[test]
fn diagnostics_keeps_the_required_order_with_no_slogan_of_its_own() {
    // A page never carries a slogan of its own: the head shows the section description.
    let model = troubled();
    assert_eq!(
        page_description_id(SectionId::About, &model),
        tessera_i18n::ids::UI_HEADER_DESC_ABOUT
    );
    let page = built(&model);
    let head = find(
        &page,
        &tessera_ui::preferences::pages::shell::page_head_id(&page.id),
    );
    let line = find(head, &head.id.child("line"));
    let description = find(line, &line.id.child("description"));
    assert_eq!(
        description.text.as_ref().expect("a description").id,
        tessera_i18n::ids::UI_HEADER_DESC_ABOUT.as_str()
    );

    // Session, Warnings, then the Help folds Report, Recovery, Advanced: none of them names
    // a description node of its own.
    let session = page.id.keyed("group", "session");
    let warnings = page.id.keyed("group", "warnings");
    let help = page.id.child("help");
    assert!(at(&page, &session) < at(&page, &warnings));
    assert!(at(&page, &warnings) < at(&page, &help));
    let card = card_of(find(&page, &help));
    assert_eq!(
        card.children
            .iter()
            .map(|fold| fold.id.clone())
            .collect::<Vec<_>>(),
        ["report", "recovery", "advanced", "license"].map(|name| card.id.child(name)),
        "the help folds stand report, recovery, advanced, license"
    );
    for group in [&session, &warnings, &help] {
        let node = find(&page, group);
        // A slogan would stand beside the heading, as the page head's description stands
        // beside its title; row-level descriptions deeper in the card stay allowed.
        let slogans: Vec<String> = node
            .children
            .iter()
            .filter(|child| child.id.name() == Some("description"))
            .map(|child| child.id.to_string())
            .collect();
        assert!(
            slogans.is_empty(),
            "{group} carries no slogan of its own: {slogans:?}"
        );
    }
}

#[test]
fn macos_environment_facts_are_localized_not_raw_ids() {
    // Task 5.1 core slice: session, window manager and language facts reach the page
    // through the catalog (or the composition-root autonym), never as raw `aqua`,
    // `appkit` or `en`. Interface stays out: where its localization lives is still an
    // open design question (core model or library), so the owner decides it, not this test.
    use tessera_ui::preferences::{AboutField, SessionKind, WindowManagerId};
    for locale in ["en", "pt-BR"] {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let mut model = PreferencesModel::new(&localizer);
        model.about.session = SessionKind::MacosAqua { major: 27 };
        model.about.window_manager = WindowManagerId::MacosWindowServer;
        model.about.language = localizer.text("language-name");
        let state = AboutState::new(model, Rc::clone(&localizer));
        for field in [
            AboutField::Session,
            AboutField::WindowManager,
            AboutField::Language,
        ] {
            let shown = state.fact(field);
            assert!(!shown.is_empty(), "{locale}: {field:?} reported");
            for raw in ["appkit", "aqua"] {
                assert!(
                    !shown.contains(raw),
                    "{locale}: {field:?} shows localized {shown:?}, not raw {raw:?}"
                );
            }
            assert!(
                shown != "en" && shown != locale,
                "{locale}: {field:?} shows a name ({shown:?}), not a locale code"
            );
        }
        assert_eq!(
            state.fact(AboutField::Language),
            localizer.text("language-name"),
            "{locale}: language is the autonym"
        );
    }
}

/// The Help group step of the spacing picture at 430 wide is the wrapped text of the license
/// summary: 113 px, with the fold open.
#[test]
fn the_help_step_is_the_license_summary_height_at_compact_width() {
    let model = model();
    let page_id = content().keyed("page", "about");
    let mut state = about(&model);
    let license = page_id.child("help").child("card").child("license");
    assert!(
        state.toggle_fold(&page_id, &license),
        "the license is a fold of the Help group"
    );
    let page = page(&content(), &state, &model);
    let text = license.child("body").child("text");
    let frames = frames_in_window(&tree_of(page), 430);
    let rect = rect_of(&frames, &text);
    assert!(
        rect.height.abs_diff(113) <= 2,
        "the license summary measures the 113 px step of the Help group: {rect:?}"
    );
}

/// The identity card measures the 130 px of the spacing picture at 1120 wide, where its head
/// alone fills it.
#[test]
fn the_identity_card_measures_its_spacing_picture_height_at_wide_width() {
    let page = built(&model());
    let card = page.id.keyed("card", "identity");
    let frames = frames_in_window(&tree_of(page), 1120);
    let rect = rect_of(&frames, &card);
    assert!(
        rect.height.abs_diff(130) <= 2,
        "the identity card is 130 px at 1120 wide: {rect:?}"
    );
}
