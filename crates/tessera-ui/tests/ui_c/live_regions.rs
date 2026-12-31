// SPDX-License-Identifier: GPL-3.0-or-later
//! Each live region (`role="status"`, `role="alert"`) is
//! declared on the core node that stands for it, with its kind: a status is polite, an alert
//! is assertive. The realizer then asks the peer of a live node to tell each change of its
//! text once; the first draw and a repeat tell nothing.

use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::navigation::{NavigationSearch, SearchEntry, SearchIndex};
use tessera_ui::preferences::pages::about::status_node;
use tessera_ui::preferences::pages::about_state::AboutStatus;
use tessera_ui::preferences::pages::areas::{self, MonitorTabs};
use tessera_ui::preferences::pages::layouts::{self, Refusals};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::notices::{Failure, banner, failure_band, toast};
use tessera_ui::preferences::pages::permission::{PermissionPageState, PermissionState};
use tessera_ui::preferences::pages::rows::refusal;
use tessera_ui::preferences::pages::rule_editor::{self, EditorView};
use tessera_ui::preferences::pages::rules;
use tessera_ui::preferences::pages::shell::{ShellOptions, ShellSearch, shell_with};
use tessera_ui::preferences::pages::shortcuts::{self};
use tessera_ui::preferences::rule_form::RuleForm;
use tessera_ui::preferences::sections::describe_command_shortcuts;
use tessera_ui::preferences::{
    AreasState, CycleState, OpenWindowRow, OpenWindows, PreferencesModel, RulesState,
    WindowPlacement, WorkspaceLayoutRow,
};
use tessera_ui::toolkit::component::{Level, Live, NodeKind, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::tray::TrayShortcut;
use tessera_ui::view_model::ShortcutsState;
use tessera_ui_test_support::test_support::RecordingFactory;

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content() -> NodeId {
    window().child("content")
}

fn english() -> Localizer {
    Localizer::with_locale("en")
}

/// The node under `node` (or `node` itself) whose id ends with `suffix`.
fn ending<'a>(node: &'a TreeNode, suffix: &str) -> &'a TreeNode {
    fn walk<'a>(node: &'a TreeNode, suffix: &str) -> Option<&'a TreeNode> {
        if node.id.to_string().ends_with(suffix) {
            return Some(node);
        }
        node.children.iter().find_map(|child| walk(child, suffix))
    }
    walk(node, suffix).unwrap_or_else(|| panic!("no node ends with {suffix} under {}", node.id))
}

fn open_window(app: &str, window: u64) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: String::new(),
        title: Some(app.to_owned()),
        placement: Some(WindowPlacement {
            output: None,
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), 0)
        }),
        workspace: Some(0),
    }
}

/// `.banner.error` and the band of a failed save (`saveBanner`, `kdeSaveBanner`) are alerts;
/// a banner that only informs or reports success is no live region.
#[test]
fn a_failure_banner_and_the_failure_band_are_alerts() {
    let parent = content();
    let failed = banner(
        &parent,
        "x",
        Level::Failure,
        [tessera_ui_test_support::adapters::unchecked_text("a")],
        None,
    );
    assert_eq!(failed.live, Some(Live::Assertive));
    for level in [Level::Info, Level::Success, Level::Warning] {
        let quiet = banner(
            &parent,
            "x",
            level,
            [tessera_ui_test_support::adapters::unchecked_text("a")],
            None,
        );
        assert_eq!(quiet.live, None, "{level:?}");
    }
    let band = failure_band(
        &parent,
        &Failure {
            title: None,
            lines: vec![tessera_ui_test_support::adapters::unchecked_text("a")],
            retry: tessera_ui_test_support::adapters::unchecked_text("b"),
        },
    );
    assert_eq!(band.live, Some(Live::Assertive));
}

/// The status line of the permissions page is a status; its hint is not a second one.
#[test]
fn the_permission_status_is_a_status_and_its_hint_is_not() {
    let mut page = PermissionPageState::new(&content());
    page.observe(false);
    let tree = page.tree();
    assert_eq!(ending(&tree, "/text/line:0").live, Some(Live::Polite));
    assert_eq!(ending(&tree, "/text/line:1").live, None);
}

/// `.bulk span[role=status]`: the count of the windows selected on the Areas page.
#[test]
fn the_count_of_the_selected_windows_is_a_status() {
    let mut model = PreferencesModel::new(&english());
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let windows = [open_window("Firefox", 10), open_window("Terminal", 11)];
    let mut state = AreasState::new(vec![(0, "Work".to_owned())], &windows, 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    let page = areas::page(
        &content(),
        &state,
        &model,
        &MonitorTabs::default(),
        None,
        None,
    );
    let bar = ending(&page, "/selection");
    assert_eq!(bar.children[0].kind, NodeKind::Info);
    assert_eq!(bar.children[0].live, Some(Live::Polite));
    assert_eq!(bar.live, None, "the bar is told through its count only");
}

fn rules_state(model: &PreferencesModel) -> RulesState {
    let windows = vec![open_window("org.mozilla.firefox", 10)];
    RulesState::new(
        model.clone(),
        Rc::new(english()),
        Rc::new(move || OpenWindows::Listed(windows.clone())),
        None,
    )
}

/// `.verdict[role=status]` of the rule test; `.reach[role=status]` and `#f-error[role=alert]`
/// of the rule editor.
#[test]
fn the_rule_verdict_and_reach_are_statuses_and_the_editor_error_is_an_alert() {
    let mut model = PreferencesModel::new(&english());
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let state = rules_state(&model);
    let page = rules::page(&content(), &state, &model, None, None);
    assert_eq!(ending(&page, "/test/verdict").live, Some(Live::Polite));

    let view = EditorView {
        error: Some(TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED)),
        ..EditorView::default()
    };
    let dialog = rule_editor::dialog(&window(), &RuleForm::default(), &state, &view);
    assert_eq!(ending(&dialog, "/reach").live, Some(Live::Polite));
    assert_eq!(ending(&dialog, "/banner:error").live, Some(Live::Assertive));
}

/// `.conflict[role=alert]` is the refusal a recorder shows; the line that names who holds a
/// combination is no live region.
#[test]
fn a_refused_shortcut_is_an_alert_and_the_holder_line_is_not() {
    let localizer = english();
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let rows = describe_command_shortcuts(&localizer, &model);
    let command = rows[0].command.clone();
    model
        .shortcuts
        .collisions
        .push(tessera_ui::preferences::ShortcutCollisionRow {
            command: command.clone(),
            accelerator: "<Super>j".into(),
            owner: "Another".into(),
        });
    let state = ShortcutsState {
        refused: Some((
            command.clone(),
            TextRef::new(tessera_i18n::ids::ERROR_UI_SHORTCUT_ACCELERATOR_INVALID),
        )),
        ..ShortcutsState::default()
    };
    let page = shortcuts::page(&content(), &model, &rows, &state);
    let row = ending(&page, &format!("/row:{command}"));
    assert_eq!(ending(row, "/refusal").live, Some(Live::Assertive));
    if let Some(conflict) = row
        .children
        .iter()
        .find(|node| node.id.to_string().ends_with("/conflict"))
    {
        assert_eq!(conflict.live, None);
    }
}

/// The line that says what a button of the About page did, and the line under a row that says
/// why its value was refused: what is said through its status toast and its alerts.
#[test]
fn the_about_outcome_is_a_status_and_a_refused_value_an_alert() {
    let mut status = AboutStatus::default();
    status.refreshed(true);
    let line = status_node(&content(), &status).expect("a line");
    assert_eq!(line.live, Some(Live::Polite));
    let refused = refusal(
        &content(),
        tessera_ui_test_support::adapters::unchecked_text("a"),
    );
    assert_eq!(refused.live, Some(Live::Assertive));
}

/// Each change of the permission state is told once, as a status; the first draw and a repeat
/// tell nothing.
#[test]
fn the_realizer_tells_each_change_of_a_live_text_once() {
    let factory = RecordingFactory::default();
    let mut realizer = Realizer::new(factory.clone());
    let localizer = english();
    let mut page = PermissionPageState::new(&content());
    let mut draw = |page: &PermissionPageState| {
        let tree = Tree::new(page.tree()).expect("a tree");
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realized");
        factory
            .take_told()
            .into_iter()
            .map(|(_, text, live)| (text, live))
            .collect::<Vec<_>>()
    };
    assert!(draw(&page).is_empty(), "the first draw tells nothing");
    let status = |state: PermissionState| {
        if state == PermissionState::Granted {
            return localizer.text("ui-permission-granted");
        }
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("state", state.message_id().text(&localizer));
        localizer.text_with("ui-permission-status", &args)
    };
    for trusted in [true, false, true] {
        page.observe(trusted);
        assert_eq!(
            draw(&page),
            [(status(page.state()), Live::Polite)],
            "{:?} is told once",
            page.state()
        );
        assert!(draw(&page).is_empty(), "a repeat tells nothing");
    }
    let mut fresh = PermissionPageState::new(&content());
    fresh.observe(false);
    assert_eq!(
        draw(&fresh),
        [(status(PermissionState::Denied), Live::Polite)]
    );
    let unknown = PermissionPageState::new(&content());
    assert_eq!(
        draw(&unknown),
        [(status(PermissionState::Unknown), Live::Polite)]
    );
}

/// `say()` is a status: a toast, with or without an action, is polite.
#[test]
fn a_toast_is_a_status() {
    let plain = toast(
        &content(),
        "saved",
        Level::Info,
        tessera_ui_test_support::adapters::unchecked_text("a"),
        None,
    );
    assert_eq!(plain.live, Some(Live::Polite));
    let undoable = toast(
        &content(),
        "saved",
        Level::Info,
        tessera_ui_test_support::adapters::unchecked_text("a"),
        Some(tessera_ui_test_support::adapters::unchecked_text("b")),
    );
    assert_eq!(undoable.live, Some(Live::Polite));
    assert_eq!(
        undoable.children[0].live, None,
        "the action is no second status"
    );
}

/// A toast that floats in is told once, with the layer it floats in drawn before it; the
/// first toast of a window is no first draw.
#[test]
fn the_realizer_tells_a_toast_once_when_it_comes() {
    let factory = RecordingFactory::default();
    let mut realizer = Realizer::new(factory.clone());
    let localizer = english();
    let layer = NodeId::root(Surface::Preferences).child("notices");
    let mut draw = |toast_node: Option<TreeNode>| {
        let root = TreeNode::new(layer.clone(), NodeKind::Group).with_children(toast_node);
        realizer
            .realize(
                &Tree::new(root).expect("a tree"),
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realized");
        factory
            .take_told()
            .into_iter()
            .map(|(_, text, live)| (text, live))
            .collect::<Vec<_>>()
    };
    assert!(draw(None).is_empty());
    let saved = toast(
        &layer,
        "saved",
        Level::Info,
        tessera_ui_test_support::adapters::unchecked_text("ui-feedback-saved"),
        None,
    );
    let said = localizer.text("ui-feedback-saved");
    assert_eq!(draw(Some(saved.clone())), [(said, Live::Polite)]);
    assert!(draw(Some(saved)).is_empty(), "a repeat tells nothing");
    assert!(draw(None).is_empty(), "the end of a toast tells nothing");
}

/// `<p class="vh" role="status">N atalhos</p>`: the count of the shortcuts the list shows is
/// a status, and it is told even when the list is empty ("0 atalhos"). It is not drawn.
#[test]
fn the_count_of_the_shortcuts_listed_is_a_status() {
    let localizer = english();
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let rows = describe_command_shortcuts(&localizer, &model);
    let page = shortcuts::page(&content(), &model, &rows, &ShortcutsState::default());
    let count = ending(&page, "/count");
    assert_eq!(count.live, Some(Live::Polite));
    assert!(count.text.is_none(), "the count is told, not drawn");
    assert_eq!(
        count.accessible_name.as_ref().map(|name| name.id.as_str()),
        Some("ui-shortcuts-count")
    );
    let none = ShortcutsState {
        query: "zzzz-no-such-command".to_owned(),
        ..ShortcutsState::default()
    };
    let page = shortcuts::page(&content(), &model, &rows, &none);
    assert_eq!(ending(&page, "/count").live, Some(Live::Polite));
}

fn shortcut_hint() -> TrayShortcut {
    TrayShortcut {
        control: false,
        alt: false,
        shift: false,
        super_key: true,
        key: "k".to_owned(),
    }
}

/// The popup of `query` over an index of `entries` controls named "Click speed".
fn search_popup(query: &str, entries: usize) -> TreeNode {
    let mut search = NavigationSearch::default();
    search.set_query(query);
    let index = SearchIndex::new(
        (0..entries)
            .map(|at| {
                SearchEntry::new(
                    &format!("a{at}"),
                    SectionId::Mouse,
                    "Click speed",
                    "click-speed",
                    &[],
                )
            })
            .collect(),
    );
    let tree = shell_with(
        |_| true,
        SectionId::Session,
        Some(true),
        &ShellOptions {
            search: Some(ShellSearch {
                query: &search,
                index: &index,
                shortcut: shortcut_hint(),
            }),
            ..ShellOptions::default()
        },
    );
    let popup = NodeId::root(Surface::Preferences)
        .child("window")
        .child("sidebar")
        .child("search")
        .child("popup");
    tree.get(&popup).expect("the popup").clone()
}

/// `<p role="status">Nada encontrado…</p>` and the count of the hits: what the search says
/// about its result is a status; the hits are not.
#[test]
fn what_the_search_says_about_its_result_is_a_status() {
    let found = search_popup("click", 1);
    let count = ending(&found, "/count");
    assert_eq!(count.live, Some(Live::Polite));
    for hit in found
        .children
        .iter()
        .filter(|node| node.kind == NodeKind::ListRow)
    {
        assert_eq!(hit.live, None);
    }
    let nothing = search_popup("zzzz", 1);
    assert_eq!(ending(&nothing, "/empty").live, Some(Live::Polite));
}

/// "Showing 8 of 12" holds the count, so a reader hears that line and not the count beside it.
#[test]
fn a_cut_list_of_results_says_how_many_it_shows_and_nothing_else() {
    use tessera_ui::preferences::navigation::SEARCH_RESULT_LIMIT;

    for (entries, said) in [
        (SEARCH_RESULT_LIMIT, "/count"),
        (SEARCH_RESULT_LIMIT + 4, "/more"),
    ] {
        let popup = search_popup("click", entries);
        let live: Vec<_> = popup
            .children
            .iter()
            .filter(|node| node.live.is_some())
            .map(|node| node.id.clone())
            .collect();
        assert_eq!(live, [ending(&popup, said).id.clone()], "{entries} results");
    }
}

/// The line that says where a layout is in use changes when the layout is put in use: the
/// core declares it a status, so no library posts that change itself.
#[test]
fn the_line_that_says_where_a_layout_is_in_use_is_a_status() {
    let localizer = english();
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = vec![WorkspaceLayoutRow {
        workspace: 0,
        name: "Work".to_owned(),
        layout: LayoutId::Tall,
    }];
    let page = layouts::page(
        &content(),
        &CycleState::new(&model, &localizer),
        &model,
        &Refusals::default(),
        Vec::new(),
    );
    assert_eq!(ending(&page, "/copy/in-use").live, Some(Live::Polite));
    assert_eq!(ending(&page, "/copy/name").live, None);
}

/// What an input of a page came to (a layout that moved, a rule removed) and what a retry
/// answered is told through the voice of the notices: a live status that draws nothing, new
/// for each thing said, so the same words said twice are told twice.
#[test]
fn what_a_page_announces_is_told_through_the_voice_each_time() {
    let layer = NodeId::root(Surface::Preferences).child("notices");
    let mut notices = NoticesState::new(layer.clone(), content(), false, false);
    assert!(notices.voice().is_none(), "nothing said, no voice");

    let factory = RecordingFactory::default();
    let mut realizer = Realizer::new(factory.clone());
    let localizer = english();
    let mut draw = |notices: &NoticesState| {
        let root = TreeNode::new(layer.clone(), NodeKind::Group).with_children(notices.voice());
        realizer
            .realize(
                &Tree::new(root).expect("a tree"),
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realized");
        factory
            .take_told()
            .into_iter()
            .map(|(_, text, live)| (text, live))
            .collect::<Vec<_>>()
    };
    assert!(draw(&notices).is_empty(), "the first draw tells nothing");

    let said = TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ADDED)
        .arg("name", TextArg::Data("Tall".to_owned()));
    notices.announce(said.clone());
    let voice = notices.voice().expect("a voice");
    assert_eq!(voice.live, Some(Live::Polite));
    assert!(voice.text.is_none(), "the voice is told, not drawn");
    let told = draw(&notices);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].1, Live::Polite);
    assert!(
        draw(&notices).is_empty(),
        "a repeat of the draw tells nothing"
    );

    notices.announce(said);
    assert_eq!(
        draw(&notices),
        told,
        "the same words said again are told again"
    );
}

#[test]
fn one_failure_is_announced_once_across_the_band_toast_and_voice() {
    use tessera_ui::preferences::{ChangeFailure, PreferencesChange, SessionTerms};

    for failure in [
        ChangeFailure::Rejected("Value refused".into()),
        ChangeFailure::NotSaved {
            message: "Write failed".into(),
            detail: "private diagnostic".into(),
        },
    ] {
        let factory = RecordingFactory::default();
        let mut realizer = Realizer::new(factory.clone());
        let mut notices = NoticesState::new(window(), content(), true, false);
        let mut draw = |state: &NoticesState| {
            let root = TreeNode::new(window(), NodeKind::Window)
                .with_child(TreeNode::new(content(), NodeKind::Group).with_children(state.band()))
                .with_children(state.toast())
                .with_children(state.voice());
            realizer
                .realize(
                    &Tree::new(root).expect("notice tree"),
                    &DrawnValues::DEFAULT,
                    &english(),
                    Placement::Containers,
                )
                .expect("notice peers");
            factory.take_told()
        };
        assert!(draw(&notices).is_empty());
        notices.record(
            &PreferencesChange::SetWindowMargins(false),
            &Err(failure.clone()),
            SessionTerms::default(),
        );
        let told = draw(&notices);
        assert_eq!(told.len(), 1);
        assert!(!told[0].1.is_empty());
        assert!(!told[0].1.contains("private diagnostic"));
        assert!(draw(&notices).is_empty());
        if let ChangeFailure::NotSaved { message, .. } = &failure {
            let hint = english().text("ui-feedback-not-saved-detail-hint");
            for _ in 0..2 {
                notices.record(
                    &PreferencesChange::SetWindowMargins(false),
                    &Err(failure.clone()),
                    SessionTerms::default(),
                );
                let repeated = draw(&notices);
                assert_eq!(repeated.len(), 1);
                assert_eq!(repeated[0].2, Live::Assertive);
                assert_eq!(repeated[0].1.matches(message.as_str()).count(), 1);
                assert_eq!(repeated[0].1.matches(hint.as_str()).count(), 1);
                assert!(!repeated[0].1.contains("private diagnostic"));
                assert!(draw(&notices).is_empty());
            }
        }
        notices.expire();
        assert!(draw(&notices).is_empty());
    }
}

/// The band keeps its words when a second change fails to save for the same reason; the toast
/// has other words for a rule, so the toast is what the reader hears.
#[test]
fn a_second_failure_under_the_same_band_is_told_once() {
    use tessera_ui::preferences::{ChangeFailure, PreferencesChange, RuleSource, SessionTerms};

    let factory = RecordingFactory::default();
    let mut realizer = Realizer::new(factory.clone());
    let mut notices = NoticesState::new(window(), content(), true, false);
    let mut draw = |state: &NoticesState| {
        let root = TreeNode::new(window(), NodeKind::Window)
            .with_child(TreeNode::new(content(), NodeKind::Group).with_children(state.band()))
            .with_children(state.toast())
            .with_children(state.voice());
        realizer
            .realize(
                &Tree::new(root).expect("notice tree"),
                &DrawnValues::DEFAULT,
                &english(),
                Placement::Containers,
            )
            .expect("notice peers");
        factory.take_told().len()
    };
    assert_eq!(draw(&notices), 0);
    for change in [
        PreferencesChange::SetWindowMargins(false),
        PreferencesChange::SetRuleEnabled {
            source: RuleSource::Floating { index: 0 },
            enabled: false,
        },
    ] {
        let failure = ChangeFailure::NotSaved {
            message: "Write failed".into(),
            detail: "private diagnostic".into(),
        };
        notices.record(&change, &Err(failure), SessionTerms::default());
        assert_eq!(draw(&notices), 1, "{change:?}");
    }
}
