// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn verdict_top_aligns_its_target_with_the_result() {
    let tree = page_over(&Setup::default(), false);
    let verdict = rules::page_id(&content()).child("test").child("verdict");
    assert_eq!(
        node_of(&tree, &verdict).layout.align,
        tessera_ui::toolkit::layout::Align::Start
    );
}

#[test]
fn verdict_target_uses_the_brand_ink() {
    let tree = page_over(&Setup::default(), false);
    let glyph = rules::page_id(&content())
        .child("test")
        .child("verdict")
        .child("glyph");
    assert_eq!(
        node_of(&tree, &glyph).symbol_ink,
        Some(tessera_ui::toolkit::component::SymbolInk::Brand)
    );
}

#[test]
fn the_page_takes_every_switch_and_button_state_from_the_rules() {
    let tree = page_over(&Setup::default(), false);
    let row = |source: &str| {
        tree.nodes()
            .find(|node| node.kind == NodeKind::ListRow && node.id.to_string().ends_with(source))
            .unwrap_or_else(|| panic!("{source} is listed"))
            .id
            .clone()
    };
    // The Gimp rule is off; the other rules are on.
    assert_eq!(
        node_of(
            &tree,
            &rules::control_id(&row("floating-1.enabled#0"), "enabled")
        )
        .state,
        NodeState::Checked(false)
    );
    assert_eq!(
        node_of(
            &tree,
            &rules::control_id(&row("floating-0.enabled#0"), "enabled")
        )
        .state,
        NodeState::Checked(true)
    );
    // The first area rule cannot go earlier, the last cannot go later.
    let first = row("assignment-0.enabled#0");
    let last = row("assignment-1.enabled#0");
    let can = |id: &NodeId, key: &'static str| node_of(&tree, &rules::control_id(id, key)).enabled;
    assert_eq!(
        [
            can(&first, "move-earlier"),
            can(&first, "move-later"),
            can(&last, "move-earlier"),
            can(&last, "move-later"),
        ],
        [false, true, true, false]
    );
    // The default is to organize the windows no rule names.
    let mode = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .keyed("page", "rules")
        .child("others")
        .child("card")
        .child("mode");
    assert_eq!(
        node_of(&tree, &mode.keyed("option", "float")).state,
        NodeState::Checked(false)
    );
    assert_eq!(
        node_of(&tree, &mode.keyed("option", "tile")).state,
        NodeState::Checked(true)
    );
}

#[test]
fn choosing_each_default_updates_the_selected_radio_and_exception_effect() {
    let (state, model) = Setup::default().session();
    let mut page = Rig::new(
        RulesPageState::new(window(), state, Box::new(move || model.clone())),
        |_| Ok(()),
    );
    let mode = rules::page_id(&content())
        .child("others")
        .child("card")
        .child("mode");
    for (key, effect) in [
        ("float", tessera_i18n::ids::UI_RULES_EFFECT_TILE),
        ("tile", tessera_i18n::ids::UI_RULES_EFFECT_FLOAT),
    ] {
        page.on_event(&mode.keyed("option", key), Edit::Toggle(true));
        assert_eq!(
            node_of(page.tree(), &mode.keyed("option", key)).state,
            NodeState::Checked(true)
        );
        let note = node_of(page.tree(), &mode.child("default-note"));
        assert_eq!(
            note.text
                .as_ref()
                .expect("default note")
                .args
                .iter()
                .find(|(key, _)| *key == "effect")
                .map(|(_, value)| value),
            Some(&TextArg::Text(TextRef::new(effect)))
        );
    }
}

/// The two defaults stand as far apart as the options of any column of radios (`.radios`).
#[test]
fn the_defaults_for_the_other_windows_keep_the_gap_of_a_column_of_radios() {
    let mode = rules::page_id(&content())
        .child("others")
        .child("card")
        .child("mode");
    assert_eq!(
        node_of(&page_over(&Setup::default(), false), &mode)
            .layout
            .gap,
        Some(tessera_ui::toolkit::names::Spacing::OptionColumn)
    );
}

/// What the choice makes of the exceptions stands under the options as the help of a row stands
/// under its title (`.copy>p`).
#[test]
fn the_note_under_the_defaults_keeps_the_gap_of_a_row_description() {
    let note = rules::page_id(&content())
        .child("others")
        .child("card")
        .child("mode")
        .child("default-note");
    assert_eq!(
        node_of(&page_over(&Setup::default(), false), &note)
            .layout
            .lead,
        Some(tessera_ui::toolkit::names::Spacing::RowDescription)
    );
}

/// The small-window rule is one row (`.row`): what it does and its help on the start side, with
/// why the limit is off under it, then
/// the limit, its unit and the switch, in that order.
#[test]
fn the_small_window_rule_is_a_row_with_its_help_then_the_limit_its_unit_and_the_switch() {
    let line = rules::page_id(&content())
        .child("others")
        .child("card")
        .child("small-windows");
    let (low, high) = NumericField::SmallWindowThreshold.bounds();

    for (float, limit) in [(false, 400), (true, 640)] {
        let (tree, model) = page_with_small_windows(float, limit);
        let row = node_of(&tree, &line);
        let switch = node_of(&tree, &line.child("switch"));
        let threshold = node_of(&tree, &line.child("threshold"));

        assert_eq!(row.kind, NodeKind::ListRow);
        assert_eq!(
            row.text,
            Some(TextRef::new(
                tessera_i18n::ids::UI_LABEL_FLOAT_SMALL_WINDOWS
            ))
        );
        assert_eq!(
            row.children
                .iter()
                .map(|part| part.id.clone())
                .collect::<Vec<_>>(),
            ["description", "reason", "threshold", "unit", "switch"]
                .into_iter()
                .filter(|part| *part != "reason" || !float)
                .map(|part| line.child(part))
                .collect::<Vec<_>>()
        );
        assert_eq!(row.layout.compact, Compact::Keep);
        assert_eq!(
            node_of(&tree, &line.child("description")).text,
            Some(TextRef::new(
                tessera_i18n::ids::UI_TOOLTIP_FLOAT_SMALL_WINDOWS
            ))
        );
        // `.ctl { gap: 8px }` parts the limit, its unit and the switch.
        for part in ["unit", "switch"] {
            assert_eq!(
                node_of(&tree, &line.child(part)).layout.lead,
                Some(tessera_ui::toolkit::names::Spacing::OptionColumn),
                "{part}"
            );
        }
        assert_eq!(switch.kind, NodeKind::Switch);
        assert_eq!(
            switch.text.as_ref().map(|text| text.id.as_str()),
            Some("ui-label-float-small-windows")
        );
        assert_eq!(switch.described_by, [line.child("description")]);
        assert_eq!(switch.state, NodeState::Checked(float));
        assert_eq!(threshold.kind, NodeKind::Number);
        assert!(
            threshold.box_only,
            "the limit is a field with its unit, no knob"
        );
        assert_eq!(
            threshold.text.as_ref().map(|text| text.id.as_str()),
            Some("ui-label-small-window-threshold")
        );
        assert_eq!(
            threshold.state,
            NodeState::Number(NumberState {
                value: limit,
                low,
                high,
                step: 1,
                draft: None,
            })
        );
        assert_eq!(threshold.enabled, float, "the limit follows its switch");
        assert_eq!(
            node_of(&tree, &line.child("unit"))
                .text
                .as_ref()
                .map(|text| text.id.as_str()),
            Some(length_unit_message_on(model.general.terms).as_str())
        );
    }
}

/// The test names its legend once, in a label over the choice: the choice keeps that name for
/// assistive technology and draws no caption of its own.
#[test]
fn the_rules_test_does_not_repeat_its_legend_on_the_choice() {
    let tree = page_over(&Setup::default(), false);
    let test = tessera_ui::preferences::pages::rules::page_id(&content()).child("test");
    let card = node_of(&tree, &test);
    let label = node_of(&tree, &test.child("label"));
    let choice = node_of(&tree, &test.child("window"));
    assert_eq!(card.look, Look::Tester);
    assert_eq!(card.text, None, "the card is not a titled list");
    let legend = label.text.clone().expect("the label is named");
    assert_eq!(legend.id, "ui-rules-test-label");
    assert_eq!(label.layout.weight, Weight::Semibold);
    assert_eq!(choice.text, None, "the legend is drawn once");
    assert_eq!(
        choice.accessible_name,
        Some(legend),
        "the choice still has its name"
    );
    assert_eq!(
        choice.layout.span,
        Span::Full,
        "the choice is as wide as the card"
    );
}

/// The titles of the page head what follows them: the two lists and the default for the
/// windows no rule names. The title and the hint of a list stand over its card, outside its
/// frame (`.group>h3`, `.group>.hint`).
#[test]
fn the_list_titles_and_the_others_title_head_what_follows_them() {
    let tree = page_over(&Setup::default(), false);
    let page = rules::page_id(&content());
    for key in ["exceptions", "areas"] {
        let group = node_of(&tree, &page.child(key));
        assert_eq!(
            group.frame,
            tessera_ui::toolkit::component::GroupFrame::Bare,
            "{key}: the hint stands outside the frame"
        );
        let heading = node_of(&tree, &page.child(key).child("heading"));
        assert_eq!(heading.kind, NodeKind::Info);
        assert_eq!(
            heading.heading,
            Some(HeadingLevel::Two),
            "{key} heads what follows it"
        );
    }
    let group = node_of(&tree, &page.child("others"));
    assert_eq!(
        group.heading,
        Some(HeadingLevel::Two),
        "others heads what follows it"
    );
}

/// The groups of the editor head what follows them, one level below the titles of the page.
#[test]
fn the_groups_of_the_editor_head_what_follows_them() {
    let tree = editor_over(&Setup::default(), &RuleForm::default(), false, None);
    let dialog = rule_editor::dialog_id(&window());
    for key in ["when", "then"] {
        let group = node_of(&tree, &dialog.child(key));
        assert_eq!(
            group.heading,
            Some(HeadingLevel::Three),
            "{key} heads what follows it"
        );
    }
}

/// What a rule says is drawn faded while the rule is off (`.rule-row.off .copy`); its controls
/// are not, so the switch that turns it on stays plain.
#[test]
fn a_rule_that_is_off_has_its_words_dimmed_and_one_that_is_on_does_not() {
    let tree = page_over(&Setup::default(), false);
    let list = node_of(
        &tree,
        &rules::page_id(&content()).child("exceptions").child("list"),
    );
    let rows: Vec<&TreeNode> = list
        .children
        .iter()
        .filter(|row| row.kind == NodeKind::ListRow)
        .collect();
    let switch_of = |row: &TreeNode| {
        node_of(&tree, &rules::control_id(&row.id, "enabled"))
            .accessible_name
            .clone()
            .expect("the switch names the rule")
    };
    let off = rows
        .iter()
        .filter(|row| switch_of(row).id == "ui-rules-disabled-for")
        .count();
    assert_eq!(off, 2, "the rule that is off has two rows");
    for row in rows {
        let is_off = switch_of(row).id == "ui-rules-disabled-for";
        let copy = node_of(&tree, &row.id.child("copy"));
        assert_eq!(copy.dimmed, is_off, "the words are dimmed while it is off");
        assert!(!row.dimmed, "the row itself is not faded");
        assert!(!node_of(&tree, &row.id.child("controls")).dimmed);
    }
}

/// The switch of a rule draws no caption: no row titles it, and the row already says what the
/// rule is. Its name is for assistive technology only (`aria-label` of `.rule-row .sw`).
#[test]
fn the_switch_of_a_rule_has_a_name_and_no_caption() {
    let tree = page_over(&Setup::default(), false);
    let switches: Vec<&TreeNode> = tree
        .nodes()
        .filter(|node| node.look == Look::RuleRow)
        .map(|row| node_of(&tree, &rules::control_id(&row.id, "enabled")))
        .collect();
    assert!(!switches.is_empty(), "the page lists rules");
    for switch in switches {
        assert_eq!(switch.kind, NodeKind::Switch);
        assert_eq!(
            switch.text, None,
            "{}: the switch shows no caption",
            switch.id
        );
        let name = switch
            .accessible_name
            .as_ref()
            .expect("the switch is named");
        assert!(
            ["ui-rules-enabled-for", "ui-rules-disabled-for"].contains(&name.id.as_str()),
            "{}: the name says the rule and its app",
            switch.id
        );
    }
}

/// In the compact form the controls of a rule go onto a line of their own, under the words,
/// past the icon at the start only (`.rule-row .ctl { flex: 1 0 100%; padding-left: 44px }`).
/// The wide form has no padding around them (`.rule-row .ctl` has none).
#[test]
fn the_controls_of_a_rule_take_their_own_line_under_the_words_in_the_compact_form() {
    let tree = page_over(&Setup::default(), false);
    let list = node_of(
        &tree,
        &rules::page_id(&content()).child("exceptions").child("list"),
    );
    for row in list
        .children
        .iter()
        .filter(|row| row.kind == NodeKind::ListRow)
    {
        assert!(
            !row.layout.wrap,
            "the wide row keeps one line (`.rule-row` wraps only in the narrow form)"
        );
        assert_eq!(row.layout.compact, Compact::Wrap);
        let controls = node_of(&tree, &row.id.child("controls"));
        assert_eq!(controls.layout.span_compact, Span::Full);
        assert_eq!(controls.layout.pad, Some(Spacing::CompactIndent));
        assert_eq!(controls.layout.compact, Compact::Indent);
        assert!(
            !controls.layout.wrap,
            "the controls stay on one line, centred together, under the words"
        );
    }
}

/// The area of a rule is named as the reader counts the areas: the rule that sends a window to
/// the second workspace says the second workspace, not the first.
#[test]
fn the_area_of_a_rule_is_named_as_the_reader_counts_it() {
    let tree = page_over(&Setup::default(), false);
    let row = tree
        .nodes()
        .find(|node| {
            node.id
                .to_string()
                .ends_with("row:rules.assignment-1.enabled#0")
        })
        .expect("the rule of the second area is listed");
    let effect = node_of(&tree, &row.id.child("copy").child("words").child("effect"));
    let named = spelled(effect.text.as_ref().expect("the pill names the effect"));
    assert!(
        named.contains("Workspace 2"),
        "the second area is named as the second: {named}"
    );
}

/// A row carries the whole application id, so a reader reaches every character of it without
/// hovering: the tree holds the id, the library may draw it shorter.
#[test]
fn a_rule_row_carries_the_whole_application_id() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    let id = format!("org.gnome.{}", "VeryLongApplicationName".repeat(4));
    model.floating.applications = vec![FloatingBundle {
        bundle_id: id.clone(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }];
    let state = RulesState::new(
        model.clone(),
        localizer.clone(),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let page = rules::page(&content(), &state, &model, None, None);
    let tree = Tree::new(
        TreeNode::new(window(), NodeKind::Window)
            .with_child(TreeNode::new(content(), NodeKind::Page).with_child(page)),
    )
    .expect("the page ids are unique and nested");

    let row = tree
        .nodes()
        .find(|node| node.kind == NodeKind::ListRow)
        .expect("the rule is listed");
    let said = spelled(
        row.accessible_name
            .as_ref()
            .expect("the row says what the rule does"),
    );
    assert!(said.contains(&id), "the row carries the whole id: {said:?}");
    let edit = node_of(&tree, &rules::control_id(&row.id, "edit"));
    let name = localized(
        &localizer,
        edit.accessible_name
            .as_ref()
            .expect("the button is named by the rule"),
    );
    assert!(
        name.contains(&id),
        "the button names the whole id: {name:?}"
    );
}

#[test]
fn the_lines_of_the_verdict_step_by_the_declared_line_gap() {
    let tree = page_over(&Setup::default(), false);
    let lines = rules::page_id(&content())
        .child("test")
        .child("verdict")
        .child("lines");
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
        &tessera_ui_test_support::test_support::DRAWN_PROBE,
        |_, limit| Size {
            width: 160.min(limit),
            height: 20,
        },
    );
    let first = frame_of(&frames, &lines.keyed("line", "0")).rect;
    let second = frame_of(&frames, &lines.keyed("line", "1")).rect;
    assert_eq!(
        second.y - (first.y + first.height),
        tessera_ui_test_support::test_support::DRAWN_PROBE
            .rules
            .verdict_line_gap
    );
}

#[test]
fn a_line_of_the_verdict_is_never_lower_than_the_declared_line_height() {
    let tree = page_over(&Setup::default(), false);
    let line = rules::page_id(&content())
        .child("test")
        .child("verdict")
        .child("lines")
        .keyed("line", "0");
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
        &tessera_ui_test_support::test_support::DRAWN_PROBE,
        |_, limit| Size {
            width: 160.min(limit),
            height: 5,
        },
    );
    assert_eq!(
        frame_of(&frames, &line).rect.height,
        tessera_ui_test_support::test_support::DRAWN_PROBE
            .rules
            .verdict_line_height
    );
}
