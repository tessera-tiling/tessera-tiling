// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_application_page_matches_the_golden() {
    insta::assert_snapshot!("application", outlined(&built(SectionId::Application)));
}

#[test]
fn the_mouse_page_matches_the_golden() {
    insta::assert_snapshot!("mouse", outlined(&built(SectionId::Mouse)));
}

#[test]
fn the_layouts_page_matches_the_golden() {
    insta::assert_snapshot!("layouts", outlined(&built(SectionId::Layouts)));
}

#[test]
fn the_area_rows_of_the_layouts_table_are_left_to_that_page() {
    let layouts = page(SectionId::Layouts);
    let areas: Vec<&str> = layouts
        .controls
        .iter()
        .map(|control| control.id.as_str())
        .filter(|id| is_workspace_row(id))
        .collect();
    assert!(
        !areas.is_empty(),
        "the default Layouts page lists a workspace"
    );
    let ids: BTreeSet<String> = tree_of(built(SectionId::Layouts))
        .nodes()
        .map(|node| node.id.to_string())
        .collect();
    for area in areas {
        assert!(
            ids.iter().all(|id| !id.contains(area)),
            "{area} is declared by the generic rows"
        );
    }
}

#[test]
fn a_control_is_a_row_under_its_own_id_with_the_node_of_its_kind() {
    let titled = titled_pages();
    assert!(titled.len() >= 3, "only {} pages have rows", titled.len());
    for (page, nodes) in titled {
        let again = rows::<Radios>(&content(), &page).unwrap();
        assert_eq!(nodes, again, "{:?} builds the same twice", page.section);
        let tree = tree_of(nodes);
        for control in page
            .controls
            .iter()
            .filter(|control| !drawn_by_page(&control.id) && !is_header_control(&control.id))
        {
            let parent = control
                .group
                .as_ref()
                .map_or_else(content, |group| content().keyed("group", group.id.as_str()));
            let title = control.label_id.expect("a titled page");
            if control.kind == ControlKind::Note {
                let note = tree.get(&parent.keyed("note", &control.id)).unwrap();
                assert_eq!(note.kind, NodeKind::Note, "{}", control.id);
                assert_eq!(note.text.as_ref().unwrap().id, title.as_str());
                continue;
            }
            let row = rows_page::row_id(&content(), control);
            let node = tree.get(&row).unwrap_or_else(|| panic!("no row {row}"));
            assert_eq!(node.kind, NodeKind::ListRow, "{}", control.id);
            let editor = tree.get(&row.child("control")).unwrap();
            let kind = match control.kind {
                ControlKind::Toggle => NodeKind::Switch,
                // A choice is one pop-up; a help line on an option puts it in a group.
                ControlKind::Choice
                    if control
                        .options
                        .iter()
                        .any(|option| option.description_id.is_some()) =>
                {
                    NodeKind::Group
                }
                ControlKind::Choice => NodeKind::Choice,
                ControlKind::Radio => NodeKind::Group,
                ControlKind::Slider => NodeKind::Number,
                ControlKind::TextEntry => NodeKind::Entry,
                ControlKind::Color => NodeKind::Color,
                ControlKind::Table => NodeKind::Table,
                ControlKind::Action => NodeKind::Button,
                ControlKind::Note => unreachable!(),
            };
            assert_eq!(editor.kind, kind, "{}", control.id);
            // The column of radios carries the title as the first line of its group, as a
            // fieldset carries its legend; every other row shows the title itself.
            let column = control.kind == ControlKind::Radio;
            if column {
                assert!(node.text.is_none(), "{}", control.id);
                let legend = editor.children.first().expect("the column is titled");
                assert_eq!(legend.id, editor.id.child("title"), "{}", control.id);
                assert_eq!(
                    legend.text.as_ref().unwrap().id,
                    title.as_str(),
                    "{}",
                    control.id
                );
            } else {
                assert_eq!(
                    node.text.as_ref().unwrap().id,
                    title.as_str(),
                    "{}",
                    control.id
                );
            }
            let radios = editor
                .children
                .iter()
                .flat_map(|option| &option.children)
                .filter(|node| node.kind == NodeKind::Radio)
                .count();
            assert_eq!(
                radios,
                if column { control.options.len() } else { 0 },
                "{}",
                control.id
            );
            let has = |name: &'static str| tree.get(&row.child(name)).is_some();
            let description = if column {
                editor.id.child("description")
            } else {
                row.child("description")
            };
            assert_eq!(
                tree.get(&description).is_some(),
                control.description_id.is_some()
            );
            assert_eq!(has("unit"), control.unit_message.is_some());
            assert_eq!(has("diagram"), control.diagram.is_some());
        }
    }
}

#[test]
fn a_group_is_declared_once_per_run_of_controls_in_page_order() {
    for (page, nodes) in titled_pages() {
        let mut runs: Vec<tessera_i18n::Message> = Vec::new();
        for group in page
            .controls
            .iter()
            .filter(|control| !drawn_by_page(&control.id) && !is_header_control(&control.id))
            .filter_map(|control| control.group.as_ref())
        {
            if runs.last() != Some(&group.id) {
                runs.push(group.id);
            }
        }
        let declared: Vec<&str> = nodes
            .iter()
            .filter(|node| node.kind == NodeKind::Group)
            .map(|node| node.text.as_ref().unwrap().id.as_str())
            .collect();
        let runs: Vec<&str> = runs.iter().map(|m| m.as_str()).collect();
        assert_eq!(declared, runs, "{:?}", page.section);
    }
}

#[test]
fn the_radios_of_one_control_are_a_column_related_apart_and_each_reads_as_its_help() {
    let (page, nodes) = titled_pages()
        .into_iter()
        .find(|(page, _)| {
            page.controls
                .iter()
                .any(|control| control.kind == ControlKind::Radio && control.options.len() > 1)
        })
        .expect("a page has a radio control with several options");
    let control = page
        .controls
        .iter()
        .find(|control| control.kind == ControlKind::Radio && control.options.len() > 1)
        .unwrap();
    let column = rows_page::control_id(&content(), control);
    let tree = tree_of(nodes);
    let frames = frames_of(&tree);
    let options: Vec<NodeId> = control
        .options
        .iter()
        .map(|option| column.keyed("option", option.label_id.as_str()))
        .collect();

    for pair in options.windows(2) {
        let (above, below) = (rect_of(&frames, &pair[0]), rect_of(&frames, &pair[1]));
        assert_eq!(
            below.y,
            above.y + above.height + Table.spacing(Spacing::OptionColumn),
            "{}",
            pair[1]
        );
    }
    for (option, id) in control.options.iter().zip(&options) {
        if option.description_id.is_some() {
            let radio = rect_of(&frames, &id.child("radio"));
            let help = rect_of(&frames, &id.child("help"));
            assert_eq!(
                help.y,
                radio.y + radio.height + Table.spacing(Spacing::Caption),
                "{id}"
            );
        }
    }
}

#[test]
fn the_title_of_the_radios_of_the_application_page_is_the_first_line_of_its_group() {
    let (page, nodes) = titled_pages()
        .into_iter()
        .find(|(page, _)| page.section == SectionId::Application)
        .expect("the Application page has rows");
    let control = page
        .controls
        .iter()
        .find(|control| control.kind == ControlKind::Radio && control.options.len() > 1)
        .expect("the Application page offers a radio control with several options");
    let title = control.label_id.expect("a titled page");
    let column = rows_page::control_id(&content(), control);
    let tree = tree_of(nodes);
    let group = tree.get(&column).expect("the column is declared");

    // The group holds the title as its first child, the way the fieldset holds its
    // legend, and the row shows the title no more.
    let legend = group.children.first().expect("the column is titled");
    assert_eq!(legend.id, column.child("title"));
    assert_eq!(legend.text.as_ref().unwrap().id, title.as_str());
    let row = tree
        .get(&rows_page::row_id(&content(), control))
        .expect("the row of the control");
    assert!(row.text.is_none(), "the title is drawn once");

    // The gap of the group, not the gap of the row, separates the title from the first option.
    assert_eq!(group.layout.gap, Some(Spacing::OptionColumn));
    let frames = frames_of(&tree);
    let above = rect_of(&frames, &legend.id);
    let first = rect_of(
        &frames,
        &column.keyed("option", control.options[0].label_id.as_str()),
    );
    assert_eq!(
        first.y,
        above.y + above.height + Table.spacing(Spacing::OptionColumn),
        "the gap of the group"
    );
}

#[test]
fn radio_column_description_is_between_title_and_options() {
    // No catalog radio is described, so the smart-gaps choice is declared as a radio.
    let mut page = page(SectionId::Spacing);
    let control = page
        .controls
        .iter_mut()
        .find(|control| control.id == "spacing.smart-gaps")
        .expect("smart gaps control");
    control.kind = ControlKind::Radio;
    let control = &page
        .controls
        .iter()
        .find(|control| control.id == "spacing.smart-gaps")
        .unwrap()
        .clone();
    let column = rows_page::control_id(&content(), control);
    let tree = tree_of(rows::<Radios>(&content(), &page).unwrap());
    let frames = frames_of(&tree);
    let title = rect_of(&frames, &column.child("title"));
    let description = rect_of(&frames, &column.child("description"));
    let option = rect_of(
        &frames,
        &column.keyed("option", control.options[0].label_id.as_str()),
    );
    assert!(description.y >= title.y + title.height);
    assert!(option.y >= description.y + description.height);
    assert_eq!(description.x, option.x);
    assert_eq!(description.width, option.width);
}

#[test]
fn the_options_of_a_radio_control_fill_the_value_of_their_row_and_each_help_is_as_wide_as_its_option()
 {
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.model.preferences.general.mcp_enabled = true;
    let page = draft
        .pages(&Localizer::with_locale("en"))
        .into_iter()
        .find(|page| page.section == SectionId::Application)
        .expect("the application page is offered");
    let tree = tree_of(rows::<Radios>(&content(), &page).expect("every control has a title"));
    let frames = frames_of(&tree);
    let mut seen = 0;
    for control in page.controls.iter().filter(|control| {
        matches!(control.kind, ControlKind::Radio | ControlKind::Choice)
            && control.options.len() > 1
    }) {
        let column = rows_page::control_id(&content(), control);
        let row = rect_of(&frames, &rows_page::row_id(&content(), control));
        let group = rect_of(&frames, &column);
        // The row pads itself: the column fills what its padding leaves.
        let pad = DrawnValues::DEFAULT.card.padding_inline;
        let room = row.width - 2 * pad;
        assert_eq!(group.x + group.width, row.x + row.width - pad, "{column}");
        assert!(
            group.width * 10 >= room * 9,
            "{column} is {} of {}",
            group.width,
            room
        );
        for option in control
            .options
            .iter()
            .filter(|o| o.description_id.is_some())
        {
            let id = column.keyed("option", option.label_id.as_str());
            let (whole, help) = (rect_of(&frames, &id), rect_of(&frames, &id.child("help")));
            assert_eq!(whole.width, group.width, "{id}");
            assert!(help.x + help.width <= whole.x + whole.width, "{id}");
            assert!(help.width >= 40, "{id} is {} wide", help.width);
            seen += 1;
        }
    }
    assert!(seen > 0, "the agents page has a radio option with help");
}

#[test]
fn a_control_titled_by_the_users_own_text_is_titled_by_that_text() {
    let shortcuts = page(SectionId::Shortcuts);
    let command = shortcuts
        .controls
        .iter()
        .find(|control| control.label_id.is_none())
        .expect("a command is named by the shortcut table, not the catalog");
    let tree = tree_of(rows::<Radios>(&content(), &shortcuts).expect("a command has a title"));
    let row = tree
        .get(&rows_page::row_id(&content(), command))
        .expect("the command has a row");
    assert_eq!(row.text, Some(TextRef::verbatim(command.label.clone())));
}

#[test]
fn a_control_with_a_blank_label_and_no_catalog_id_is_reported_untitled() {
    let mut blank = page(SectionId::Shortcuts);
    let id = {
        let control = blank
            .controls
            .iter_mut()
            .find(|control| control.label_id.is_none())
            .expect("a command is named by the shortcut table, not the catalog");
        control.label.clear();
        control.id.clone()
    };
    assert_eq!(
        rows::<Radios>(&content(), &blank),
        Err(RowsError::Untitled { id })
    );
}

#[test]
fn every_row_text_is_in_every_shipped_catalog() {
    let mut ids = BTreeSet::new();
    let mut texts: Vec<TextRef> = Vec::new();
    for (_, nodes) in titled_pages() {
        for node in tree_of(nodes).nodes() {
            for text in node.text.iter() {
                if ids.insert(text.id.clone()) {
                    texts.push(text.clone());
                }
            }
        }
    }
    assert!(ids.len() > 30, "only {} ids", ids.len());

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for text in &texts {
            // A text with arguments (the size the margins keep) is read as the tree has it.
            let shown = text.resolve(&localizer);
            assert!(
                !shown.is_empty() && shown != text.id,
                "{locale} lacks {}: {shown:?}",
                text.id
            );
        }
    }
}

#[test]
fn a_radio_is_radios_up_to_the_profile_threshold_and_a_choice_is_always_one_popup() {
    let (radios, choices) = single_choices::<Radios>();
    let (none, popups) = single_choices::<Few<0>>();
    assert!(
        radios > 0 && choices > 0,
        "{radios} radios, {choices} popups"
    );
    assert!(none == 0, "{none} radios under no few options");
    assert_eq!(popups, radios + choices, "every single choice is a popup");
}

#[test]
fn the_rows_realize_one_peer_per_node() {
    let tree = tree_of(built(SectionId::Application));
    let mut realizer = Realizer::new(RecordingFactory::default());

    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the rows realize with container placement");

    let created: Vec<(NodeId, NodeKind)> = realizer
        .factory()
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Create { id, kind, .. } => Some((id, kind)),
            _ => None,
        })
        .collect();
    let declared: Vec<(NodeId, NodeKind)> = tree
        .nodes()
        .map(|node| (node.id.clone(), node.kind))
        .collect();
    assert_eq!(created, declared);
}

#[test]
fn every_row_text_resolves_with_the_arguments_it_needs() {
    let localizer = Localizer::with_locale("en");
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let mut realized = BTreeSet::new();
    for page in draft.pages(&localizer) {
        for nodes in [
            rows::<Radios>(&content(), &page),
            rows::<Few<0>>(&content(), &page),
        ] {
            let Ok(nodes) = nodes else { continue };
            let mut realizer = Realizer::new(RecordingFactory::default());
            realizer
                .realize(
                    &tree_of(nodes),
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("the rows realize with container placement");
            for call in realizer.factory().calls() {
                if let Call::Create {
                    id, text, options, ..
                } = call
                {
                    for shown in text.iter().chain(options.iter().map(|option| &option.text)) {
                        assert!(!shown.contains("{$"), "{id} lacks an argument: {shown:?}");
                    }
                }
            }
            realized.insert(format!("{:?}", page.section));
        }
    }
    assert!(realized.contains("Spacing"), "{realized:?}");
}

#[test]
fn a_popup_choice_shows_the_help_of_the_selected_option_and_no_note_without_one() {
    let popups = popup_controls();
    assert!(!popups.is_empty(), "a pop-up choice has help to show");
    let mut without = 0;
    for (mut page, at) in popups {
        // No shipped pop-up mixes options with and without help yet; take the help off one.
        page.controls[at].options[0].description_id = None;
        for option in &page.controls[at].options {
            let mut page = page.clone();
            page.controls[at].value = option.label.clone();
            let tree = tree_of(rows::<Few<0>>(&content(), &page).unwrap());
            let help = tree.get(&help_id(&page, at));
            assert!(
                help.is_none_or(|help| help.kind == NodeKind::Note),
                "{}",
                option.label
            );
            assert_eq!(
                help.map(|help| help.text.as_ref().unwrap().id.as_str()),
                option.description_id.map(|id| id.as_str()),
                "{}",
                option.label
            );
            let group = tree.get(&control_id(&page, at)).unwrap();
            assert_eq!(group.children.len(), 1 + usize::from(help.is_some()));
            without += usize::from(help.is_none());
        }
    }
    assert!(without > 0, "a pop-up was shown on an option with no help");
}

#[test]
fn changing_the_selection_updates_the_popup_and_its_help_without_rebuilding_the_page() {
    let (page, at) = popup_controls()
        .into_iter()
        .find(|(page, at)| {
            let helps: BTreeSet<_> = page.controls[*at]
                .options
                .iter()
                .filter_map(|option| option.description_id)
                .collect();
            helps.len() > 1
        })
        .expect("a pop-up choice has two options with their own help");
    let control = &page.controls[at];
    let (from, to) = control
        .options
        .iter()
        .filter(|option| option.description_id.is_some())
        .map(|option| (option.label.clone(), option.description_id))
        .fold((None, None), |(from, to), option| match (&from, &to) {
            (None, _) => (Some(option), to),
            (Some(first), None) if first.1 != option.1 => (from, Some(option)),
            _ => (from, to),
        });
    let (from, to) = (from.unwrap(), to.unwrap());
    let mut moved = page.clone();
    moved.controls[at].value = to.0.clone();
    let mut start = page.clone();
    start.controls[at].value = from.0.clone();

    let tree = |page: &PreferencesPage| tree_of(rows::<Few<0>>(&content(), page).unwrap());
    let (before, after) = (tree(&start), tree(&moved));
    let ids = |tree: &Tree| -> Vec<NodeId> { tree.nodes().map(|n| n.id.clone()).collect() };
    assert_eq!(ids(&before), ids(&after));

    let mut realizer = Realizer::new(RecordingFactory::default());
    let localizer = Localizer::with_locale("en");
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
    // Each node of the first tree was created, then updated with its node.
    let created = 2 * before.nodes().count();
    let later: Vec<&Call> = calls.iter().skip(created).collect();
    let popup = popup_id(&content(), &page.controls[at]);
    let chosen = control
        .options
        .iter()
        .position(|option| option.label == to.0);
    let help = help_id(&page, at);
    assert!(
        matches!(later.as_slice(), [
            Call::Update { id: first, selected, .. },
            Call::Update { id: second, text, .. },
        ] if *first == popup && *selected == chosen
            && *second == help && *text == to.1.map(|id| id.text(&localizer))),
        "{later:?}"
    );
}

#[test]
fn a_radio_choice_keeps_the_help_line_of_each_of_its_options() {
    for (page, at) in popup_controls() {
        let control = &page.controls[at];
        let tree = tree_of(rows::<Radios>(&content(), &page).unwrap());
        assert!(tree.get(&help_id(&page, at)).is_none(), "{}", control.id);
        let column = control_id(&page, at);
        for option in &control.options {
            let id = column
                .keyed("option", option.label_id.as_str())
                .child("help");
            assert_eq!(
                tree.get(&id)
                    .map(|help| help.text.as_ref().unwrap().id.as_str()),
                option.description_id.map(|id| id.as_str()),
                "{id}"
            );
        }
    }
}

#[test]
fn a_switch_node_carries_its_on_off_state() {
    for (control, node) in of_kind(ControlKind::Toggle) {
        let on: bool = control.value.parse().unwrap();
        assert_eq!(node.state, NodeState::Checked(on), "{}", control.id);
    }
}

#[test]
fn a_number_node_carries_its_value() {
    for (control, node) in of_kind(ControlKind::Slider) {
        let value: u32 = control.value.parse().unwrap();
        let NodeState::Number(number) = node.state else {
            panic!("{} has no number state", control.id);
        };
        assert_eq!(number.value, value, "{}", control.id);
    }
}

#[test]
fn a_number_row_declares_its_range_and_step() {
    for (control, node) in of_kind(ControlKind::Slider) {
        let (low, high) = slider_bounds(&control.id).expect("a number row has a range");
        let NodeState::Number(number) = node.state else {
            panic!("{} has no number state", control.id);
        };
        assert_eq!((number.low, number.high, number.step), (low, high, 1));
    }
}

#[test]
fn a_plain_choice_lists_its_options_and_the_one_chosen() {
    for (section, id, count) in [
        (
            SectionId::Application,
            "application.language",
            shipped_locales().len() + 1,
        ),
        (
            SectionId::Layouts,
            "tiling.layout",
            tessera_core::layout::LayoutId::ALL.len(),
        ),
    ] {
        let tree = tree_of(built(section));
        let choice = tree
            .nodes()
            .find(|node| node.anchor.as_deref() == Some(id))
            .unwrap_or_else(|| panic!("no node named {id}"));
        assert_eq!(choice.kind, NodeKind::Choice, "{id}");
        assert_eq!(choice.options.len(), count, "{id}");
        assert!(choice.selected.is_some(), "{id}");
    }
}

/// The search anchors of the Layouts page are the ids of the rows themselves (no alias): the
/// node of an anchor is the row of that control.
#[test]
fn the_layouts_anchors_name_the_rows_of_their_controls() {
    let tree = tree_of(built(SectionId::Layouts));
    for (anchor, row) in [
        ("tiling.layout", "tiling.layout"),
        ("general.restore-layouts", "general.restore-layouts"),
    ] {
        let node = tree
            .node_of_anchor(anchor)
            .unwrap_or_else(|| panic!("{anchor} names no node"));
        assert_eq!(node.id.key("row"), Some(row), "{anchor}");
    }
}

#[test]
fn the_help_of_a_radio_declares_the_label_inset_and_the_help_gap() {
    fn options(node: &TreeNode, out: &mut Vec<TreeNode>) {
        if node.id.to_string().contains("option") && node.kind == NodeKind::Group {
            out.push(node.clone());
        }
        node.children.iter().for_each(|child| options(child, out));
    }
    let mut found = Vec::new();
    for (_, nodes) in titled_pages() {
        nodes.iter().for_each(|node| options(node, &mut found));
    }
    let mut seen = 0;
    for option in &found {
        let Some(help) = option.children.iter().find(|n| n.kind == NodeKind::Note) else {
            continue;
        };
        seen += 1;
        assert_eq!(help.layout.note_inset, Some(Measure::RadioTitleInset));
        assert_eq!(option.layout.gap, Some(Spacing::Caption));
    }
    assert!(seen > 0);
}
