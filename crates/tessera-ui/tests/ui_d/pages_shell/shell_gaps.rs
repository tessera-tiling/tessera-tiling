// SPDX-License-Identifier: GPL-3.0-or-later
//! What a library needs to build the sidebar, the permissions row, the search popup, the header
//! warning and the window phase from the core alone: the tree and the state say it,
//! the library only translates.

use tessera_ui::preferences::navigation::{
    NavGroup, NavRow, NavigationSearch, SearchEntry, SearchIndex, navigation_rows,
};
use tessera_ui::preferences::pages::permission;
use tessera_ui::preferences::pages::shell::{
    ShellOptions, ShellSearch, nav_item_id, paused_resume_id, search_status, shell_with,
};
use tessera_ui::preferences::pages::shell_state::{OPENING_PAGE, ShellState, WindowPhase};
use tessera_ui::toolkit::component::{Level, Symbol, TextArg};
use tessera_ui::tray::TrayShortcut;

use super::*;

/// The list of the sidebar: the parent of its captions and nav rows.
fn list() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("sidebar")
        .child("list")
}

fn build(options: &ShellOptions) -> Tree {
    shell_with(|_| true, SectionId::Application, Some(true), options)
}

fn text_id(node: &TreeNode) -> &str {
    node.text.as_ref().expect("a text").id.as_str()
}

#[test]
fn the_plain_shell_realizes_catalog_group_titles() {
    let plain = shell(|_| true, SectionId::Application, Some(true));
    let localizer = Localizer::with_locale("pt-BR");
    let children = &plain.get(&list()).expect("sidebar list").children;
    let titles: Vec<_> = children
        .iter()
        .filter(|child| child.kind == NodeKind::Info)
        .map(|child| {
            child
                .text
                .as_ref()
                .expect("group title")
                .resolve(&localizer)
        })
        .collect();
    let expected: Vec<_> = NavGroup::ALL
        .into_iter()
        .filter_map(NavGroup::message_id)
        .map(|id| localizer.text(id.as_str()))
        .collect();
    assert_eq!(titles, expected);
}

#[test]
fn the_sidebar_has_a_caption_before_the_rows_of_each_titled_group_and_a_symbol_per_row() {
    let tree = build(&ShellOptions::default());
    let children = &tree.get(&list()).expect("sidebar list").children;
    let expected: Vec<String> = navigation_rows(SectionId::all())
        .into_iter()
        .map(|row| match row {
            NavRow::Caption(group) => group.message_id().unwrap().as_str().to_owned(),
            NavRow::Item(section) => section.message_id().as_str().to_owned(),
            NavRow::Separator => "separator".to_owned(),
        })
        .collect();
    let listed: Vec<String> = children
        .iter()
        .map(|child| match child.kind {
            NodeKind::Separator => {
                assert!(child.decorative && child.text.is_none());
                "separator".to_owned()
            }
            _ => text_id(child).to_owned(),
        })
        .collect();
    assert_eq!(listed, expected);
    for child in children.iter().filter(|c| c.kind == NodeKind::NavItem) {
        let section = tessera_ui::preferences::pages::nav::section_of(&child.id).expect("section");
        assert_eq!(child.symbol, Some(Symbol::Section(section)));
    }
    assert!(
        children
            .iter()
            .filter(|c| c.kind == NodeKind::Info)
            .all(|c| c.symbol.is_none())
    );
}

#[test]
fn a_group_whose_sections_are_all_left_out_has_no_caption() {
    let tree = shell_with(
        |section| section.group() != NavGroup::Input,
        SectionId::Application,
        None,
        &ShellOptions::default(),
    );
    let ids: Vec<&str> = tree
        .get(&list())
        .expect("sidebar list")
        .children
        .iter()
        .map(text_id_of)
        .collect();
    assert!(!ids.contains(&"ui-nav-label-input"));
    assert!(ids.contains(&"ui-nav-label-general"));
}

#[test]
fn the_permissions_row_exists_only_while_the_state_lists_it_and_leads_the_general_group() {
    let state = ShellState::default();
    let tree = build(&ShellOptions {
        permission: state.permission_row(),
        ..ShellOptions::default()
    });
    assert!(
        tree.nodes()
            .all(|n| n.text.as_ref().map(|t| t.id.as_str())
                != Some(permission::GROUP_TITLE.as_str()))
    );

    state.set_permission_listed(true);
    let tree = build(&ShellOptions {
        permission: state.permission_row(),
        ..ShellOptions::default()
    });
    let children = &tree.get(&list()).expect("sidebar list").children;
    assert_eq!(
        text_id(&children[0]),
        NavGroup::General.message_id().expect("titled").as_str()
    );
    assert_eq!(children[0].kind, NodeKind::Info);
    assert_eq!(text_id(&children[1]), permission::GROUP_TITLE.as_str());
    assert_eq!(children[1].kind, NodeKind::NavItem);
    assert_eq!(children[1].id, state.permission_nav_row());
    assert_eq!(
        text_id(&children[2]),
        SectionId::Application.message_id().as_str(),
        "the rows of the group follow it"
    );
}

#[test]
fn the_permissions_title_requires_the_permission_capability() {
    let state = ShellState::default();
    state.open_page(tessera_ui::PERMISSIONS_PAGE);
    let tree = build(&ShellOptions {
        permission: state.permission_row(),
        ..ShellOptions::default()
    });
    assert!(!state.permission_open(), "not listed");
    assert!(
        tree.nodes()
            .all(|n| n.text.as_ref().map(|t| t.id.as_str())
                != Some(permission::GROUP_TITLE.as_str()))
    );

    state.set_permission_listed(true);
    state.open_page(tessera_ui::PERMISSIONS_PAGE);
    let tree = build(&ShellOptions {
        permission: state.permission_row(),
        ..ShellOptions::default()
    });
    assert!(
        tree.nodes()
            .any(|n| n.text.as_ref().map(|t| t.id.as_str())
                == Some(permission::GROUP_TITLE.as_str()))
    );
}

#[test]
fn the_permissions_row_carries_the_permission_symbol() {
    let state = ShellState::default();
    state.set_permission_listed(true);
    let tree = build(&ShellOptions {
        permission: state.permission_row(),
        ..ShellOptions::default()
    });
    let row = tree
        .get(&state.permission_nav_row())
        .expect("permission row");
    assert_eq!(row.symbol, Some(Symbol::Permission));
}

#[test]
fn a_press_on_the_permissions_row_opens_it_and_the_selected_row_follows() {
    let state = ShellState::default();
    assert!(
        !state.on_edit(&state.permission_nav_row(), Edit::Press),
        "not listed yet"
    );
    state.set_permission_listed(true);
    assert!(state.on_edit(&state.permission_nav_row(), Edit::Press));
    assert!(state.permission_open());
    assert_eq!(state.selected_nav_row(), state.permission_nav_row());
    state.select(SectionId::Rules);
    assert!(!state.permission_open());
    assert_eq!(state.selected_nav_row(), nav_item_id(SectionId::Rules));
}

#[test]
fn a_permissions_page_no_longer_listed_is_dropped_and_the_window_starts_over() {
    let state = ShellState::default();
    state.set_permission_listed(true);
    state.select(SectionId::Rules);
    state.set_permission_listed(false);
    assert_eq!(state.shown(), SectionId::Rules, "a section page is kept");

    state.set_permission_listed(true);
    state.open_page(tessera_ui::PERMISSIONS_PAGE);
    assert!(state.permission_open());
    state.set_permission_listed(false);
    assert!(!state.permission_open());
    assert_eq!(state.shown(), OPENING_PAGE);
}

#[test]
fn the_page_asked_for_wins_and_the_permissions_slug_needs_the_row() {
    let state = ShellState::default();
    state.open_page(tessera_ui::PERMISSIONS_PAGE);
    assert!(!state.permission_open(), "not listed");
    state.open_page(SectionId::Mouse.id());
    assert_eq!(state.shown(), SectionId::Mouse);
    state.set_permission_listed(true);
    state.open_page(tessera_ui::PERMISSIONS_PAGE);
    state.open_page(SectionId::Mouse.id());
    assert!(!state.permission_open());
}

fn index() -> SearchIndex {
    SearchIndex::new(vec![
        SearchEntry::new("a", SectionId::Mouse, "Click speed", "click-speed", &[]),
        SearchEntry::new("b", SectionId::Rules, "Click rule", "click-rule", &[]),
    ])
}

fn popup(query: &str) -> TreeNode {
    let mut search = NavigationSearch::default();
    search.set_query(query);
    let index = index();
    let tree = build(&ShellOptions {
        search: Some(ShellSearch {
            query: &search,
            index: &index,
            shortcut: super_k(),
        }),
        ..ShellOptions::default()
    });
    tree.get(&tessera_ui::preferences::navigation::search_node().child("popup"))
        .expect("popup")
        .clone()
}

#[test]
fn an_empty_query_shows_the_hint_and_no_results() {
    let mut search = NavigationSearch::default();
    search.set_query("");
    let index = index();
    let tree = build(&ShellOptions {
        search: Some(ShellSearch {
            query: &search,
            index: &index,
            shortcut: super_k(),
        }),
        ..ShellOptions::default()
    });
    let node = tessera_ui::preferences::navigation::search_node();
    assert!(
        tree.get(&node.child("popup"))
            .expect("popup")
            .children
            .is_empty()
    );
    let hint = tree.get(&node.child("hint")).expect("the shortcut hint");
    assert_eq!(
        hint.accelerator
            .as_ref()
            .map(|a| (a.super_key, a.key.as_str())),
        Some((true, "k"))
    );
}

/// A library that draws the hits itself says what the popup says, and draws it only under a list
/// that leaves hits out.
#[test]
fn the_status_of_a_search_is_the_one_its_popup_declares() {
    let words = Localizer::with_locale("en");
    let whole = tessera_ui::preferences::navigation::build_search_index(&words);
    let status = |query: &str, index: &SearchIndex| {
        let mut search = NavigationSearch::default();
        search.set_query(query);
        search_status(&search, index, &words).map(|said| (said.text, said.under_answers))
    };
    let (_, total) = whole.search_with_total("window");
    assert_eq!(
        status("window", &whole),
        Some((format!("Showing 8 of {total}"), true))
    );
    assert_eq!(
        status("click", &index()),
        Some(("2 results".to_owned(), false))
    );
    assert_eq!(
        status("zzzzqqqq", &whole),
        Some((words.text("ui-nav-search-nothing-found"), false))
    );
    assert_eq!(status(" ", &whole), None);
}

#[test]
fn a_query_with_hits_lists_them_with_the_count_and_what_opening_one_says() {
    let popup = popup("click");
    let hits: Vec<&TreeNode> = popup
        .children
        .iter()
        .filter(|c| c.kind == NodeKind::ListRow)
        .collect();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].opens, Some(SectionId::Mouse));
    assert_eq!(hits[0].anchor.as_deref(), Some("click-speed"));
    assert_eq!(hits[0].text, Some(TextRef::verbatim("Click speed")));
    assert_eq!(
        hits[0].summary,
        Some(TextRef::new(SectionId::Mouse.message_id()))
    );
    let opened = hits[0]
        .children
        .iter()
        .find(|c| c.kind == NodeKind::Toast)
        .expect("opened notice");
    assert_eq!(text_id(opened), "ui-nav-result-opened");
    assert_eq!(opened.text.as_ref().expect("text").args.len(), 2);
    let count = popup
        .children
        .iter()
        .find(|c| c.id == popup.id.child("count"))
        .expect("count");
    assert!(count.text.is_none(), "the count is announced, not drawn");
    let said = count.accessible_name.as_ref().expect("announced");
    assert_eq!(said.id, "ui-nav-search-result-count");
    assert_eq!(said.args, vec![("count", TextArg::Count(2))]);
    assert!(
        popup
            .children
            .iter()
            .all(|c| text_id_of(c) != "ui-nav-search-no-results")
    );
}

fn text_id_of(node: &TreeNode) -> &str {
    node.text.as_ref().map_or("", |t| t.id.as_str())
}
#[test]
fn a_query_without_hits_says_nothing_found_and_what_to_try() {
    let popup = popup("zzzz");
    assert!(popup.children.iter().all(|c| c.kind != NodeKind::ListRow));
    let ids: Vec<&str> = popup.children.iter().map(text_id_of).collect();
    assert_eq!(ids, ["ui-nav-search-nothing-found", "ui-nav-search-clear"]);
}

#[test]
fn unreadable_window_lists_turn_the_organization_line_into_a_warning_with_its_hint() {
    let tree = build(&ShellOptions {
        unreadable: true,
        ..ShellOptions::default()
    });
    let header = NodeId::root(Surface::Preferences)
        .child("window")
        .child("header");
    let line = tree.get(&header.child("organization")).expect("line");
    assert_eq!(text_id(line), "ui-header-window-lists-unreadable");
    assert_eq!(line.level, Level::Warning);
    let hint = tree.get(&header.child("organization-hint")).expect("hint");
    assert_eq!(text_id(hint), "ui-header-window-lists-unreadable-hint");

    let tree = build(&ShellOptions {
        unreadable: true,
        permission_pane:
            tessera_ui::preferences::pages::permission::PermissionPane::AppProtectionOverride,
        ..ShellOptions::default()
    });
    let hint = tree.get(&header.child("organization-hint")).expect("hint");
    assert_eq!(
        text_id(hint),
        "ui-header-window-lists-unreadable-hint-override"
    );

    let tree = build(&ShellOptions::default());
    assert_eq!(
        tree.get(&header.child("organization")).expect("line").level,
        Level::Info
    );
    assert!(tree.get(&header.child("organization-hint")).is_none());
}

#[test]
fn a_missing_permission_pauses_the_header_and_offers_no_resume() {
    let header = NodeId::root(Surface::Preferences)
        .child("window")
        .child("header");
    let switch = header.keyed("row", tessera_ui::preferences::edit::ControlId::Tiling.id());
    for tiling in [true, false] {
        let shell = |permission_missing| {
            shell_with(
                |_| true,
                SectionId::Application,
                Some(tiling),
                &ShellOptions {
                    permission_missing,
                    unreadable: true,
                    ..ShellOptions::default()
                },
            )
        };
        let missing = shell(true);
        let line = missing.get(&header.child("organization")).expect("line");
        assert_eq!(text_id(line), "ui-header-tiling-paused");
        assert!(missing.get(&header.child("organization-hint")).is_none());
        let node = missing.get(&switch).expect("switch");
        assert_eq!(node.state, NodeState::Checked(false));
        assert!(!node.enabled);
        for said in [&node.disabled_reason, &node.accessible_name] {
            assert_eq!(
                said.as_ref().map(|text| text.id.as_str()),
                Some("ui-header-tiling-switch-permission")
            );
        }
        assert!(missing.get(&paused_resume_id()).is_none());

        let granted = shell(false);
        let node = granted.get(&switch).expect("switch");
        assert_eq!(node.state, NodeState::Checked(tiling));
        assert!(node.enabled && node.disabled_reason.is_none());
        assert_eq!(granted.get(&paused_resume_id()).is_some(), !tiling);
    }
}

#[test]
fn the_phase_holds_rebuilds_back_while_a_sheet_is_open() {
    let mut phase = WindowPhase::<u8>::default();
    assert!(!phase.sheet_open() && !phase.is_stale());
    phase.sheet_opened();
    phase.sheet_opened();
    assert!(!phase.mark_stale(1), "a sheet is open: the rebuild waits");
    assert!(!phase.mark_stale(2), "the last one wins");
    assert!(phase.sheet_open());
    assert_eq!(phase.sheet_closed(), None, "one sheet is still open");
    assert_eq!(phase.sheet_closed(), Some(2));
    // The handed-back rebuild reopens the window, which replaces it because it is still stale.
    assert!(!phase.sheet_open() && phase.is_stale());
}

#[test]
fn a_stale_window_is_replaced_once_and_a_sheet_over_it_keeps_it_stale() {
    let mut phase = WindowPhase::<u8>::default();
    assert!(phase.mark_stale(1));
    assert!(phase.is_stale());
    assert!(phase.take_stale());
    assert!(!phase.is_stale());

    phase.mark_stale(1);
    phase.sheet_opened();
    assert!(phase.is_stale());
    assert!(!phase.take_stale(), "not while a sheet is open");
    assert_eq!(phase.sheet_closed(), None);
    assert!(phase.is_stale());
}

#[test]
fn a_rebuild_asked_while_stale_is_deferred_to_the_close_of_the_sheet() {
    let mut phase = WindowPhase::<u8>::default();
    phase.mark_stale(1);
    phase.defer(3);
    assert!(!phase.sheet_open(), "defer waits for a sheet, none is open");
    phase.sheet_opened();
    phase.defer(4);
    assert_eq!(phase.sheet_closed(), Some(4));
}

fn super_k() -> TrayShortcut {
    TrayShortcut {
        control: false,
        alt: false,
        shift: false,
        super_key: true,
        key: "k".to_owned(),
    }
}

/// The window names the page as the sidebar does, also when the page has a longer heading.
#[test]
fn the_header_names_the_page_as_its_row() {
    use tessera_ui::preferences::navigation::{ContributedSection, SectionDescriptor};
    static HEADED: SectionDescriptor = SectionDescriptor {
        id: SectionId::Contributed(ContributedSection::of(&HEADED)),
        slug: "headed",
        heading_id: Some(tessera_i18n::ids::UI_SECTION_ACTIONS),
        ..*SectionId::Application.descriptor()
    };
    let section = SectionId::Contributed(ContributedSection::of(&HEADED));
    assert_ne!(section.heading_id(), section.message_id());
    let tree = shell(|_| true, section, None);
    assert_eq!(
        tree.get(&window_header()).unwrap().text,
        Some(TextRef::new(section.message_id()))
    );
}
