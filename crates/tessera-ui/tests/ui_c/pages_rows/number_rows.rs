// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::edit::slider_bounds;

#[test]
fn a_wide_number_and_a_narrow_one_both_declare_a_knob_over_the_range_of_the_box() {
    let numbers = of_kind(ControlKind::Slider);
    let range = |id: &str| {
        numbers
            .iter()
            .find_map(|(control, node)| match &node.state {
                NodeState::Number(number) if control.id == id => {
                    Some((node.kind, number.low, number.high))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id} is a number row"))
    };
    // One node, one range: each row uses its core-declared slider bounds.
    for id in [
        "layouts.min-width",
        "tiling.gap",
        "tiling.padding",
        "spacing.padding-top",
    ] {
        let bounds = slider_bounds(id).expect("slider bounds are declared");
        assert_eq!(range(id), (NodeKind::Number, bounds.0, bounds.1));
    }
}

#[test]
fn the_row_of_a_number_carries_its_unit() {
    let mut units = 0;
    for (page, nodes) in titled_pages() {
        let tree = tree_of(nodes);
        for control in page
            .controls
            .iter()
            .filter(|control| control.kind == ControlKind::Slider && !drawn_by_page(&control.id))
        {
            let Some(unit_id) = control.unit_message else {
                continue;
            };
            let row = tree
                .nodes()
                .find(|node| {
                    node.kind == NodeKind::ListRow && node.id.key("row") == Some(&control.id)
                })
                .unwrap_or_else(|| panic!("{} has a row", control.id));
            let unit = tree
                .get(&row.id.child("unit"))
                .unwrap_or_else(|| panic!("{} has no unit", control.id));
            assert_eq!(
                unit.text.as_ref().unwrap().id,
                unit_id.as_str(),
                "{}",
                control.id
            );
            units += 1;
        }
    }
    assert!(units > 0, "a number row has a unit");
}

#[test]
fn the_refusal_of_a_row_is_a_failure_child_of_that_row() {
    let tree = tree_of(built(SectionId::Layouts));
    let row = tree
        .nodes()
        .find(|node| {
            node.kind == NodeKind::ListRow && node.id.key("row") == Some("layouts.min-width")
        })
        .expect("the Layouts page has the minimum width row");
    let line = refusal(
        &row.id,
        TextRef::new(tessera_i18n::ids::ERROR_UI_PREFERENCE_NUMBER),
    );
    assert!(line.id.is_child_of(&row.id), "{}", line.id);
    assert!(line.id.to_string().ends_with("/error"), "{}", line.id);
    assert_eq!(line.id.key("row"), Some("layouts.min-width"));
    assert_eq!(line.kind, NodeKind::Feedback);
    assert_eq!(line.level, Level::Failure);
    assert_eq!(line.text.unwrap().id, "error-ui-preference-number");
}

#[test]
fn the_organization_switch_is_not_a_row_of_the_page() {
    let ids: Vec<String> = tree_of(built(SectionId::Application))
        .nodes()
        .map(|node| node.id.to_string())
        .collect();
    assert!(
        page(SectionId::Application)
            .controls
            .iter()
            .any(|control| control.id == "application.tiling"),
        "the page still lists the switch for the search"
    );
    assert!(
        ids.iter().all(|id| !id.contains("application.tiling")),
        "{ids:?}"
    );
}

#[test]
fn the_rows_the_page_draws_in_its_own_cards_are_left_out() {
    let tree = tree_of(built(SectionId::Layouts));
    for id in [
        "session.main-pane-count",
        "session.main-pane-ratio",
        "session.arrangement",
        "workspaces.per-workspace-layouts",
    ] {
        assert!(
            tree.nodes().all(|node| node.id.key("row") != Some(id)),
            "{id} is declared by the generic rows"
        );
    }
    assert!(
        tree.nodes().all(|node| node
            .text
            .as_ref()
            .is_none_or(|text| text.id != LAYOUTS_WHERE_TITLE.as_str())),
        "the Where to use heading is declared by the generic rows"
    );
}

#[test]
fn an_entry_node_carries_its_text() {
    for (control, node) in of_kind(ControlKind::TextEntry) {
        assert_eq!(node.state, NodeState::Text(control.value), "{}", control.id);
    }
}

#[test]
fn a_popup_carries_the_option_chosen() {
    for (control, editor) in choices::<Few<0>>() {
        let popup = if editor.kind == NodeKind::Choice {
            &editor
        } else {
            &editor.children[0]
        };
        assert_eq!(popup.kind, NodeKind::Choice, "{}", control.id);
        let chosen = control
            .options
            .iter()
            .position(|option| option.label == control.value);
        assert!(chosen.is_some(), "{} names its option", control.id);
        assert_eq!(popup.selected, chosen, "{}", control.id);
    }
}

#[test]
fn a_radio_column_checks_the_option_chosen_alone() {
    for (control, column) in choices::<Radios>()
        .into_iter()
        .filter(|(control, _)| control.kind == ControlKind::Radio)
    {
        let mut children = column.children.iter();
        let title = children.next().expect("the column is titled");
        assert_eq!(title.id, column.id.child("title"), "{}", control.id);
        if control.description_id.is_some() {
            let description = children.next().expect("the column is described");
            assert_eq!(
                description.id,
                column.id.child("description"),
                "{}",
                control.id
            );
        }
        let checked: Vec<NodeState> = children
            .map(|option| {
                assert!(option.id.key("option").is_some(), "{}", option.id);
                option.children[0].state.clone()
            })
            .collect();
        let expected: Vec<NodeState> = control
            .options
            .iter()
            .map(|option| NodeState::Checked(option.label == control.value))
            .collect();
        assert_eq!(checked, expected, "{}", control.id);
        assert!(
            expected.contains(&NodeState::Checked(true)),
            "{}",
            control.id
        );
    }
}

#[test]
fn a_disabled_control_declares_its_editor_and_each_choice_disabled() {
    let mut disabled = 0;
    for (control, editor) in editors::<Radios>().into_iter().chain(editors::<Few<0>>()) {
        let mut pending = vec![&editor];
        while let Some(node) = pending.pop() {
            if node.kind != NodeKind::Note {
                assert_eq!(node.enabled, control.enabled, "{}", node.id);
            }
            pending.extend(&node.children);
        }
        disabled += usize::from(!control.enabled);
    }
    assert!(disabled > 0, "a page has a disabled control");
}

#[test]
fn changing_one_value_updates_that_node_alone() {
    let (page, at) = titled_pages()
        .into_iter()
        .find_map(|(page, _)| {
            let at = page.controls.iter().position(|control| {
                control.kind == ControlKind::Toggle && !is_header_control(&control.id)
            })?;
            Some((page, at))
        })
        .expect("a page has a switch");
    let mut flipped = page.clone();
    let on: bool = page.controls[at].value.parse().unwrap();
    flipped.controls[at].value = (!on).to_string();

    let mut realizer = Realizer::new(RecordingFactory::default());
    let localizer = Localizer::with_locale("en");
    let before = tree_of(rows::<Radios>(&content(), &page).unwrap());
    let after = tree_of(rows::<Radios>(&content(), &flipped).unwrap());
    for tree in [&before, &after] {
        realizer
            .realize(
                tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .unwrap();
    }
    let calls = realizer.factory().calls();
    let later: Vec<&Call> = calls.iter().skip(2 * before.nodes().count()).collect();
    let switch = control_id(&page, at);
    assert!(
        matches!(later.as_slice(), [Call::Update { id, .. }] if *id == switch),
        "{later:?}"
    );
}
/// A refused decoration is a note under the choice, with its own text as its title; one note
/// must not fail the whole Spacing page.
#[test]
fn decoration_refusal_notes_are_listed_under_the_choice_and_the_page_declares() {
    use tessera_ui::preferences::DecorationsSupport;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    let mut model = UiModel::for_locale("en");

    model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.preferences.general.decorations_support = DecorationsSupport::Supported {
        refusals: vec![
            "First window keeps its decorations.".to_owned(),
            "Second.".to_owned(),
        ],
    };
    let appearance = PreferencesDraft::from_model(model)
        .pages(&Localizer::with_locale("en"))
        .into_iter()
        .find(|page| page.section == SectionId::Spacing)
        .expect("Appearance is offered");

    let ids: Vec<&str> = appearance.controls.iter().map(|c| c.id.as_str()).collect();
    let choice = ids
        .iter()
        .position(|id| *id == "spacing.look")
        .expect("the choice");
    assert_eq!(
        &ids[choice + 1..],
        [
            "spacing.window-decorations-refused.0",
            "spacing.window-decorations-refused.1"
        ]
    );
    assert!(rows::<Radios>(&content(), &appearance).is_ok());
}
