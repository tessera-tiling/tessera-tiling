// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn every_shortcut_row_title_is_named_in_the_language_it_shows() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for row in describe_command_shortcuts(&localizer, &model()) {
            assert!(!row.label.is_empty(), "{locale} names {}", row.command);
            let page = page_of(&model(), &state_of(ShortcutFilter::All, ""));
            let recorder = recorder_of(&page, &row.command);
            let name = recorder
                .accessible_name
                .as_ref()
                .expect("the recorder says the action it changes");
            assert_eq!(
                name.id, "ui-shortcut-change-for",
                "{locale} names {}",
                row.command
            );
            let action = name
                .args
                .iter()
                .find(|(key, _)| *key == "action")
                .map(|(_, value)| match value {
                    TextArg::Text(text) => text.id.as_str(),
                    _ => "",
                })
                .unwrap_or_default();
            assert!(
                !action.is_empty(),
                "{locale} names the action of {}",
                row.command
            );
            if !row.accelerator.is_empty() {
                let label = combination_label(&row.accelerator, &localizer)
                    .unwrap_or_else(|| panic!("{locale} reads {}", row.accelerator));
                assert!(!label.is_empty(), "{locale} reads {}", row.accelerator);
            }
        }
    }
}

#[test]
fn the_state_hands_a_library_every_anchor_and_node_of_the_page() {
    let state = ShortcutsPageState::new(content(), Rc::new(english()), Box::new(model));
    let anchors = state.anchors();
    let node = |anchor: &str| {
        anchors
            .iter()
            .find(|(name, _)| name == anchor)
            .map(|(_, id)| id.clone())
            .unwrap_or_else(|| panic!("{anchor} is an anchor"))
    };

    assert_eq!(
        node(SEARCH_ANCHOR),
        page_id().child("filter-row").child("search")
    );
    assert_eq!(
        node(BASES_ANCHOR),
        page_id().child("bases").child("toggle"),
        "the heading of the base combinations is not a shortcut row"
    );
    assert!(!is_shortcut_anchor(BASES_ANCHOR));
    for number in 1..=4u8 {
        for (key, _) in tessera_i18n::BASE_KEYS {
            let anchor = base_key_anchor(number, key);
            assert!(
                !is_shortcut_anchor(&anchor),
                "{anchor} is a box, not a shortcut row"
            );
            assert_eq!(
                node(&anchor),
                page_id()
                    .child("bases")
                    .keyed("group", number.to_string())
                    .child("keys")
                    .keyed("key", key)
            );
        }
    }
    for filter in shortcut_filter_choices(&rows_of(&model())) {
        let anchor = chip_anchor(filter);
        assert_eq!(
            node(&anchor),
            page_id()
                .child("filter-row")
                .child("filters")
                .keyed("chip", filter_key(filter))
        );
    }
    for row in rows_in(&page_of(&model(), &ShortcutsState::default())) {
        let command = row
            .id
            .to_string()
            .rsplit("/row:")
            .next()
            .filter(|tail| !tail.contains('/'))
            .unwrap_or_else(|| panic!("the id of a row names its command"))
            .to_owned();
        let anchor = command_anchor(&command);
        assert!(is_shortcut_anchor(&anchor), "{anchor} is a shortcut row");
        assert_eq!(anchor_command(&anchor), Some(command.as_str()));
        assert_eq!(
            node(&anchor),
            page_id()
                .child("list")
                .keyed("row", command)
                .child("controls")
                .child("recorder")
        );
    }
    assert_eq!(
        state.recorder("focus-main"),
        Some(
            page_id()
                .child("list")
                .keyed("row", "focus-main")
                .child("controls")
                .child("recorder")
        ),
        "the recorder of a command is the node its anchor names"
    );
    assert_eq!(state.recorder("no-such-command"), None);
}

#[test]
fn every_control_of_the_page_answers_to_its_anchor() {
    let page = page_of(&model(), &ShortcutsState::default());
    let node =
        |id: &NodeId| node_in(&page, id).unwrap_or_else(|| panic!("{id} is a node of the page"));

    let search = node(&page_id().child("filter-row").child("search"));
    assert_eq!(
        search.anchor.as_deref(),
        Some(SEARCH_ANCHOR),
        "the search field answers to the anchor of the page"
    );
    for filter in shortcut_filter_choices(&rows_of(&model())) {
        let chip = node(
            &page_id()
                .child("filter-row")
                .child("filters")
                .keyed("chip", filter_key(filter)),
        );
        assert_eq!(
            chip.anchor.as_deref(),
            Some(chip_anchor(filter).as_str()),
            "the chip of {filter:?} answers to its anchor"
        );
    }
    for number in 1..=4u8 {
        for key in ["control", "option", "shift", "command"] {
            let box_ = node(
                &page_id()
                    .child("bases")
                    .keyed("group", number.to_string())
                    .child("keys")
                    .keyed("key", key),
            );
            assert_eq!(
                box_.anchor.as_deref(),
                Some(base_key_anchor(number, key).as_str()),
                "the box of {key} of the base {number} answers to its anchor"
            );
        }
    }
    for row in rows_in(&page) {
        let command = row
            .id
            .to_string()
            .rsplit("/row:")
            .next()
            .filter(|tail| !tail.contains('/'))
            .unwrap_or_else(|| panic!("the id of a row names its command"))
            .to_owned();
        let recorder = node(&row.id.child("controls").child("recorder"));
        assert_eq!(
            recorder.anchor.as_deref(),
            Some(command_anchor(&command).as_str()),
            "the recorder of {command} answers to the anchor of its row"
        );
    }
}

#[test]
fn the_core_names_the_shortcut_a_recorder_records() {
    let state = ShortcutsPageState::new(content(), Rc::new(english()), Box::new(model));
    let recorder = page_id()
        .child("list")
        .keyed("row", "focus-main")
        .child("controls")
        .child("recorder");
    let label = tessera_ui::preferences::command_label("focus-main", &english());
    assert_eq!(
        state.spoken_name(&recorder).as_deref(),
        Some(label.as_str()),
        "the core names the shortcut the recorder records"
    );
    assert_eq!(
        state.spoken_name(&page_id().child("filter-row").child("search")),
        None,
        "the search records no shortcut"
    );
}

#[test]
fn the_conflict_text_is_the_sentence_the_model_words_once() {
    let mut model = model();
    model.shortcuts.collisions.push(collision("focus-main"));
    model
        .shortcuts
        .collision_holders
        .insert("focus-main".into(), Some(OWNER.into()));
    let held = Rc::new(RefCell::new(model));
    let session = Rc::clone(&held);
    let state = ShortcutsPageState::new(
        content(),
        Rc::new(english()),
        Box::new(move || session.borrow().clone()),
    );

    assert_eq!(state.conflict_text("focus-main"), OWNER);
    assert_eq!(
        state.conflict_text("swap-cw"),
        "",
        "a row that collides with nothing says nothing"
    );
}

#[test]
fn the_filter_choices_are_main_every_subject_all_and_conflicts_in_order() {
    let state = ShortcutsPageState::new(content(), Rc::new(english()), Box::new(model));
    let choices: Vec<ShortcutFilter> = state
        .filter_choices()
        .iter()
        .map(|(filter, _)| *filter)
        .collect();
    let expected = std::iter::once(ShortcutFilter::Primary)
        .chain(
            ShortcutSubject::ORDER
                .into_iter()
                .filter(|subject| rows_of(&model()).iter().any(|row| row.subject == *subject))
                .map(ShortcutFilter::Subject),
        )
        .chain([ShortcutFilter::All, ShortcutFilter::Conflicts])
        .collect::<Vec<_>>();
    assert_eq!(choices, expected);
    assert!(
        state
            .filter_choices()
            .iter()
            .all(|(_, caption)| !caption.is_empty()),
        "every chip says its group"
    );
}

#[test]
fn a_colliding_row_is_announced_with_its_label_and_who_holds_the_combination() {
    let mut model = model();
    model.shortcuts.collisions.push(collision("focus-main"));
    model
        .shortcuts
        .collision_holders
        .insert("focus-main".into(), Some(OWNER.into()));
    let held = Rc::new(RefCell::new(model));
    let session = Rc::clone(&held);
    let mut state = ShortcutsPageState::new(
        content(),
        Rc::new(english()),
        Box::new(move || session.borrow().clone()),
    );
    let recorder = page_id()
        .child("list")
        .keyed("row", "focus-main")
        .child("controls")
        .child("recorder");

    let effects = state.on_event(&recorder, Edit::Text("<Control><Alt>x".into()));
    let change = effects
        .into_iter()
        .find_map(|effect| match effect {
            tessera_ui::preferences::pages::driver::PageEffect::Submit(change) => Some(change),
            _ => None,
        })
        .expect("the edit is submitted");
    state.change_answered(&change, &Ok(()));
    let row = rows_of(&held.borrow())
        .into_iter()
        .find(|row| row.command == "focus-main")
        .expect("the row of the command");
    assert_eq!(row.conflict.as_deref(), Some(OWNER));
    assert_eq!(
        state.announcement(),
        Some(
            &TextRef::new(tessera_i18n::ids::UI_ABOUT_WARNING_SHORTCUT)
                .arg("action", TextArg::Data(row.label.clone()))
                .arg(
                    "owner",
                    TextArg::Data(row.conflict.clone().unwrap_or_default()),
                ),
        ),
        "the announcement names the conflicting row and owner"
    );
}

#[test]
fn showing_conflicts_checks_the_conflicts_chip() {
    let mut model = model();
    model.shortcuts.collisions.push(collision("focus-main"));
    let held = Rc::new(RefCell::new(model));
    let session = Rc::clone(&held);
    let mut state = ShortcutsPageState::new(
        content(),
        Rc::new(english()),
        Box::new(move || session.borrow().clone()),
    );
    state.show_conflicts();
    let filters = node_in(
        state.tree().root(),
        &page_id().child("filter-row").child("filters"),
    )
    .expect("the chips");
    let checked: Vec<_> = filters
        .children
        .iter()
        .filter(|chip| chip.state == NodeState::Checked(true))
        .filter_map(|chip| chip.id.key("chip").map(str::to_owned))
        .collect();
    assert_eq!(checked, [filter_key(ShortcutFilter::Conflicts)]);
}
