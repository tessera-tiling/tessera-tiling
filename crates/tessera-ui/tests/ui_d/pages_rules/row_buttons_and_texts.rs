// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The buttons of a row are icons: they draw a symbol and no text, and their name is the
/// sentence a reader speaks, in every shipped language.
#[test]
fn a_row_button_draws_an_icon_and_is_named_by_its_sentence() {
    let tree = page_over(&Setup::default(), false);
    let row = tree
        .nodes()
        .find(|node| {
            node.id
                .to_string()
                .ends_with("row:rules.assignment-0.enabled#0")
        })
        .expect("the first area rule is listed")
        .id
        .clone();
    let sentence = "Firefox · all windows → Open on Workspace 1";
    let app = "app=\"Firefox\"".to_owned();
    let rule = format!("rule=\"{sentence}\"");
    for (key, symbol, long, arg) in [
        (
            "move-earlier",
            Symbol::MoveEarlier,
            "ui-rules-move-earlier",
            &rule,
        ),
        (
            "move-later",
            Symbol::MoveLater,
            "ui-rules-move-later",
            &rule,
        ),
        ("edit", Symbol::Edit, "ui-rules-edit-for", &app),
        ("remove", Symbol::Remove, "ui-rules-remove-for", &app),
    ] {
        let button = node_of(&tree, &rules::control_id(&row, key));
        let name = button
            .accessible_name
            .as_ref()
            .expect("the sentence is the accessible name");
        assert_eq!(button.kind, NodeKind::Button);
        assert_eq!(button.symbol, Some(symbol), "{key} draws its icon");
        assert_eq!(button.text, None, "{key} draws no text");
        assert_eq!(
            spelled(name),
            format!("{long} {arg}"),
            "{key} is named by the sentence"
        );
        for locale in shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let spoken = localized(&localizer, name);
            assert!(
                spoken != long && !spoken.is_empty(),
                "{locale} lacks {long}"
            );
        }
    }
}

#[test]
fn a_rule_written_by_hand_has_an_edit_button_and_the_toast_exists_only_after_a_removal() {
    let by_hand = page_over(&written_by_hand(), false);
    let row = by_hand
        .nodes()
        .find(|node| {
            node.id.to_string().contains("rules.floating-0.enabled")
                && node.kind == NodeKind::ListRow
        })
        .expect("the row exists")
        .id
        .clone();
    assert!(by_hand.get(&rules::control_id(&row, "edit")).is_some());
    assert!(by_hand.get(&rules::control_id(&row, "remove")).is_some());
    let plain = page_over(&Setup::default(), false);
    let plain_row = plain
        .nodes()
        .find(|node| node.id.to_string().contains("rules.floating-0.enabled"))
        .expect("the row exists")
        .id
        .clone();
    assert!(plain.get(&rules::control_id(&plain_row, "edit")).is_some());

    assert!(!has(&page_over(&Setup::default(), false), "toast:removed"));
    assert!(has(&page_over(&Setup::default(), true), "toast:removed"));
}

#[test]
fn the_page_lists_area_rules_where_the_system_has_areas_or_a_rule_is_saved() {
    for (areas, area_rules, listed) in [
        (true, true, true),
        (true, false, true),
        (false, true, true),
        (false, false, false),
    ] {
        let page = page_over(
            &Setup {
                areas,
                area_rules,
                ..Setup::default()
            },
            false,
        );
        assert_eq!(has(&page, "/areas"), listed, "{areas} {area_rules}");
        assert!(has(&page, "/exceptions"));
    }
}

#[test]
fn every_text_of_the_page_and_the_editor_is_in_every_shipped_catalog() {
    let trees = [
        editor_over(&Setup::default(), &RuleForm::default(), false, None),
        editor_over(&with_title(), &edited(&with_title()), true, None),
        editor_over(&written_by_hand(), &edited(&written_by_hand()), true, None),
        editor_over(
            &Setup {
                windows: Vec::new(),
                ..Setup::default()
            },
            &RuleForm::default(),
            false,
            Some(TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED)),
        ),
        page_over(&Setup::default(), true),
        page_over(&written_by_hand(), false),
        page_over(
            &Setup {
                areas: false,
                windows: Vec::new(),
                ..Setup::default()
            },
            false,
        ),
    ];
    let mut texts: Vec<TextRef> = Vec::new();
    for tree in &trees {
        for node in tree.nodes() {
            texts.extend(node.text.clone());
            texts.extend(node.options.iter().map(|option| option.text.clone()));
        }
    }
    let ids: BTreeSet<&str> = texts.iter().map(|text| text.id.as_str()).collect();
    assert!(ids.contains("ui-rule-editor-save") && ids.contains("ui-rules-undo"));

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for text in &texts {
            let shown = localized(&localizer, text);
            assert!(
                !shown.is_empty() && shown != text.id,
                "{locale} lacks {}: {shown:?}",
                text.id
            );
        }
    }
}

#[test]
fn the_editor_scrolls_when_its_fixed_height_cannot_fit_the_form() {
    let tree = editor_over(&Setup::default(), &RuleForm::default(), false, None);
    let dialog = node_of(&tree, &dialog_id());
    assert!(dialog.layout.scrolls);
    assert_eq!(
        dialog.layout.min_height,
        Some(tessera_ui::toolkit::names::Measure::FormDialogMinHeight)
    );
}

#[test]
fn the_windows_a_rule_reaches_are_filled_with_the_inset_fill() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    let drawn = DrawnValues::DEFAULT;
    assert_eq!(
        drawn.light.inset_fill,
        tessera_ui::toolkit::names::ColorSpec::role(tessera_ui::toolkit::names::Color::Inset)
    );
    assert_ne!(drawn.dark.inset_fill, drawn.dark.page.expect("page"));
}

#[test]
fn the_editor_footer_has_no_divider() {
    let tree = editor_over(&Setup::default(), &RuleForm::default(), false, None);
    assert!(!node_of(&tree, &dialog_id().child("footer")).layout.divider);
}

/// The footer says one reason at a time, in the order the form asks: the application, then
/// the title a title match needs, then the effect. Save is off exactly while it says one.
#[test]
fn the_footer_gives_one_reason_to_not_save_in_the_order_the_form_asks() {
    let nothing = RuleForm {
        floats: false,
        match_by: RuleMatch::TitleContains,
        ..RuleForm::default()
    };
    let named = RuleForm {
        app: "org.mozilla.firefox".to_owned(),
        ..nothing.clone()
    };
    let titled = RuleForm {
        title: "Inbox".to_owned(),
        ..named.clone()
    };
    let cases = [
        (nothing, Some("ui-rule-editor-needs-app")),
        (named.clone(), Some("ui-rule-editor-needs-title")),
        (
            RuleForm {
                match_by: RuleMatch::TitleExact,
                ..named.clone()
            },
            Some("ui-rule-editor-needs-title"),
        ),
        (titled.clone(), Some("ui-rule-editor-needs-effect")),
        (
            RuleForm {
                floats: true,
                ..titled
            },
            None,
        ),
        (
            RuleForm {
                floats: true,
                match_by: RuleMatch::App,
                ..named
            },
            None,
        ),
    ];
    for (form, reason) in cases {
        let tree = editor_over(&Setup::default(), &form, false, None);
        let footer = dialog_id().child("footer");
        assert_eq!(
            tree.get(&footer.child("reason"))
                .and_then(|note| note.text.as_ref())
                .map(|text| text.id.as_str()),
            reason,
            "{form:?}"
        );
        assert_eq!(
            node_of(&tree, &footer.child("save")).enabled,
            reason.is_none(),
            "{form:?}"
        );
    }
}

/// The reason line reserves its line: with nothing to say the node stays and keeps the
/// height its text role declares, so the buttons never move when the reason comes or goes.
#[test]
fn the_reason_line_keeps_its_height_when_it_has_nothing_to_say() {
    let saved = RuleForm {
        floats: true,
        match_by: RuleMatch::TitleContains,
        app: "org.mozilla.firefox".to_owned(),
        title: "Inbox".to_owned(),
        ..RuleForm::default()
    };
    for form in [RuleForm::default(), saved] {
        let tree = editor_over(&Setup::default(), &form, false, None);
        let reason = dialog_id().child("footer").child("reason");
        tree.get(&reason)
            .expect("the reason line exists while the dialog is open");
        // A look measures a label that says nothing as nothing at all: what keeps the height
        // is the line its text role declares.
        let frames = solve(
            &tree,
            &Table,
            Viewport {
                size: Size {
                    width: 700,
                    height: 900,
                },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, _| Size {
                width: 160,
                height: if node.text.is_some() {
                    Table.text(Text::Caption)
                } else {
                    0
                },
            },
        );
        assert_eq!(
            frame_of(&frames, &reason).rect.height,
            Table.text(Text::Caption),
            "{form:?}: the line the reason stands on"
        );
    }
}

/// A pick by click speaks while the field holds the focus: what it waits for, then how it
/// ended. What it says is what assistive technology hears.
#[test]
fn a_pick_by_click_is_announced_from_waiting_to_how_it_ended() {
    let setup = Setup::default();
    let (state, model) = setup.session();
    let mut page = Rig::new(
        RulesPageState::new(window(), state, Box::new(move || model.clone())),
        |_| Ok(()),
    );
    page.open_new_rule(None, None);

    page.begin_pick(Box::new(|_| ()));
    assert_eq!(announced(&page), Some("ui-click-pick-waiting"));
    page.pick_ended(ClickPickOutcome::Cancelled);
    assert_eq!(announced(&page), Some("ui-click-pick-cancelled"));
    page.pick_ended(ClickPickOutcome::Failed("no window".to_owned()));
    assert_eq!(announced(&page), Some("ui-click-pick-failed"));
    page.pick_ended(ClickPickOutcome::Picked(Box::new(firefox())));
    assert_eq!(announced(&page), Some("ui-click-pick-picked"));
}

#[test]
fn choosing_a_window_shows_its_name_in_the_application_field() {
    let (state, model) = Setup::default().session();
    let mut page = Rig::new(
        RulesPageState::new(window(), state, Box::new(move || model.clone())),
        |_| Ok(()),
    );
    page.open_new_rule(None, None);
    page.pick_ended(ClickPickOutcome::Picked(Box::new(firefox())));
    let app = dialog_id().child("when").child("app").child("entry");
    assert_eq!(
        node_of(page.dialog().expect("editor"), &app).state,
        NodeState::Text("Firefox".into())
    );
    page.on_event(&dialog_id().child("footer").child("save"), Edit::Press);
    assert!(page.dialog().is_none());
    assert!(
        page.tree().nodes().any(|node| {
            node.symbol
                == Some(Symbol::Application(
                    tessera_ui::toolkit::app_glyph::AppGlyph::Browser,
                ))
                && node.text == Some(TextRef::verbatim("org.mozilla.firefox"))
        }),
        "the saved rule retains the application identity"
    );
}

/// A new rule starts from `RuleForm::default()`: the tree takes every starting value from it.
#[test]
fn a_new_rule_starts_from_the_form_default() {
    let form = RuleForm::default();
    let tree = editor_over(&Setup::default(), &form, false, None);
    let dialog = dialog_id();

    assert_eq!(
        node_of(&tree, &dialog.child("then").child("float").child("switch")).state,
        NodeState::Checked(form.floats)
    );
    assert_eq!(
        node_of(&tree, &dialog.child("when").child("app").child("entry")).state,
        NodeState::Text(form.app.clone())
    );
    assert_eq!(
        match_states(&tree),
        [
            NodeState::Checked(true),
            NodeState::Checked(false),
            NodeState::Checked(false)
        ],
        "the first option is on"
    );
    let area = dialog.child("then").child("area");
    assert_eq!(
        node_of(&tree, &area.child("switch")).state,
        NodeState::Checked(form.area.is_some())
    );
    assert!(
        !node_of(&tree, &area.child("choice")).enabled,
        "no area is chosen, so its choice is off"
    );
    assert!(
        !node_of(&tree, &dialog.child("footer").child("save")).enabled,
        "Save is off while no application is named"
    );
    assert!(
        !node_of(&tree, &dialog.child("apply").child("switch")).enabled,
        "nothing is reached yet"
    );
}

/// An edit starts from `RuleForm::from_rule`.
#[test]
fn an_edit_starts_from_the_form_of_the_rule() {
    let setup = with_title();
    let form = edited(&setup);
    assert_eq!(
        (form.match_by, form.title.as_str()),
        (RuleMatch::TitleContains, "Inbox")
    );
    let tree = editor_over(&setup, &form, true, None);
    let dialog = dialog_id();

    assert_eq!(
        node_of(&tree, &dialog.child("when").child("app").child("entry")).state,
        NodeState::Text(form.app.clone())
    );
    assert_eq!(
        node_of(&tree, &dialog.child("when").child("title").child("entry")).state,
        NodeState::Text("Inbox".to_owned())
    );
    assert_eq!(
        match_states(&tree),
        [
            NodeState::Checked(false),
            NodeState::Checked(true),
            NodeState::Checked(false)
        ]
    );
    assert!(node_of(&tree, &dialog.child("footer").child("save")).enabled);
}

#[test]
fn the_area_choice_is_on_exactly_when_the_rule_names_an_area() {
    let area = dialog_id().child("then").child("area");
    for chosen in [None, Some(1)] {
        let form = RuleForm {
            area: chosen,
            ..RuleForm::default()
        };
        let tree = editor_over(&Setup::default(), &form, false, None);
        assert_eq!(
            node_of(&tree, &area.child("switch")).state,
            NodeState::Checked(chosen.is_some())
        );
        assert_eq!(
            node_of(&tree, &area.child("choice")).enabled,
            chosen.is_some()
        );
    }
}

#[test]
fn the_apply_switch_is_on_only_while_an_open_window_is_reached_and_the_rule_has_an_effect() {
    let apply = dialog_id().child("apply").child("switch");
    let named = RuleForm {
        app: "org.mozilla.firefox".to_owned(),
        ..RuleForm::default()
    };
    let reached = editor_over(&Setup::default(), &named, false, None);
    assert!(node_of(&reached, &apply).enabled);

    let no_effect = RuleForm {
        floats: false,
        ..named.clone()
    };
    assert!(
        !node_of(
            &editor_over(&Setup::default(), &no_effect, false, None),
            &apply
        )
        .enabled
    );

    let nothing_open = Setup {
        windows: Vec::new(),
        ..Setup::default()
    };
    assert!(!node_of(&editor_over(&nothing_open, &named, false, None), &apply).enabled);
}
