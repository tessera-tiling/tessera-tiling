// SPDX-License-Identifier: GPL-3.0-or-later
//! Host-neutral behavior tests of the WinUI `WindowController` integration (`WinUiApp`,
//! `WinUiChangePort`, `WinUiRenderer`, `WinUiHost`): page edits, notices/retry, Rules editor
//! modal separation, About warnings/copy, Layouts add-to-cycle sheet, Shortcuts tabs/compact rows,
//! Mouse navigation links, refusal rollback, and controller-owned `ANSWER_TIMEOUT`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::preferences::change_port::ANSWER_TIMEOUT;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{build_search_index, search_node};
use tessera_ui::preferences::pages::about::{self, Action};
use tessera_ui::preferences::pages::areas::follow_control;
use tessera_ui::preferences::pages::dialogs::{DialogRequest, window_id};
use tessera_ui::preferences::pages::layouts;
use tessera_ui::preferences::pages::shortcuts::{filter_key, keycap_titles_on};
use tessera_ui::preferences::pages::{rule_editor, rules};
use tessera_ui::preferences::sections::{
    ShortcutFilter, describe_command_shortcuts, shortcut_filter_choices,
};
use tessera_ui::preferences::window_controller::{TimerId, WindowInput};
use tessera_ui::preferences::{
    ModifierNames, OpenWindows, OrderArrow, PreferencesChange, PreferencesModel, RuleSource,
    ShortcutCollisionRow,
};
use tessera_ui::toolkit::component::{Level, Look, NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::event::reorder::ordered_rows;
use tessera_ui::toolkit::layout::{Compact, Span};
use tessera_ui::{ChangeFailure, SectionId};
use tessera_ui_test_support::conformance::rapid_moves;
use tessera_ui_windows::ChangeResponse;
use tessera_ui_windows::preferences::window::{
    DetachedOwner, OwnerChannel, WinUiApp, WinUiPlatform, content_id,
};

type PendingReplies = Rc<RefCell<Vec<(u64, Receiver<ChangeResponse>)>>>;

struct TestRig {
    app: Rc<WinUiApp>,
    owner: DetachedOwner,
    pending_replies: PendingReplies,
    copied: Rc<RefCell<Vec<String>>>,
    timers: Rc<RefCell<Vec<(TimerId, Duration)>>>,
}

impl TestRig {
    fn new(model: PreferencesModel) -> Self {
        let (channel, owner) = OwnerChannel::detached();
        let pending_replies: PendingReplies = Rc::new(RefCell::new(Vec::new()));
        let copied = Rc::new(RefCell::new(Vec::new()));
        let timers = Rc::new(RefCell::new(Vec::new()));
        let platform = WinUiPlatform {
            arm_timer: {
                let timers = Rc::clone(&timers);
                Rc::new(move |id, duration| timers.borrow_mut().push((id, duration)))
            },
            copy: {
                let copied = Rc::clone(&copied);
                Rc::new(move |text| {
                    copied.borrow_mut().push(text.to_owned());
                    None
                })
            },
            wait_change: {
                let pending_replies = Rc::clone(&pending_replies);
                Rc::new(move |id, rx| pending_replies.borrow_mut().push((id, rx)))
            },
            ..WinUiPlatform::headless()
        };
        let app = WinUiApp::new(model, OpenWindows::Unsupported, channel, platform);
        Self {
            app,
            owner,
            pending_replies,
            copied,
            timers,
        }
    }

    fn open(&self, section: SectionId) {
        self.app.post(WindowInput::Open {
            page: Some(section.id().to_owned()),
        });
    }

    fn answer_all(
        &self,
        model: &PreferencesModel,
        answer: Result<(), ChangeFailure>,
    ) -> Vec<PreferencesChange> {
        let asked = self.owner.answer_changes(model, answer);
        let waiting: Vec<_> = self.pending_replies.borrow_mut().drain(..).collect();
        for (id, rx) in waiting {
            if let Ok(response) = rx.try_recv() {
                self.app.complete_change(id, response);
            }
        }
        asked
    }

    fn nodes_of(&self, kind: NodeKind) -> Vec<TreeNode> {
        Tree::new(self.app.page_tree().expect("page rendered"))
            .expect("valid page tree")
            .nodes()
            .filter(|node| node.kind == kind)
            .cloned()
            .collect()
    }
}

fn toggle_follow(rig: &TestRig) {
    let tree = Tree::new(rig.app.page_tree().expect("page rendered")).expect("the page is a tree");
    let switch = tree
        .nodes()
        .find(|node| node.kind == NodeKind::Switch && follow_control(&node.id).is_some())
        .expect("the Areas page offers the follow switch");
    let NodeState::Checked(on) = switch.state else {
        panic!("the follow switch reports its value");
    };
    rig.app
        .post(WindowInput::Edit(switch.id.clone(), Edit::Toggle(!on)));
}

#[test]
fn a_setting_saved_on_the_areas_page_reaches_the_windows_toast() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Session);
    assert!(rig.app.notices().toast().is_none(), "no toast yet");

    toggle_follow(&rig);
    assert_eq!(rig.pending_replies.borrow().len(), 1);
    assert!(
        rig.timers
            .borrow()
            .iter()
            .any(|(_, duration)| *duration == ANSWER_TIMEOUT),
        "controller owns ANSWER_TIMEOUT"
    );

    let asked = rig.answer_all(&model, Ok(()));
    assert_eq!(asked.len(), 1, "one change was sent");
    let toast = rig
        .app
        .notices()
        .toast()
        .expect("the saved setting floats a toast");
    assert_eq!(toast.level, Level::Info);
}

#[test]
fn a_setting_the_configuration_cannot_write_puts_the_band_on_the_page_and_its_button_resends() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let failure = ChangeFailure::NotSaved {
        message: "Disk full".to_owned(),
        detail: String::new(),
    };
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Session);
    toggle_follow(&rig);
    let first = rig.answer_all(&model, Err(failure));

    let localizer = rig.app.localizer();
    let band = rig
        .nodes_of(NodeKind::Banner)
        .into_iter()
        .find(|node| node.level == Level::Failure)
        .expect("the failure band stands on the page");
    let lines: Vec<_> = band.children[0]
        .children
        .iter()
        .filter_map(|line| line.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect();
    assert_eq!(lines.first().map(String::as_str), Some("Disk full"));

    let retry = band.children[1].id.clone();
    rig.app.post(WindowInput::Edit(retry, Edit::Press));
    let second = rig.answer_all(&model, Ok(()));
    assert_eq!(first.len(), 1);
    assert_eq!(second, first, "the band button sent the same change again");
}

#[test]
fn toggling_a_rule_switch_sends_set_rule_enabled_through_the_controller() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![
        FloatingBundle::new("org.mozilla.firefox"),
        FloatingBundle::new("org.gnome.Calculator"),
    ];
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Rules);
    let switch = Tree::new(rig.app.page_tree().expect("page rendered"))
        .expect("the page is a tree")
        .nodes()
        .find(|node| {
            node.kind == NodeKind::Switch
                && node.id.to_string().ends_with("controls/enabled")
                && matches!(node.state, NodeState::Checked(true))
        })
        .expect("the Rules page offers one switch per rule")
        .id
        .clone();

    rig.app.post(WindowInput::Edit(switch, Edit::Toggle(false)));
    let asked = rig.answer_all(&model, Ok(()));
    assert_eq!(
        asked.as_slice(),
        &[PreferencesChange::SetRuleEnabled {
            source: RuleSource::Floating { index: 0 },
            enabled: false,
        }]
    );
}

#[test]
fn an_open_rule_editor_is_separate_from_the_page_tree() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Rules);
    let add_rule = rules::new_id(&rules::page_id(&content_id()));

    assert!(rig.app.page_dialog().is_none(), "the editor starts closed");
    rig.app.post(WindowInput::Edit(add_rule, Edit::Press));

    let page = Tree::new(rig.app.page_tree().expect("page rendered")).expect("page tree");
    assert!(
        page.nodes().all(|node| node.kind != NodeKind::Dialog),
        "the modal editor is not embedded in the page"
    );
    let dialog = rig
        .app
        .page_dialog()
        .expect("the editor is exposed separately");
    assert_eq!(dialog.root().kind, NodeKind::Dialog);
    assert_eq!(
        dialog.root().id,
        tessera_ui::preferences::pages::rule_editor::dialog_id(&window_id())
    );

    let cancel = dialog.root().id.child("footer").child("cancel");
    rig.app.post(WindowInput::Edit(cancel, Edit::Press));
    assert!(rig.app.page_dialog().is_none(), "cancel closes the editor");
    assert!(
        rig.answer_all(&model, Ok(())).is_empty(),
        "opening and cancelling does not save"
    );
}

#[test]
fn the_about_warning_turns_to_shortcuts_on_the_conflicts_tab() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: "swap-screen-cw".to_owned(),
        accelerator: "<Alt>space".to_owned(),
        owner: "the desktop".to_owned(),
    });
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::About);
    let page = content_id().keyed("page", SectionId::About.id());
    let button = rig
        .nodes_of(NodeKind::Button)
        .into_iter()
        .find(|node| about::action_of(&page, &node.id) == Some(Action::OpenShortcuts))
        .expect("the warning carries a way to the Shortcuts page")
        .id;

    rig.app.post(WindowInput::Edit(button, Edit::Press));
    assert_eq!(rig.app.shown(), SectionId::Shortcuts);
    let checked: Vec<String> = Tree::new(rig.app.page_tree().expect("page rendered"))
        .expect("the page is a tree")
        .nodes()
        .filter(|node| node.state == NodeState::Checked(true))
        .filter_map(|node| node.id.key("chip").map(str::to_owned))
        .collect();
    assert_eq!(checked, [filter_key(ShortcutFilter::Conflicts)]);
    assert!(rig.answer_all(&model, Ok(())).is_empty());
}

#[test]
fn the_copy_button_copies_the_version_and_environment() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::About);
    let page = content_id().keyed("page", SectionId::About.id());
    let button = rig
        .nodes_of(NodeKind::Button)
        .into_iter()
        .find(|node| about::action_of(&page, &node.id) == Some(Action::Copy))
        .expect("the About page carries the copy button")
        .id;

    rig.app.post(WindowInput::Edit(button, Edit::Press));
    let copied = rig
        .copied
        .borrow()
        .last()
        .cloned()
        .expect("the button copies the version and environment");
    let localizer = Localizer::with_locale("en");
    assert!(copied.starts_with("Tessera "), "{copied}");
    assert!(
        copied.contains(&localizer.text("ui-label-about-license")),
        "{copied}"
    );
    assert!(rig.answer_all(&model, Ok(())).is_empty());
}

#[test]
fn the_add_to_cycle_request_opens_the_sheet_and_a_choice_adds_the_layout() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Layouts);
    let add = layouts::add_id(&layouts::page_id(&content_id()));
    assert!(rig.app.question().is_none(), "the sheet starts closed");

    rig.app.post(WindowInput::Edit(add, Edit::Press));
    let sheet = rig.app.question().expect("the request opens the sheet");
    assert_eq!(sheet.root().kind, NodeKind::Sheet);
    let card = sheet
        .nodes()
        .find(|node| node.kind == NodeKind::Card)
        .expect("the sheet offers the layouts outside the cycle")
        .id
        .clone();

    rig.app.post(WindowInput::Edit(card, Edit::Press));
    assert!(rig.app.question().is_none(), "a choice closes the sheet");
    let asked = rig.answer_all(&model, Ok(()));
    assert_eq!(asked.len(), 1);
    assert!(matches!(
        &asked[0],
        PreferencesChange::SetLayoutCycle(cycle) if !cycle.is_empty()
    ));
}

#[test]
fn the_shortcuts_tabs_are_the_core_filter_choices_with_no_extra_tab() {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Shortcuts);
    let page = Tree::new(rig.app.page_tree().expect("page rendered")).expect("page tree");
    let tabs: Vec<String> = page
        .nodes()
        .filter(|node| node.kind == NodeKind::Chip)
        .filter_map(|node| node.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect();
    let rows = describe_command_shortcuts(&localizer, &model);
    let conflicts = rows.iter().filter(|row| row.conflict.is_some()).count();
    let expected: Vec<String> = shortcut_filter_choices(&rows)
        .into_iter()
        .map(|filter| filter.caption(&localizer, conflicts))
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(tabs, expected);
    assert_eq!(
        keycap_titles_on(ModifierNames::Win, "<Alt><Shift>space", &localizer),
        ["Alt", "Shift", "Space"]
    );
}

#[test]
fn compact_shortcut_rows_keep_recorder_change_and_more_in_order() {
    use tessera_i18n::ids::UI_SHORTCUTS_MORE;
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    let rig = TestRig::new(model);
    rig.open(SectionId::Shortcuts);
    let page = Tree::new(rig.app.page_tree().expect("page rendered")).expect("page tree");
    let controls: Vec<_> = page
        .nodes()
        .filter(|node| {
            node.kind == NodeKind::Group
                && node
                    .children
                    .iter()
                    .any(|child| child.kind == NodeKind::MenuButton)
        })
        .collect();
    assert!(!controls.is_empty());
    for group in controls {
        let kinds: Vec<NodeKind> = group.children.iter().map(|child| child.kind).collect();
        assert_eq!(
            kinds,
            [
                NodeKind::ShortcutRecorder,
                NodeKind::Button,
                NodeKind::MenuButton
            ]
        );
        assert_eq!(group.children[2].layout.span_compact, Span::Full);
        assert_eq!(group.layout.compact, Compact::Wrap);
        assert_eq!(
            group.children[2]
                .text
                .as_ref()
                .map(|text| text.resolve(&localizer)),
            Some(localizer.text(UI_SHORTCUTS_MORE.as_str()))
        );
    }
}

#[test]
fn the_mouse_open_shortcuts_action_selects_the_shortcuts_page() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rig = TestRig::new(model);
    rig.open(SectionId::Mouse);
    let page = Tree::new(rig.app.page_tree().expect("page rendered")).expect("page tree");
    let link = page
        .nodes()
        .find(|node| node.kind == NodeKind::Link && node.opens == Some(SectionId::Shortcuts))
        .expect("the Mouse page links to Shortcuts")
        .id
        .clone();
    rig.app.post(WindowInput::Edit(link, Edit::Press));
    assert_eq!(rig.app.shown(), SectionId::Shortcuts);
}

#[test]
fn a_refused_rule_switch_restores_the_row_and_shows_the_failure_band() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![FloatingBundle::new("org.mozilla.firefox")];
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Rules);
    let switch = Tree::new(rig.app.page_tree().expect("page rendered"))
        .expect("the page is a tree")
        .nodes()
        .find(|node| {
            node.kind == NodeKind::Switch
                && node.id.to_string().ends_with("controls/enabled")
                && matches!(node.state, NodeState::Checked(true))
        })
        .expect("the Rules page offers a switch for the rule")
        .id
        .clone();

    rig.app
        .post(WindowInput::Edit(switch.clone(), Edit::Toggle(false)));
    let asked = rig.answer_all(&model, Err(ChangeFailure::Rejected("read only".to_owned())));
    assert_eq!(asked.len(), 1);

    let after = Tree::new(rig.app.page_tree().expect("page rendered")).expect("page tree");
    assert_eq!(
        after.get(&switch).map(|node| &node.state),
        Some(&NodeState::Checked(true)),
        "the switch returns to its confirmed state after a refusal"
    );
    let band = rig
        .nodes_of(NodeKind::Banner)
        .into_iter()
        .find(|node| node.level == Level::Failure)
        .expect("the refusal stands in the failure band");
    let shown: String = band
        .children
        .iter()
        .flat_map(|group| &group.children)
        .filter_map(|line| line.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(shown.contains("read only"), "refusal reason shown: {shown}");
}

#[test]
fn controller_timer_turns_missing_answer_into_no_answer_and_ignores_late_reply() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Session);

    rig.app
        .post(WindowInput::Submit(PreferencesChange::SetTilingEnabled(
            true,
        )));
    assert_eq!(rig.pending_replies.borrow().len(), 1);
    let &(timer_id, duration) = rig
        .timers
        .borrow()
        .last()
        .expect("controller armed ANSWER_TIMEOUT");
    assert_eq!(duration, ANSWER_TIMEOUT);

    rig.app.post(WindowInput::Timer(timer_id));
    assert!(
        rig.app.notices().band().is_some(),
        "no-answer failure is visible in notices"
    );
    assert!(rig.app.notices().toast().is_none(), "no saved toast");

    let asked = rig.answer_all(&model, Ok(()));
    assert_eq!(asked.len(), 1);
    assert!(
        rig.app.notices().toast().is_none(),
        "late Ok reply after timeout must not float a saved toast"
    );
}

#[test]
fn search_suggestions_come_from_core_index_and_titles_from_core_shell() {
    let en = Localizer::with_locale("en");
    let model = PreferencesModel::new(&en);
    let rig = TestRig::new(model);
    rig.open(SectionId::Application);
    assert_eq!(rig.app.window_title(), en.text("ui-preferences-title"));
    assert_eq!(
        rig.app.search_placeholder(),
        en.text("ui-nav-search-placeholder")
    );
    assert_eq!(
        rig.app.search_shortcut_hint(),
        Some(en.text("ui-nav-search-shortcut"))
    );
    assert!(rig.app.search_suggestions().is_empty());

    rig.app.post(WindowInput::Search("a".to_owned()));
    assert!(rig.app.search_shortcut_hint().is_none());
    let listed = rig.app.search_suggestions();
    assert!(!listed.is_empty());
    for hit in &listed {
        assert!(hit.label.ends_with(&hit.section.title(&en)));
    }
}

#[test]
fn a_cut_list_of_results_ends_with_the_line_that_says_so() {
    let en = Localizer::with_locale("en");
    let model = PreferencesModel::new(&en);
    let (hits, total) = build_search_index(&en)
        .offered(&model)
        .search_with_total("a");
    assert!(total > hits.len(), "the list leaves results out");
    let rig = TestRig::new(model);
    rig.open(SectionId::Application);
    assert_eq!(rig.app.search_note(), None, "nothing is searched yet");

    rig.app.post(WindowInput::Search("a".to_owned()));
    let line = en.text_with(
        "ui-nav-search-showing-of",
        &tessera_i18n::FluentArgs::from_iter([
            ("shown", hits.len() as u128),
            ("total", total as u128),
        ]),
    );
    assert_eq!(rig.app.search_note(), Some(line));
}

#[test]
fn a_search_without_results_has_a_message_and_a_button_that_clears_it() {
    let en = Localizer::with_locale("en");
    let rig = TestRig::new(PreferencesModel::new(&en));
    rig.open(SectionId::Application);
    rig.app.post(WindowInput::Search("zzzz".to_owned()));

    let messages = rig.app.search_messages();
    let texts: Vec<_> = messages
        .iter()
        .filter_map(|node| Some(node.text.as_ref()?.resolve(&en)))
        .collect();
    assert_eq!(
        texts,
        [
            en.text("ui-nav-search-nothing-found"),
            en.text("ui-nav-search-clear")
        ]
    );
    assert!(
        messages.iter().all(|node| node.live.is_none()),
        "the region of the window says the message, and the drawn text does not repeat it"
    );
    assert_eq!(rig.app.search_note(), None, "no list, no line at its end");

    let clear = messages[1].id.clone();
    rig.app.post(WindowInput::Edit(clear, Edit::Press));
    assert_eq!(rig.app.search_query(), "");
    assert!(rig.app.search_messages().is_empty());
    assert_eq!(rig.app.host().focused(), Some(&search_node()));
}

#[test]
fn a_confirmed_cycle_move_is_handed_to_the_screen_reader() {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Layouts);
    assert!(rig.app.host().announced().is_none(), "nothing is said yet");

    let page = Tree::new(rig.app.page_tree().expect("page rendered")).expect("page tree");
    let rows: Vec<_> = page
        .nodes()
        .filter(|node| node.look == Look::CycleRow)
        .map(|node| node.id.clone())
        .collect();
    rig.app.post(WindowInput::Drop {
        node: rows[0].clone(),
        onto: rows[1].clone(),
    });
    let asked = rig.answer_all(&model, Ok(()));
    assert!(matches!(
        asked.as_slice(),
        [PreferencesChange::SetLayoutCycle(_)]
    ));
    let host = rig.app.host();
    let said = host
        .announced()
        .expect("the confirmed move is announced")
        .resolve(&localizer);
    assert!(said.contains("moved to position 2 of"), "{said}");
    assert_eq!(host.announce_seq(), 1, "each announcement is raised once");
}

#[test]
fn undo_from_the_sidebar_submits_the_previous_value_once() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    let before = model.main_pane_ratio_percent;
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Layouts);
    let edit = PreferencesChange::SetMainPaneRatio(before + 1);
    rig.app.post(WindowInput::Submit(edit.clone()));
    model.main_pane_ratio_percent += 1;
    assert_eq!(rig.answer_all(&model, Ok(())), [edit]);
    assert_eq!(rig.app.notices().toast().unwrap().children.len(), 1);
    rig.app.post(WindowInput::SectionPicked(SectionId::Mouse));
    rig.app.post(WindowInput::Undo);
    model.main_pane_ratio_percent = before;
    assert_eq!(
        rig.answer_all(&model, Ok(())),
        [PreferencesChange::SetMainPaneRatio(before)]
    );
}

fn assert_a_repeat_moves_the_same_row(section: SectionId) {
    let mut model = rapid_moves::model();
    let rig = TestRig::new(model.clone());
    rig.open(section);
    let opened = rig.app.host().focus_seq();
    rig.app.land_focus(opened);
    let row = |place: usize| {
        let page = Tree::new(rig.app.page_tree().expect("page rendered")).expect("page tree");
        ordered_rows(&page)
            .nth(place)
            .expect("three rows")
            .id
            .clone()
    };
    let mut press = |pressed: usize, from: usize| {
        let moved = if section == SectionId::Rules {
            PreferencesChange::MoveWorkspaceAssignment {
                index: from,
                to: from + 1,
            }
        } else {
            let mut cycle = model.layouts.active_cycle.clone();
            cycle.swap(from, from + 1);
            PreferencesChange::SetLayoutCycle(cycle)
        };
        rapid_moves::advance(&mut model, &moved);
        rig.app.order(row(pressed), OrderArrow::Down);
        assert_eq!(
            rig.answer_all(&model, Ok(())),
            [moved],
            "the key at place {pressed} moves the row at place {from}"
        );
    };
    press(0, 0);
    // The keyboard is still on the first place, where the neighbour stands now.
    press(0, 1);

    assert_eq!(rig.app.row_under_way(), Some(row(2)));
    let landed = rig.app.host().focus_seq();
    rig.app.land_focus(landed - 1);
    assert_eq!(rig.app.row_under_way(), Some(row(2)), "an older focus");
    rig.app.land_focus(landed);
    assert_eq!(rig.app.row_under_way(), None);
    press(0, 0);
}

#[test]
fn a_repeated_order_key_moves_the_same_layout_until_the_keyboard_is_back_on_it() {
    assert_a_repeat_moves_the_same_row(SectionId::Layouts);
}

#[test]
fn a_repeated_order_key_moves_the_same_rule_until_the_keyboard_is_back_on_it() {
    assert_a_repeat_moves_the_same_row(SectionId::Rules);
}

/// The tray asks for Preferences, or for the page on the screen, while a rule is being written.
#[test]
fn a_request_for_an_open_window_keeps_the_page_and_the_rule_in_the_editor() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Rules);
    let add_rule = rules::new_id(&rules::page_id(&content_id()));
    rig.app.post(WindowInput::Edit(add_rule, Edit::Press));
    let field = rule_editor::dialog_id(&window_id())
        .child("when")
        .child("app")
        .child("entry");
    let text = |rig: &TestRig| Some(rig.app.page_dialog()?.get(&field)?.state.clone());
    rig.app.post(WindowInput::Edit(
        field.clone(),
        Edit::Text("firef".to_owned()),
    ));
    let written = Some(NodeState::Text("firef".to_owned()));
    assert_eq!(text(&rig), written);

    model.tiling_enabled = !model.tiling_enabled;
    for page in [None, Some(SectionId::Rules)] {
        let (channel, _owner) = OwnerChannel::detached();
        rig.app
            .open_page(page, model.clone(), OpenWindows::Unsupported, channel);
        assert_eq!(rig.app.shown(), SectionId::Rules, "{page:?}");
        assert_eq!(text(&rig), written, "{page:?}");
    }

    let (channel, _owner) = OwnerChannel::detached();
    let other = Some(SectionId::Application);
    rig.app
        .open_page(other, model, OpenWindows::Unsupported, channel);
    assert_eq!(rig.app.shown(), SectionId::Application);
    assert!(
        rig.app.page_dialog().is_none(),
        "another page has no editor"
    );
}

/// The page that stays shows what changed in the session.
#[test]
fn a_request_for_an_open_window_brings_the_session_to_the_page_that_stays() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.follow_space_thrown_windows = false;
    let rig = TestRig::new(model.clone());
    rig.open(SectionId::Session);
    let follows = |rig: &TestRig| {
        rig.nodes_of(NodeKind::Switch)
            .into_iter()
            .find(|node| follow_control(&node.id).is_some())
            .map(|node| node.state)
    };
    assert_eq!(follows(&rig), Some(NodeState::Checked(false)));

    model.general.follow_space_thrown_windows = true;
    let (channel, _owner) = OwnerChannel::detached();
    rig.app
        .open_page(None, model, OpenWindows::Unsupported, channel);
    assert_eq!(follows(&rig), Some(NodeState::Checked(true)));
}

/// WinUI closes the dialog of a question itself, and the close box takes a question along.
#[test]
fn a_question_that_has_ended_keeps_no_key_from_the_window() {
    let rig = TestRig::new(PreferencesModel::new(&Localizer::with_locale("en")));
    for (end, how) in [
        (WindowInput::QuestionClosed, "an answer"),
        (WindowInput::Closed, "the close box"),
    ] {
        rig.open(SectionId::Rules);
        assert!(!rig.app.has_modal());
        rig.app.post(WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: None,
        });
        assert!(rig.app.has_modal());
        rig.app.post(end);
        assert!(!rig.app.has_modal(), "the question is over after {how}");
    }
}
