// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_editor_types_the_application_and_the_title_in_text_fields() {
    let setup = Setup::default();
    let (state, model) = setup.session();
    let mut page = Rig::new(
        RulesPageState::new(window(), state, Box::new(move || model.clone())),
        |_| Ok(()),
    );
    page.open_new_rule(Some("org.mozilla.firefox"), Some("Mozilla Firefox"));

    let when = dialog_id().child("when");
    let app = when.child("app").child("entry");
    let title = when.child("title").child("entry");
    let dialog = page.dialog().expect("the editor is open");
    assert_eq!(
        dialog.get(&app).expect("the application field").kind,
        NodeKind::TextField,
        "the application reports every change, not only the committed one"
    );
    assert_eq!(
        dialog.get(&title).expect("the title field").kind,
        NodeKind::TextField,
        "the title reports every change, not only the committed one"
    );

    page.on_event(&app, Edit::Text("org.mozilla.thunderbird".into()));
    page.on_event(&title, Edit::Text("Thunderbird".into()));

    let dialog = page.dialog().expect("the editor is open");
    assert_eq!(
        dialog.get(&app).expect("the application field").state,
        NodeState::Text("org.mozilla.thunderbird".into()),
        "the form holds the application the reader typed"
    );
    assert_eq!(
        dialog.get(&title).expect("the title field").state,
        NodeState::Text("Thunderbird".into()),
        "the form holds the title the reader typed"
    );
}

#[test]
fn the_match_and_regex_groups_lead_with_a_section_space() {
    let setup = Setup::default();
    let new = editor_over(&setup, &RuleForm::default(), false, None);
    let group = new
        .get(&dialog_id().child("when").child("match"))
        .expect("the match group");
    assert_eq!(group.layout.lead, Some(Spacing::Section));
    let regex = editor_over(&written_by_hand(), &edited(&written_by_hand()), true, None);
    let group = regex
        .get(&dialog_id().child("when").child("regex"))
        .expect("the regex group");
    assert_eq!(group.layout.lead, Some(Spacing::Section));
    assert_eq!(
        group.layout.weight,
        tessera_ui::toolkit::layout::Weight::Regular,
        "the label of a kept expression has no weight of its own"
    );
}

#[test]
fn the_rule_editor_matches_the_golden() {
    let setup = Setup::default();
    let new = editor_over(&setup, &RuleForm::default(), false, None);
    let edit = editor_over(&with_title(), &edited(&with_title()), true, None);
    let regex = editor_over(&written_by_hand(), &edited(&written_by_hand()), true, None);
    let no_areas = Setup {
        areas: false,
        ..Setup::default()
    };
    let without_areas = editor_over(&no_areas, &RuleForm::default(), false, None);
    let no_picker = Setup {
        picker: false,
        ..Setup::default()
    };
    let without_picker = editor_over(&no_picker, &RuleForm::default(), false, None);
    let failed = editor_over(
        &setup,
        &RuleForm::default(),
        false,
        Some(TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED)),
    );
    insta::assert_snapshot!(
        "rule_editor",
        outlined(&[
            ("new rule", &new),
            ("edit, title", &edit),
            ("edit, hand-written pattern", &regex),
            ("no areas", &without_areas),
            ("no click picker", &without_picker),
            ("save failed", &failed),
        ])
    );
}

#[test]
fn the_rules_page_matches_the_golden() {
    let listed = page_over(&Setup::default(), false);
    let removed = page_over(&Setup::default(), true);
    let no_areas = page_over(
        &Setup {
            areas: false,
            ..Setup::default()
        },
        false,
    );
    let by_hand = page_over(&written_by_hand(), false);
    let no_windows = page_over(
        &Setup {
            windows: Vec::new(),
            ..Setup::default()
        },
        false,
    );
    insta::assert_snapshot!(
        "rules",
        outlined(&[
            ("rules", &listed),
            ("a rule was removed", &removed),
            ("no areas", &no_areas),
            ("hand-written pattern", &by_hand),
            ("no open window", &no_windows),
        ])
    );
}

/// The head of a page puts the description at the start and its action at the end of the line
/// (`.page-head { justify-content: space-between }`): the line declares the end it sets its
/// buttons at, so a provider that stacks the line does not leave the button after the text.
#[test]
fn the_new_rule_button_ends_the_line_of_the_head() {
    let tree = page_over(&Setup::default(), false);
    let new = rules::new_id(&content().keyed("page", "rules"));
    let line = tree
        .nodes()
        .find(|node| node.children.iter().any(|child| child.id == new))
        .expect("the head line holds the New rule button");
    assert_eq!(
        line.layout.buttons,
        Some(tessera_ui::toolkit::layout::Align::End)
    );
}

/// The match options run in one row, one InlineOption gap apart (`.radios.inline`, wrapped
/// lines InlineOptionLine apart), and form groups are a Section apart.
#[test]
fn the_match_options_form_a_row_one_inline_option_gap_apart_and_the_groups_a_section_apart() {
    let tree = editor_over(&Setup::default(), &RuleForm::default(), false, None);
    let frames = frames_of(&tree);
    let when = dialog_id().child("when");
    let radios: Vec<&Frame> = ["app", "contains"]
        .into_iter()
        .map(|key| frame_of(&frames, &when.child("match").keyed("option", key)))
        .collect();
    let group = node_of(&tree, &when.child("match"));
    assert_eq!(group.layout.axis, Axis::Horizontal);
    assert!(
        group.layout.wrap,
        "the options flow on when the dialog is narrow"
    );
    assert_eq!(group.layout.line_gap, Some(Spacing::InlineOptionLine));
    assert_eq!(radios[1].rect.y, radios[0].rect.y, "aligned in one row");
    assert_eq!(
        radios[1].rect.x,
        radios[0].rect.x + radios[0].rect.width + Table.spacing(Spacing::InlineOption),
        "one InlineOption gap apart"
    );

    let groups: Vec<&Frame> = ["when", "then", "reach", "apply"]
        .iter()
        .map(|name| frame_of(&frames, &dialog_id().child(name)))
        .collect();
    for pair in groups.windows(2) {
        assert_eq!(
            pair[1].rect.y,
            pair[0].rect.y + pair[0].rect.height + SECTION,
            "the groups of the form are a Section apart"
        );
    }
}

#[test]
fn a_control_and_its_help_line_are_a_tight_gap_apart() {
    let tree = editor_over(&Setup::default(), &RuleForm::default(), false, None);
    let frames = frames_of(&tree);
    let then = dialog_id().child("then");
    let float = frame_of(&frames, &then.child("float").child("switch"));
    let help = frame_of(&frames, &then.child("float").child("help"));
    assert_eq!(help.rect.y, float.rect.y + float.rect.height + TIGHT);
}

/// The owner's report, second defect: the dialog shrank when a row went away.
#[test]
fn no_form_state_changes_the_dialog_or_shrinks_its_declared_size() {
    let states = [
        (Setup::default(), RuleForm::default(), false),
        (
            Setup::default(),
            RuleForm {
                floats: false,
                ..RuleForm::default()
            },
            false,
        ),
        (
            Setup::default(),
            RuleForm {
                area: Some(1),
                ..RuleForm::default()
            },
            false,
        ),
        (
            Setup::default(),
            RuleForm {
                match_by: RuleMatch::TitleContains,
                title: "Inbox".to_owned(),
                ..RuleForm::default()
            },
            false,
        ),
        (written_by_hand(), edited(&written_by_hand()), true),
        (
            Setup {
                picker: false,
                ..Setup::default()
            },
            RuleForm::default(),
            false,
        ),
        (
            Setup {
                areas: false,
                ..Setup::default()
            },
            RuleForm::default(),
            false,
        ),
    ];
    let reference = editor_over(&Setup::default(), &RuleForm::default(), false, None);
    let reference = reference.root().children[0].layout;
    for (setup, form, editing) in &states {
        for error in [
            None,
            Some(TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED)),
        ] {
            let tree = editor_over(setup, form, *editing, error);
            let dialog = &tree.root().children[0];
            assert_eq!(dialog.id, dialog_id());
            assert_eq!(dialog.kind, NodeKind::Dialog);
            assert_eq!(dialog.layout, reference);
            assert_eq!(dialog.layout.pad, Some(Spacing::Page));
            assert_eq!(dialog.layout.gap, Some(Spacing::Section));
        }
    }
    // The node declares the size; the table gives it its value.
    let size = dialog_size(&reference_node(&Setup::default()).layout, &Table);
    assert_eq!(
        size,
        Size {
            width: Table.metric(Measure::FormDialogWidth),
            height: Table.metric(Measure::FormDialogMinHeight)
        }
    );
}

#[test]
fn the_area_switch_and_its_choice_exist_together_and_only_where_the_system_has_areas() {
    let named = RuleForm {
        area: Some(1),
        ..RuleForm::default()
    };
    let with = editor_over(&Setup::default(), &named, false, None);
    assert!(has(&with, "/area/switch") && has(&with, "/area/choice"));
    let choice = with
        .get(&dialog_id().child("then").child("area").child("choice"))
        .expect("the choice exists");
    assert_eq!(
        (choice.options.len(), choice.selected),
        (2, Some(1)),
        "the area the rule names is listed and chosen"
    );

    let without = editor_over(
        &Setup {
            areas: false,
            ..Setup::default()
        },
        &RuleForm::default(),
        false,
        None,
    );
    assert!(!has(&without, "/area") && !has(&without, "/area/switch"));
}
#[test]
fn rule_effects_follow_prototype_order_when_areas_are_available() {
    let form = RuleForm {
        area: Some(1),
        ..RuleForm::default()
    };
    let tree = editor_over(&Setup::default(), &form, false, None);
    let then = tree
        .get(&dialog_id().child("then"))
        .expect("the effect group exists");

    assert_eq!(
        then.children
            .iter()
            .map(|child| child.id.clone())
            .collect::<Vec<_>>(),
        [
            dialog_id().child("then").child("float"),
            dialog_id().child("then").child("area"),
            dialog_id().child("then").child("open-in-main"),
            dialog_id().child("then").child("sticky"),
            dialog_id().child("then").child("open-fullscreen"),
        ],
    );
}

#[test]
fn rows_of_the_form_exist_only_in_the_state_that_shows_them() {
    let plain = editor_over(&Setup::default(), &RuleForm::default(), false, None);
    assert!(has(&plain, "/match") && !has(&plain, "/regex") && !has(&plain, "/title"));
    assert!(
        has(&plain, "/windows"),
        "a new rule offers the open windows"
    );
    assert!(has(&plain, "/pick"), "the session can pick by click");
    assert!(!has(&plain, "/banner:error"));

    let titled = editor_over(
        &Setup::default(),
        &RuleForm {
            match_by: RuleMatch::TitleExact,
            ..RuleForm::default()
        },
        false,
        None,
    );
    assert!(has(&titled, "/title"));

    let (hand, hand_form) = (written_by_hand(), edited(&written_by_hand()));
    let regex = editor_over(&hand, &hand_form, true, None);
    assert!(has(&regex, "/regex") && !has(&regex, "/match"));
    assert!(
        has(&regex, "/windows"),
        "an edit offers the open windows as a new rule does"
    );

    let unpicked = editor_over(
        &Setup {
            picker: false,
            ..Setup::default()
        },
        &RuleForm::default(),
        false,
        None,
    );
    assert!(!has(&unpicked, "/pick"));

    let failed = editor_over(
        &Setup::default(),
        &RuleForm::default(),
        false,
        Some(TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED)),
    );
    assert!(has(&failed, "/banner:error"));
}

/// The help under a check box starts at its text, past the box (`.check small`).
#[test]
fn the_help_under_a_check_box_starts_at_its_text() {
    let tree = editor_over(&Setup::default(), &RuleForm::default(), false, None);
    for check in [
        dialog_id().child("then").child("float").child("switch"),
        dialog_id().child("apply").child("switch"),
    ] {
        let node = tree.get(&check).expect("the check box");
        assert_eq!(
            node.layout.note_inset,
            Some(Measure::RadioTitleInset),
            "{check}"
        );
    }
}

#[test]
fn the_reach_box_names_each_window_the_rule_reaches_and_two_equal_windows_stay_two_nodes() {
    let setup = Setup {
        windows: vec![firefox(), firefox(), untitled_firefox()],
        ..Setup::default()
    };
    let form = RuleForm {
        app: "org.mozilla.firefox".to_owned(),
        ..RuleForm::default()
    };
    let tree = editor_over(&setup, &form, false, None);
    let reach = tree
        .get(&dialog_id().child("reach"))
        .expect("the reach box exists");
    let windows: Vec<&TreeNode> = reach
        .children
        .iter()
        .filter(|node| node.kind == NodeKind::Note && node.id.to_string().contains("window"))
        .collect();
    assert_eq!(windows.len(), 3);
    // Each item names the window by its title alone, as `reachHTML` lists `w.title`: the app
    // is the rule's own. A window with no title says so.
    let shown: Vec<TextArg> = windows
        .iter()
        .map(|node| {
            let text = node.text.clone().expect("an item has a text");
            text.args
                .into_iter()
                .find(|(name, _)| *name == "window")
                .expect("the window")
                .1
        })
        .collect();
    assert_eq!(
        shown,
        [
            TextArg::Data("Mozilla Firefox".to_owned()),
            TextArg::Data("Mozilla Firefox".to_owned()),
            TextArg::Text(TextRef::new(tessera_i18n::ids::UI_WINDOW_PICKER_NO_TITLE)),
        ]
    );
    let count = tree
        .get(&dialog_id().child("reach").child("count"))
        .and_then(|node| node.text.clone())
        .expect("the headline");
    assert_eq!(count.id, "ui-rule-editor-preview-count");
    assert_eq!(count.args, [("count", TextArg::Count(3))]);
}

#[test]
fn the_page_keys_each_row_by_its_source_and_title_and_only_area_rules_move() {
    let tree = page_over(&Setup::default(), false);
    let ids = ids_of(&tree);
    let key = |source: &str| format!("row:{source}");
    for expected in [
        "rules.floating-0.enabled#0",
        "rules.floating-1.enabled#0",
        "rules.floating-1.enabled#1",
        "rules.assignment-0.enabled#0",
        "rules.assignment-1.enabled#0",
    ] {
        assert!(
            ids.iter().any(|id| id.ends_with(&key(expected))),
            "{expected} is a row of its own: {ids:?}"
        );
    }
    let moving: Vec<&String> = ids.iter().filter(|id| id.contains("/move-")).collect();
    assert_eq!(
        moving.len(),
        4,
        "two area rules, two buttons each: {moving:?}"
    );
    assert!(moving.iter().all(|id| id.contains("assignment")));
}

/// The title of the page is the shell's (the header names the section): the page opens with the
/// line that holds the call to action, the button that adds a rule, set at the end.
#[test]
fn the_page_opens_with_the_button_that_adds_a_rule_and_repeats_no_title() {
    let tree = page_over(&Setup::default(), false);
    let page = node_of(&tree, &rules::page_id(&content()));
    let head = page.children.first().expect("the page has children");
    assert_eq!(
        head.id,
        tessera_ui::preferences::pages::shell::page_head_id(&page.id)
    );
    let new = node_of(&tree, &rules::new_id(&page.id));
    assert_eq!(new.kind, NodeKind::Button);
    assert!(new.prominent, "the call to action of the page");
    assert_eq!(new.symbol, Some(Symbol::Plus));
    assert_eq!(
        new.text,
        Some(TextRef::new(tessera_i18n::ids::UI_RULES_NEW))
    );
    assert!(tree.get(&page.id.child("title")).is_none());
}

/// The rule editor's refusal banner speaks its lines as one accessible name: each line a row
/// in the order the banner lists them, an empty list says nothing, and the editor's own
/// refusal speaks its reason alone.
#[test]
fn the_refusal_banner_lines_compose_in_order_and_an_empty_list_says_nothing() {
    let localizer = Localizer::with_locale("en");
    let banner = notices::banner(
        &dialog_id(),
        "error",
        Level::Failure,
        ["first", "second", "third"].map(TextRef::verbatim),
        None,
    );
    let rows: Vec<String> = banner.children[0]
        .children
        .iter()
        .map(|row| {
            row.id
                .to_string()
                .rsplit('/')
                .next()
                .expect("a keyed row")
                .to_owned()
        })
        .collect();
    assert_eq!(
        rows,
        ["line:0", "line:1", "line:2"],
        "the lines keep the banner's order"
    );
    assert_eq!(
        banner
            .accessible_name
            .as_ref()
            .expect("the banner speaks its lines")
            .resolve(&localizer),
        "first\nsecond\nthird"
    );

    let empty = notices::banner(&dialog_id(), "error", Level::Failure, Vec::new(), None);
    assert!(empty.children[0].children.is_empty(), "no line, no row");
    assert_eq!(
        empty
            .accessible_name
            .as_ref()
            .expect("the banner still speaks its empty list")
            .resolve(&localizer),
        ""
    );

    let failed = editor_over(
        &Setup::default(),
        &RuleForm::default(),
        false,
        Some(TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED)),
    );
    let refusal = node_of(&failed, &dialog_id().keyed("banner", "error"));
    assert_eq!(
        refusal
            .accessible_name
            .as_ref()
            .expect("the refusal speaks its reason")
            .resolve(&localizer),
        "Could not save the rule. Your entries are still here. Try again."
    );
}
///
/// The tester card stands right under the page head, before the floating and area rule
/// lists (task 1.2): the new-rule button already leads the page from the head line.
#[test]
fn the_tester_comes_before_the_rule_lists() {
    let tree = page_over(&Setup::default(), false);
    let page = node_of(&tree, &rules::page_id(&content()));
    let order: Vec<String> = page
        .children
        .iter()
        .map(|child| child.id.to_string())
        .collect();
    let head = tessera_ui::preferences::pages::shell::page_head_id(&page.id).to_string();
    let tester = page.id.child("test").to_string();
    let areas = page.id.child("areas").to_string();
    let exceptions = page.id.child("exceptions").to_string();
    let at = |id: &str| {
        order
            .iter()
            .position(|child| child == id)
            .unwrap_or_else(|| panic!("{id} is on the page: {order:?}"))
    };
    assert_eq!(order[0], head, "the head leads the page: {order:?}");
    assert_eq!(order[1], tester, "the tester follows the head: {order:?}");
    assert!(
        at(&tester) < at(&areas),
        "tester before area rules: {order:?}"
    );
    assert!(
        at(&tester) < at(&exceptions),
        "tester before floating rules: {order:?}"
    );
    let tester_node = node_of(&tree, &page.id.child("test"));
    assert_eq!(tester_node.kind, NodeKind::Card);
    assert_eq!(tester_node.look, Look::Tester);
}
