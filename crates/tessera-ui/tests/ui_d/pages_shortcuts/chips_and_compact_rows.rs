// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::BASE_KEYS;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::SizeRule;
use tessera_ui::toolkit::names::{Color, Measure};

use super::*;

#[test]
fn the_chips_sit_in_one_row_and_each_recorder_sits_inside_its_row_below_the_filters() {
    let model = model();
    let page = page_of(&model, &state_of(ShortcutFilter::All, ""));
    let tree = tree_of(page.clone());
    let frames = frames_of(&tree);

    let chips: Vec<Rect> = filter_chips(&page)
        .into_iter()
        .map(|chip| rect_of(&frames, &chip.id))
        .collect();
    assert!(chips.len() > 2);
    for pair in chips.windows(2) {
        assert_eq!(pair[0].y, pair[1].y, "the chips share a line");
        assert!(
            pair[0].x + pair[0].width <= pair[1].x,
            "the chips do not overlap"
        );
    }

    let list = child_of_kind(&page, NodeKind::List)[0];
    let list_rect = rect_of(&frames, &list.id);
    let chip_bottom = chips[0].y + chips[0].height;
    assert!(list_rect.y >= chip_bottom, "the list is below the chips");

    let mut previous_bottom = list_rect.y;
    for row in &list.children {
        let row_rect = rect_of(&frames, &row.id);
        let recorder = rect_of(&frames, &row.children[0].id);
        assert!(row_rect.y >= previous_bottom, "rows stack without overlap");
        assert!(row_rect.height >= MIN_ROW_HEIGHT);
        assert!(
            recorder.x >= row_rect.x
                && recorder.x + recorder.width <= row_rect.x + row_rect.width
                && recorder.y >= row_rect.y
                && recorder.y + recorder.height <= row_rect.y + row_rect.height,
            "the recorder sits inside its row: {recorder:?} in {row_rect:?}"
        );
        previous_bottom = row_rect.y + row_rect.height;
    }
}

#[test]
fn in_a_compact_window_the_row_controls_trail_the_name_and_the_chips_wrap() {
    let model = model();
    let page = page_of(&model, &state_of(ShortcutFilter::All, ""));
    let tree = tree_of(page.clone());
    let frames = compact_frames_of(&tree);
    // The page scrolls: only the width bounds it.
    let inside = |rect: Rect| rect.x + rect.width <= COMPACT_WINDOW_WIDTH;
    let apart = |a: Rect, b: Rect| {
        a.x + a.width <= b.x
            || b.x + b.width <= a.x
            || a.y + a.height <= b.y
            || b.y + b.height <= a.y
    };

    let chips: Vec<Rect> = filter_chips(&page)
        .into_iter()
        .map(|chip| rect_of(&frames, &chip.id))
        .collect();
    assert!(chips.len() > 2);
    for (at, chip) in chips.iter().enumerate() {
        assert!(inside(*chip), "the chip stays in the window: {chip:?}");
        for other in &chips[at + 1..] {
            assert!(apart(*chip, *other), "the chips do not overlap");
        }
    }
    assert!(
        chips
            .windows(2)
            .any(|pair| pair[1].y >= pair[0].y + pair[0].height),
        "the chips wrap onto a new line"
    );

    let list = child_of_kind(&page, NodeKind::List)[0];
    assert!(
        rect_of(&frames, &list.id).y
            >= chips.iter().map(|chip| chip.y + chip.height).max().unwrap(),
        "the list is below the chips"
    );
    for row in &list.children {
        let row_rect = rect_of(&frames, &row.id);
        let recorder = rect_of(&frames, &row.children[0].id);
        assert!(
            inside(row_rect),
            "the row stays in the window: {row_rect:?}"
        );
        assert!(
            recorder.x + recorder.width <= row_rect.x + row_rect.width,
            "the controls trail the name, inside the row: {recorder:?} in {row_rect:?}"
        );
        let mut parts = row.children.iter().map(|child| rect_of(&frames, &child.id));
        let mut seen = vec![parts.next().expect("a row has a recorder")];
        for part in parts {
            assert!(inside(part), "{part:?} stays in the window");
            assert!(seen.iter().all(|before| apart(*before, part)), "no overlap");
            seen.push(part);
        }
        assert!(
            seen.iter()
                .all(|part| part.y >= row_rect.y
                    && part.y + part.height <= row_rect.y + row_rect.height),
            "the parts sit inside their row: {seen:?} in {row_rect:?}"
        );
    }
}

#[test]
fn the_shortcuts_page_text_is_shown_resolved_in_every_shipped_catalog() {
    let mut model = model();
    model.shortcuts.registration = ShortcutRegistration::Registered;
    model.shortcuts.collisions.push(collision("focus-main"));
    model
        .shortcuts
        .command_accelerators
        .insert("focus-main".into(), "<Super>j".into());
    let open = ShortcutsState {
        filter: ShortcutFilter::All,
        folds: bases_open().folds,
        refused: Some((
            "focus-main".into(),
            TextRef::new(tessera_i18n::ids::ERROR_UI_SHORTCUT_ACCELERATOR_INVALID),
        )),
        base_refused: Some((
            3,
            TextRef::new(tessera_i18n::ids::ERROR_UI_MODIFIER_GROUP_IN_USE)
                .arg("number", TextArg::Count(3))
                .arg("count", TextArg::Count(2)),
        )),
        ..ShortcutsState::default()
    };
    let listed = tree_of(page_of(&model, &open));
    let empty = tree_of(page_of(&model, &state_of(ShortcutFilter::All, "zzzzqqqq")));

    for locale in shipped_locales() {
        for tree in [&listed, &empty] {
            for (id, text) in texts_shown(tree, locale) {
                let Some(text) = text else { continue };
                // A missing id comes back as itself, a missing argument as a Fluent hole.
                assert!(
                    !text.is_empty() && !text.contains("ui-") && !text.contains('{'),
                    "{locale} shows {text:?} for {id}"
                );
            }
        }
    }
    let named: BTreeSet<NodeId> = texts_shown(&listed, "en")
        .into_iter()
        .filter(|(_, text)| text.is_some())
        .map(|(id, _)| id)
        .collect();
    assert!(
        named.len() > 2 * rows_of(&model).len(),
        "rows and recorders are named"
    );
}

#[test]
fn the_page_realizes_one_peer_per_node() {
    let mut model = model();
    model.shortcuts.collisions.push(collision("focus-main"));
    let tree = tree_of(page_of(&model, &state_of(ShortcutFilter::All, "")));
    let mut realizer = Realizer::new(RecordingFactory::default());

    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("the page realizes with container placement");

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
        .realized_nodes(false)
        .map(|node| (node.id.clone(), node.kind))
        .collect();
    assert_eq!(created, declared);
}

#[test]
fn the_chip_in_use_is_checked_and_none_is_while_a_search_runs() {
    let model = model();
    let checked = |state: &ShortcutsState| -> Vec<String> {
        let page = page_of(&model, state);
        let filters =
            node_in(&page, &page_id().child("filter-row").child("filters")).expect("the chips");
        filters
            .children
            .iter()
            .filter(|chip| chip.state == NodeState::Checked(true))
            .filter_map(|chip| chip.id.key("chip").map(str::to_owned))
            .collect()
    };

    assert_eq!(checked(&ShortcutsState::default()), ["primary"]);
    assert_eq!(checked(&state_of(ShortcutFilter::All, "")), ["all"]);
    assert!(checked(&state_of(ShortcutFilter::All, "focus")).is_empty());
}

#[test]
fn the_search_shows_the_query_and_a_clear_button_exists_only_with_one() {
    let model = model();
    let plain = page_of(&model, &ShortcutsState::default());
    let typed = page_of(&model, &state_of(ShortcutFilter::Primary, "focus"));

    let search =
        node_in(&typed, &page_id().child("filter-row").child("search")).expect("the search");
    assert_eq!(search.state, NodeState::Text("focus".into()));
    assert!(node_in(&plain, &page_id().child("filter-row").child("clear")).is_none());
    let clear =
        node_in(&typed, &page_id().child("filter-row").child("clear")).expect("the clear button");
    assert_eq!(clear.kind, NodeKind::Button);
}

#[test]
fn the_search_is_a_text_field_that_takes_every_change() {
    let model = model();
    let held = Rc::new(RefCell::new(model));
    let mut state = ShortcutsPageState::new(
        content(),
        Rc::new(english()),
        Box::new(move || held.borrow().clone()),
    );
    let search = page_id().child("filter-row").child("search");

    assert_eq!(
        state.tree().get(&search).expect("the search").kind,
        NodeKind::TextField,
        "the search reports every change, not only the committed one"
    );

    state.on_event(&search, Edit::Text("focus".into()));

    assert_eq!(
        state.tree().get(&search).expect("the search").state,
        NodeState::Text("focus".into()),
        "the page holds the text the reader typed"
    );
    let listed: Vec<String> = state
        .tree()
        .get(&page_id().child("list"))
        .expect("the list of the commands")
        .children
        .iter()
        .map(|row| row.id.to_string())
        .collect();
    assert!(
        listed.iter().any(|id| id.ends_with("focus-main")),
        "the command the query names stays: {listed:?}"
    );
}

#[test]
fn a_row_has_a_more_menu_that_restores_or_disables_and_follows_the_recorder() {
    let mut model = model();
    model
        .general
        .unavailable
        .insert("shortcuts.toggle-float".into(), String::new());
    let page = page_of(&model, &state_of(ShortcutFilter::All, ""));

    let more =
        node_in(&page, &row_id("focus-main").child("controls").child("more")).expect("the menu");
    assert_eq!(more.kind, NodeKind::MenuButton);
    assert!(!more.layout.keeps_widest);
    assert_eq!(more.layout.size, SizeRule::Metric(Measure::SelectorWidth));
    assert_eq!(DesignValues::metric(Measure::SelectorWidth), Some(158));
    let look = DrawnValues::SELECTOR;
    assert_eq!(look.fill, Color::Field);
    assert_eq!(look.border_width, 1);
    assert_eq!(look.arrow_pad, 28);
    assert_eq!(look.radius, DrawnValues::DEFAULT.control_radius);
    assert_ne!(look.radius, DrawnValues::DEFAULT.pill.radius);
    let frames = frames_of(&tree_of(page.clone()));
    assert_eq!(
        rect_of(&frames, &more.id).width,
        158,
        "the selector width is the declared measure, not the measured text"
    );
    assert_eq!(
        more.options
            .iter()
            .map(|option| (option.key.as_str(), option.text.id.as_str()))
            .collect::<Vec<_>>(),
        [
            ("restore", "ui-shortcut-dialog-restore"),
            ("disable", "ui-shortcut-disable")
        ]
    );
    assert_eq!(more.selected, None);
    let recorder = node_in(
        &page,
        &row_id("toggle-float").child("controls").child("recorder"),
    )
    .unwrap();
    let more = node_in(
        &page,
        &row_id("toggle-float").child("controls").child("more"),
    )
    .unwrap();
    assert!(!recorder.enabled && !more.enabled, "both are off together");
}

#[test]
fn the_more_menu_shows_a_short_caption_and_keeps_its_sentence_as_the_accessible_name() {
    let page = page_of(&model(), &state_of(ShortcutFilter::All, ""));
    let more =
        node_in(&page, &row_id("focus-main").child("controls").child("more")).expect("the menu");
    let text = more.text.as_ref().expect("the menu shows a caption");
    let name = more
        .accessible_name
        .as_ref()
        .expect("the sentence names it");
    assert_eq!(
        (text.id.as_str(), text.args.is_empty()),
        ("ui-shortcuts-more", true)
    );
    assert_eq!(name.id, "ui-shortcut-more-for");
    assert_eq!(args_of(name), " action=[ui-command-focus-main]");
    for locale in shipped_locales() {
        let shown = Localizer::with_locale(locale).text(&text.id);
        assert!(shown != text.id && !shown.is_empty(), "{locale}: {shown:?}");
    }
}

#[test]
fn the_page_does_not_repeat_its_section_title_under_its_head() {
    let page = page_of(&model(), &state_of(ShortcutFilter::All, ""));
    assert!(
        page.children
            .iter()
            .all(|child| child.id != page_id().child("title")),
        "the head already names the section; the page draws no second title"
    );
}

#[test]
fn a_colliding_row_says_who_holds_the_combination_and_a_refused_one_says_why() {
    let mut model = model();
    model.shortcuts.collisions.push(collision("focus-main"));
    model
        .shortcuts
        .collision_holders
        .insert("focus-main".into(), Some(OWNER.into()));
    model
        .shortcuts
        .command_accelerators
        .insert("focus-main".into(), "<Super>j".into());
    let refused = ShortcutsState {
        refused: Some((
            "cycle-layout".into(),
            TextRef::new(tessera_i18n::ids::ERROR_UI_SHORTCUT_ACCELERATOR_INVALID),
        )),
        ..ShortcutsState::default()
    };
    let page = page_of(&model, &refused);

    let conflict = node_in(&page, &row_id("focus-main").child("conflict")).expect("the conflict");
    assert_eq!(conflict.kind, NodeKind::Note);
    assert_eq!(
        conflict.text,
        Some(
            TextRef::new(tessera_i18n::ids::UI_SHORTCUT_COLLISION_OCCUPIED)
                .arg("owner", TextArg::Data(OWNER.into()))
        )
    );
    assert!(node_in(&page, &row_id("cycle-layout").child("conflict")).is_none());
    let refusal = node_in(&page, &row_id("cycle-layout").child("refusal")).expect("the refusal");
    assert_eq!(
        refusal.text,
        Some(TextRef::new(
            tessera_i18n::ids::ERROR_UI_SHORTCUT_ACCELERATOR_INVALID
        ))
    );
    assert!(node_in(&page, &row_id("focus-main").child("refusal")).is_none());
}

#[test]
fn each_base_combination_names_its_use_or_how_to_create_it_and_ticks_its_keys() {
    let mut model = model();
    model.shortcuts.modifier_groups[2] = Some(vec!["control".into(), "shift".into()]);
    model.shortcuts.modifier_group_uses[2] = 5;
    model.shortcuts.modifier_groups[3] = None;
    let page = page_of(
        &model,
        &ShortcutsState {
            folds: bases_open().folds,
            base_refused: Some((
                3,
                TextRef::new(tessera_i18n::ids::ERROR_UI_MODIFIER_GROUP_SHIFT_ONLY),
            )),
            ..ShortcutsState::default()
        },
    );
    let group = |number: &str| page_id().child("bases").keyed("group", number);

    let uses = node_in(&page, &group("3").child("description")).expect("the uses");
    assert_eq!(
        uses.text,
        Some(
            TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASE_USES).arg("count", TextArg::Count(5))
        )
    );
    let unset = node_in(&page, &group("4").child("description")).expect("the unset note");
    assert_eq!(
        unset.text,
        Some(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASE_UNSET))
    );
    let ticks: Vec<(String, NodeState)> = BASE_KEYS
        .iter()
        .map(|(key, _)| {
            let node = node_in(&page, &group("3").child("keys").keyed("key", *key))
                .expect("a box per key");
            assert_eq!(node.kind, NodeKind::Switch);
            ((*key).to_owned(), node.state.clone())
        })
        .collect();
    assert_eq!(
        ticks,
        BASE_KEYS
            .iter()
            .zip([true, false, true, false])
            .map(|((key, _), checked)| ((*key).to_owned(), NodeState::Checked(checked)))
            .collect::<Vec<_>>()
    );
    assert!(node_in(&page, &group("4").child("refusal")).is_none());
    let refusal = node_in(&page, &group("3").child("refusal")).expect("the refusal");
    assert_eq!(
        refusal.text,
        Some(TextRef::new(
            tessera_i18n::ids::ERROR_UI_MODIFIER_GROUP_SHIFT_ONLY
        ))
    );
}

#[test]
fn the_filters_group_is_named_for_the_reader_and_the_chips_keep_their_text() {
    let page = page_of(&model(), &ShortcutsState::default());
    let filters =
        node_in(&page, &page_id().child("filter-row").child("filters")).expect("the filters");

    assert_eq!(
        filters
            .accessible_name
            .as_ref()
            .map(|name| name.id.as_str()),
        Some("ui-shortcuts-group-label")
    );
    assert!(filters.text.is_none());
    assert!(
        filters.layout.wrap,
        "eight chips must wrap, not force one rigid row"
    );
    assert!(
        filters
            .children
            .iter()
            .all(|chip| chip.text.is_some() && chip.accessible_name.is_none())
    );
}

#[test]
fn the_empty_group_is_announced_with_its_catalog_message() {
    let held = Rc::new(RefCell::new(model()));
    let mut state = ShortcutsPageState::new(
        content(),
        Rc::new(english()),
        Box::new(move || held.borrow().clone()),
    );
    let search = page_id().child("filter-row").child("search");

    state.on_event(&search, Edit::Text("zzzzqqqq".into()));

    let spoken = state.announcement().expect("the empty group is announced");

    assert_eq!(spoken.id, "ui-shortcuts-empty-announcement");
    assert!(spoken.args.is_empty());
}
