// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::factory::described_text;
use tessera_ui::toolkit::layout::describes_row;
use tessera_ui::toolkit::names::{Measure, Spacing};

#[test]
fn capacity_limits_use_number_fields_without_sliders() {
    let session = Session::new();
    let state = session.state();
    for key in [
        "layouts.min-width",
        "layouts.min-height",
        "layouts.max-count",
    ] {
        let number = state
            .tree()
            .nodes()
            .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(key))
            .expect("capacity number");
        assert!(number.box_only, "{key}");
    }
}

/// The widths the Centered and Adaptive columns layouts keep are a number field with its unit,
/// as the prototype draws them (`number()`), never a slider beside the box.
#[test]
fn layout_widths_use_number_fields_without_sliders() {
    let session = Session::new();
    let state = session.state();
    for key in ["layouts.centered-max-width", "layouts.adaptive-min-column"] {
        let number = state
            .tree()
            .nodes()
            .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(key))
            .unwrap_or_else(|| panic!("{key}: the width is a number"));
        assert!(number.box_only, "{key}: the number shows its box alone");
    }
}

#[test]
fn custom_layout_folder_has_a_labeled_row_with_the_open_button() {
    let session = Session::new();
    let state = session.state();
    let row = node(
        &state,
        &layouts::behavior_card(&page())
            .child("custom")
            .child("card")
            .keyed("row", "layouts.custom-layouts-folder"),
    )
    .expect("folder row");
    assert_eq!(
        row.text,
        Some(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_FOLDER_LABEL))
    );
    assert!(row.children.iter().any(|child| {
        child.id
            == layouts::behavior_card(&page())
                .child("custom")
                .child("card")
                .keyed("row", "layouts.custom-layouts-folder")
                .child("control")
    }));
}

#[test]
fn the_sample_windows_stepper_keeps_its_count_on_the_card_shown_and_asks_the_session_nothing() {
    let session = Session::new();
    let mut state = session.state();
    let stepper = |_layout| detail().child("prev-bar").child("sample-windows");
    let count = |state: &LayoutsPageState<Plain>, layout| match node(state, &stepper(layout))
        .map(|node| node.state.clone())
    {
        Some(NodeState::Number(number)) => Some(number.value),
        _ => None,
    };
    let maximum = match node(&state, &stepper(LayoutId::Tall)).map(|node| node.state.clone()) {
        Some(NodeState::Number(number)) => number.high,
        _ => panic!("sample windows stepper"),
    };
    assert_eq!(maximum, 6);
    assert_eq!(count(&state, LayoutId::Tall), Some(4));

    assert!(
        shown_errors(&state.on_event(&stepper(LayoutId::Tall), Edit::Number(maximum))).is_empty()
    );
    assert_eq!(count(&state, LayoutId::Tall), Some(maximum));

    assert!(
        shown_errors(&state.on_event(&stepper(LayoutId::Tall), Edit::Number(maximum + 1)))
            .is_empty()
    );
    assert_eq!(
        count(&state, LayoutId::Tall),
        Some(maximum),
        "the declared maximum is enforced by refusing the out-of-range count"
    );

    state.on_event(&card(LayoutId::Wide), Edit::Press);
    assert_eq!(
        count(&state, LayoutId::Wide),
        Some(maximum),
        "the count belongs to the preview, whichever layout it shows"
    );
    state.session_changed();
    assert_eq!(count(&state, LayoutId::Wide), Some(maximum));
    assert!(session.sent().is_empty());
}

#[test]
fn a_step_of_the_main_windows_starts_from_the_number_in_the_box() {
    let count = count_row().child("control");
    let step = |by, typed: &str| {
        let session = Session::new();
        let mut state = session.state();
        let count_node = node(&state, &count).expect("the count");
        assert!(count_node.stepper, "the core declares minus, box, plus");
        let NodeState::Number(number) = count_node.state.clone() else {
            panic!("the count is a number");
        };
        assert_eq!((number.value, number.low), (1, 1));
        let effects = state.on_event(
            &count,
            Edit::Step {
                by,
                typed: typed.to_owned(),
            },
        );
        assert_eq!(
            effects.contains(&PageEffect::RefreshControl(count.clone())),
            session.sent().is_empty() || session.sent() == [PreferencesChange::SetMainPaneCount(1)],
            "a refused text and a step to the number in use bring that number back: {by} from {typed:?}"
        );
        let reason = why(&state);
        (session.sent(), reason.is_some(), number.high)
    };
    let asks = |count| {
        step(1, "1")
            .0
            .into_iter()
            .map(|change| match change {
                PreferencesChange::OnOutput { output, .. } => PreferencesChange::OnOutput {
                    output,
                    change: Box::new(PreferencesChange::SetMainPaneCount(count)),
                },
                _ => PreferencesChange::SetMainPaneCount(count),
            })
            .collect::<Vec<_>>()
    };
    let high = step(1, "1").2;
    let session = Session::new();
    let state = session.state();
    let NodeState::Number(number) = &node(&state, &count).expect("the count").state else {
        panic!("the count is a number");
    };
    for (typed, on) in [
        ("1", (false, true)),
        ("3", (true, true)),
        (&*high.to_string(), (true, false)),
        ("x", (false, true)),
    ] {
        assert_eq!(number.steps(typed), on, "minus and plus with {typed:?}");
    }

    assert_eq!(step(1, "1"), (asks(2), false, high));
    assert_eq!(step(1, " 3 "), (asks(4), false, high), "typed, then plus");
    assert_eq!(step(-1, "3"), (asks(2), false, high), "typed, then minus");
    assert_eq!(
        step(1, &high.to_string()),
        (asks(high), false, high),
        "plus ends at the highest number"
    );
    assert_eq!(step(2, "1"), (asks(3), false, high), "a held button");
    // The window drops a number in use, unless another change still waits for its answer.
    assert_eq!(step(-1, "1"), (asks(1), false, high), "the lowest");
    assert_eq!(step(-1, "2"), (asks(1), false, high), "back to 1");
    for typed in ["", "x", "0", &(high + 1).to_string()] {
        assert_eq!(step(1, typed), (Vec::new(), true, high), "{typed:?}");
    }
}

#[test]
fn the_sample_count_changes_the_preview_and_saves_nothing() {
    let session = Session::new();
    let mut state = session.state();
    let stepper = detail().child("prev-bar").child("sample-windows");
    let preview = node(&state, &detail())
        .expect("the card shown")
        .children
        .iter()
        .find(|child| child.kind == NodeKind::Preview)
        .expect("the preview on the card shown")
        .id
        .clone();
    let drawn = |state: &LayoutsPageState<Plain>| {
        node(state, &preview)
            .expect("the preview")
            .preview
            .as_ref()
            .expect("a picture")
            .windows
    };
    let before = drawn(&state).expect("a sample count");
    let next = if before == 2 { 3 } else { 2 };

    assert!(shown_errors(&state.on_event(&stepper, Edit::Number(next))).is_empty());
    assert_eq!(
        drawn(&state),
        Some(next),
        "the preview draws the new sample count"
    );
    let effects = state.on_event(
        &stepper,
        Edit::Step {
            by: -1,
            typed: (next + 1).to_string(),
        },
    );
    assert_eq!(drawn(&state), Some(next));
    assert!(
        effects.contains(&PageEffect::RefreshControl(stepper.clone())),
        "the box shows the count in use again"
    );
    state.on_event(&stepper, Edit::Text(" 4 ".to_owned()));
    assert_eq!(drawn(&state), Some(4), "a typed number counts too");
    for typed in ["x", "0"] {
        assert!(
            state
                .on_event(&stepper, Edit::Text(typed.to_owned()))
                .contains(&PageEffect::RefreshControl(stepper.clone())),
            "{typed:?} gives way to the number in use"
        );
        assert_eq!(drawn(&state), Some(4));
    }
    assert!(
        session.sent().is_empty(),
        "the sample count is preview state, never saved"
    );
}

#[test]
fn the_folder_button_asks_the_session_and_a_refusal_says_why_under_the_folder() {
    let session = Session::new();
    let mut state = session.state();
    let custom = layouts::behavior_card(&page()).child("custom");
    let button = custom
        .child("card")
        .keyed("row", "layouts.custom-layouts-folder")
        .child("control");
    let line = custom.child("error");

    assert!(shown_errors(&state.on_event(&button, Edit::Press)).is_empty());
    assert_eq!(
        session.sent(),
        vec![PreferencesChange::OpenCustomLayoutsFolder]
    );
    assert!(node(&state, &line).is_none());

    session.refuse_with(ChangeFailure::Rejected("no folder".to_owned()));
    assert!(shown_errors(&state.on_event(&button, Edit::Press)).is_empty());
    assert_eq!(refusal(&state, &line), Some(refused("no folder")));
    assert!(
        node(&state, &page().child("error")).is_none(),
        "not under the gallery"
    );

    session.refuse_with(ChangeFailure::NotSaved {
        message: "not saved".to_owned(),
        detail: "disk".to_owned(),
    });
    state.on_event(&button, Edit::Press);
    assert!(
        state
            .refusals()
            .last()
            .is_some_and(ChangeFailure::is_not_saved)
    );

    *session.refuse.borrow_mut() = None;
    assert!(shown_errors(&state.on_event(&button, Edit::Press)).is_empty());
    assert!(
        node(&state, &line).is_none(),
        "the next try clears the line"
    );
}

#[test]
fn a_setting_the_session_refuses_goes_to_the_feedback_band_and_names_the_node_to_revert() {
    for failure in [
        ChangeFailure::Rejected("no".to_owned()),
        ChangeFailure::NeedsPermission("no".to_owned()),
    ] {
        let session = Session::new();
        let mut state = session.state();
        let before = width_node(&state);
        let NodeState::Number(number) = &before.state else {
            panic!("a number");
        };
        session.refuse_with(failure.clone());

        let effects = state.on_event(&before.id, Edit::Number(number.value + 1));
        assert_eq!(state.refusals(), [failure]);

        assert_eq!(row_line(&state), None, "nothing goes under the row");
        assert!(
            state
                .tree()
                .nodes()
                .all(|node| node.kind != NodeKind::Feedback),
            "the window's band says it"
        );
        assert_eq!(
            width_node(&state).state,
            before.state,
            "the confirmed value stays"
        );
        assert!(
            effects.contains(&PageEffect::RefreshControl(before.id.clone())),
            "the peer shows the value again"
        );

        *session.refuse.borrow_mut() = None;
        let effects = state.on_event(&before.id, Edit::Number(number.value + 1));
        assert!(shown_errors(&effects).is_empty());
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, PageEffect::RefreshControl(_)))
        );
    }
}

#[test]
fn a_setting_that_could_not_be_written_comes_back_for_the_window_with_no_line() {
    let session = Session::new();
    let mut state = session.state();
    let width = width_node(&state);
    let NodeState::Number(number) = &width.state else {
        panic!("a number");
    };
    let failure = ChangeFailure::NotSaved {
        message: "not saved".to_owned(),
        detail: "disk full".to_owned(),
    };
    session.refuse_with(failure.clone());

    let effects = state.on_event(&width.id, Edit::Number(number.value + 1));
    assert_eq!(state.refusals(), [failure]);
    assert_eq!(row_line(&state), None);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, PageEffect::RefreshControl(_))),
        "a value not written stays for a retry"
    );
}

/// The Layouts behavior section is three open groups under no heading of their own, not one
/// flush card and not folds. Each group keeps its title outside its own list.
#[test]
fn the_behavior_groups_keep_their_titles_outside_their_lists() {
    let session = Session::new();
    let state = session.state();
    let behavior = node(&state, &page().child("behavior")).expect("the behavior");
    assert_eq!(behavior.kind, NodeKind::Group);
    assert!(behavior.text.is_none(), "the section arranges its groups");
    assert_eq!(behavior.layout.gap, Some(Spacing::Group));
    let [stack] = behavior.children.as_slice() else {
        panic!("the section holds only its groups: {:?}", behavior.children);
    };
    assert!(stack.layout.flush, "the groups");
    assert_eq!(stack.kind, NodeKind::Group);
    assert!(stack.text.is_none(), "the stack is not another heading");
    assert_eq!(stack.layout.gap, Some(Spacing::Group));
    let groups: Vec<(&NodeId, NodeKind, &NodeState, bool, &str)> = stack
        .children
        .iter()
        .map(|group| {
            (
                &group.id,
                group.kind,
                &group.state,
                group.layout.divider,
                group.summary.as_ref().map_or("", |note| note.id.as_str()),
            )
        })
        .collect();
    assert_eq!(
        groups,
        [
            (
                &layouts::behavior_card(&page()).keyed("group", "ui-section-layouts-new-windows"),
                NodeKind::Group,
                &NodeState::None,
                false,
                ""
            ),
            (
                &layouts::behavior_card(&page()).keyed("group", "ui-section-layouts-capacity"),
                NodeKind::Group,
                &NodeState::None,
                false,
                ""
            ),
            (
                &layouts::behavior_card(&page()).child("custom"),
                NodeKind::Group,
                &NodeState::None,
                false,
                ""
            ),
        ]
    );
    for group in &stack.children {
        let title = group
            .children
            .iter()
            .find(|child| child.look == Look::Headed)
            .unwrap_or_else(|| panic!("{} has no title over its list", group.id));
        assert!(title.text.is_some(), "{}", group.id);
        assert!(title.children.is_empty(), "{}", group.id);
        assert_eq!(group.layout.gap, Some(Spacing::Heading), "{}", group.id);
    }
    for group in &stack.children {
        let Some(card) = group
            .children
            .iter()
            .find(|child| child.kind == NodeKind::Card)
        else {
            continue;
        };
        assert!(card.layout.flush, "{}", group.id);
        assert_eq!(
            (card.layout.pad, card.layout.gap),
            (None, None),
            "{}",
            group.id
        );
        assert!(
            card.children.first().is_some_and(|row| !row.layout.divider),
            "{}",
            group.id
        );
        assert!(
            card.children.iter().skip(1).all(|row| row.layout.divider),
            "{}",
            group.id
        );
        for row in &card.children {
            assert_eq!(row.kind, NodeKind::ListRow, "{}", row.id);
            assert_eq!(row.look, Look::FormRow, "{}", row.id);
        }
    }
    let custom = stack
        .children
        .iter()
        .find(|group| group.id == layouts::behavior_card(&page()).child("custom"))
        .expect("custom group");
    assert!(
        custom
            .children
            .iter()
            .any(|child| child.kind == NodeKind::Card && child.layout.flush),
        "custom layouts keep their own list"
    );
    let folder = layouts::behavior_card(&page())
        .child("custom")
        .child("card")
        .keyed("row", "layouts.custom-layouts-folder");
    let row = node(&state, &folder).expect("the folder row");
    assert!(!row.layout.divider);
    let line = node(&state, &folder.child("description")).expect("the line of the folder");
    assert!(
        describes_row(&row.id, &line.id, line.kind),
        "the line stands under the title"
    );
    assert_eq!(
        line.text,
        Some(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_FOLDER_HINT))
    );
    assert_eq!(line.look, Look::Help);
    assert_eq!(line.layout.wrap_at, Some(Measure::RowDescriptionChars));
    let button = node(&state, &folder.child("control")).expect("the folder button");
    assert_eq!(button.described_by, std::slice::from_ref(&line.id));
    assert_eq!(
        button.anchor.as_deref(),
        Some("layouts.custom-layouts-folder")
    );
}

#[test]
fn behavior_groups_stay_open_when_pressed_or_revealed() {
    let session = Session::new();
    let mut state = session.state();
    let card = layouts::behavior_card(&page());
    let group_ids = [
        card.keyed("group", "ui-section-layouts-new-windows"),
        card.keyed("group", "ui-section-layouts-capacity"),
        card.child("custom"),
    ];

    for group_id in &group_ids {
        assert!(shown_errors(&state.on_event(group_id, Edit::Press)).is_empty());
        let group = node(&state, group_id).expect("behavior group");
        assert_eq!(group.kind, NodeKind::Group);
        assert_eq!(group.state, NodeState::None);
    }
    assert!(!state.reveal("layouts.custom-layouts-folder"));
    assert!(!state.reveal("layouts.min-width"));
    assert!(
        state.tree().nodes().all(|node| node.kind != NodeKind::Fold),
        "Layouts page never contains Fold nodes"
    );
}

/// A box-only number keeps the visible row title as its name; its unit, drawn beside the box,
/// reaches a reader as the control's description, first in its resolved description.
#[test]
fn box_only_numbers_carry_their_unit_as_the_accessible_description() {
    let session = Session::new();
    let state = session.state();
    let tree = state.tree();
    let localizer = Localizer::with_locale("en");
    let mut units = Vec::new();
    for row in tree.nodes().filter(|node| node.kind == NodeKind::ListRow) {
        let Some(drawn) = tree
            .get(&row.id.child("unit"))
            .and_then(|unit| unit.text.as_ref())
        else {
            continue;
        };
        let Some(number) = row
            .children
            .iter()
            .find(|node| node.kind == NodeKind::Number && node.box_only)
        else {
            continue;
        };
        let key = row.id.key("row");
        assert_eq!(
            number.accessible_name, None,
            "{key:?}: named by the row title"
        );
        assert_eq!(
            number.description.as_ref(),
            Some(drawn),
            "{key:?}: the unit describes it"
        );
        let unit = drawn.resolve(&localizer);
        let described = described_text(tree, number, &localizer).unwrap_or_default();
        assert!(
            described.starts_with(&unit),
            "{key:?}: {described:?} starts with {unit:?}"
        );
        units.push(unit);
    }
    assert!(
        units.iter().any(|unit| unit == "%"),
        "the resize step says its %: {units:?}"
    );
}
