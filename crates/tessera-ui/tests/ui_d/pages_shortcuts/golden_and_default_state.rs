// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::chord::{ChordKey, ChordMods, accelerator_of};
use tessera_ui::preferences::pages::shortcuts::base_key_id;

/// The accelerator the core's chord type renders: a fixture holds a combination, never
/// accelerator syntax typed by hand.
fn chord(mods: ChordMods, key: char) -> String {
    accelerator_of(
        mods,
        ChordKey::from_char(key).expect("a character key takes a chord"),
    )
    .expect("a character key names itself")
}

fn super_j() -> String {
    chord(
        ChordMods {
            super_key: true,
            ..ChordMods::default()
        },
        'j',
    )
}

fn alt_m() -> String {
    chord(
        ChordMods {
            alt: true,
            ..ChordMods::default()
        },
        'm',
    )
}

fn control_k() -> String {
    chord(
        ChordMods {
            control: true,
            ..ChordMods::default()
        },
        'k',
    )
}

#[test]
fn the_golden_lists_the_main_commands_with_their_conflict_under_the_default_state() {
    let mut model = model();
    model.shortcuts.registration = ShortcutRegistration::Registered;
    model.shortcuts.collisions.push(collision("focus-main"));
    model
        .shortcuts
        .collision_holders
        .insert("focus-main".into(), Some(OWNER.into()));
    model
        .shortcuts
        .command_accelerators
        .insert("focus-main".into(), super_j());
    model
        .general
        .unavailable
        .insert("shortcuts.toggle-float".into(), String::new());

    let page = page_of(&model, &ShortcutsState::default());

    insta::assert_snapshot!("shortcuts", outlined(&page));
}

#[test]
fn the_default_state_is_the_main_group_without_a_query() {
    let state = ShortcutsState::default();

    assert_eq!(state.filter, ShortcutFilter::Primary);
    assert!(state.query.is_empty());
    assert_eq!(state.folds, FoldState::default());
    assert!(state.refused.is_none() && state.base_refused.is_none());
}

#[test]
fn the_page_is_the_group_keyed_by_its_section_under_the_content() {
    let page = page_of(&model(), &ShortcutsState::default());

    assert_eq!(page.id, content().keyed("page", SectionId::Shortcuts.id()));
    assert_eq!(page.kind, NodeKind::Group);
}

#[test]
fn a_chip_exists_for_each_choice_the_model_offers_in_order() {
    let model = model();
    let rows = rows_of(&model);
    let page = page(&content(), &model, &rows, &ShortcutsState::default());
    let chips = filter_chips(&page);

    let expected = tessera_ui::preferences::sections::shortcut_filter_choices(&rows);
    assert_eq!(chips.len(), expected.len());
    assert_eq!(
        chips
            .first()
            .and_then(|chip| chip.text.as_ref())
            .map(|t| t.id.as_str()),
        Some("ui-shortcuts-filter-primary")
    );
    assert_eq!(
        chips
            .last()
            .and_then(|chip| chip.text.as_ref())
            .map(|t| t.id.as_str()),
        Some("ui-shortcuts-group-conflicts")
    );
    let ids: BTreeSet<&NodeId> = chips.iter().map(|chip| &chip.id).collect();
    assert_eq!(ids.len(), chips.len(), "each chip has its own id");
}

#[test]
fn the_conflicts_chip_carries_the_count_only_when_something_collides() {
    let mut model = model();
    model.shortcuts.collisions.push(collision("focus-main"));
    model.shortcuts.collisions.push(collision("swap-main"));
    let page = page_of(&model, &ShortcutsState::default());
    let chip = filter_chips(&page)
        .last()
        .and_then(|chip| chip.text.clone())
        .expect("the conflicts chip has text");

    assert_eq!(chip.id, "ui-shortcuts-filter-conflicts");
    assert_eq!(chip.args, [("count", TextArg::Count(2))]);
}

#[test]
fn the_main_group_lists_every_main_command() {
    let page = page_of(&model(), &ShortcutsState::default());
    assert_eq!(
        rows_in(&page).len(),
        tessera_ui::ShortcutAction::ALL.len() + 1
    );
}

#[test]
fn the_all_group_lists_every_command_the_page_offers() {
    let model = model();
    let page = page_of(&model, &state_of(ShortcutFilter::All, ""));

    assert_eq!(rows_in(&page).len(), rows_of(&model).len());
}

#[test]
fn a_group_lists_only_its_commands() {
    let model = model();
    let filter = ShortcutFilter::Subject(ShortcutSubject::Monitors);
    let page = page_of(&model, &state_of(filter, ""));
    let expected: Vec<String> = rows_of(&model)
        .into_iter()
        .filter(|row| row.subject == ShortcutSubject::Monitors)
        .map(|row| row.command)
        .collect();

    let ids = commands_in(&page);
    assert!(!expected.is_empty());
    assert_eq!(ids.len(), expected.len());
    for command in expected {
        assert!(
            ids.iter().any(|id| id.ends_with(&command)),
            "{command} is listed"
        );
    }
}

#[test]
fn a_group_the_page_does_not_offer_falls_back_to_the_main_group() {
    let mut without_areas = model();
    without_areas
        .general
        .unavailable
        .insert("workspaces.assignments".into(), String::new());
    let areas = ShortcutFilter::Subject(ShortcutSubject::Areas);

    let page = page_of(&without_areas, &state_of(areas, ""));

    assert_eq!(
        rows_in(&page).len(),
        tessera_ui::ShortcutAction::ALL.len() + 1
    );
}

#[test]
fn a_query_finds_a_command_that_the_group_hides() {
    let model = model();
    let rows = rows_of(&model);
    let hidden = rows
        .iter()
        .find(|row| !row.primary)
        .expect("a command outside the main group");
    let query = hidden.label.to_lowercase();

    let page = page_of(&model, &state_of(ShortcutFilter::Primary, &query));

    assert!(
        commands_in(&page)
            .iter()
            .any(|id| id.ends_with(&hidden.command)),
        "{} is found by {query:?}",
        hidden.command
    );
}

#[test]
fn a_query_with_no_match_says_so_instead_of_listing_an_empty_list() {
    let page = page_of(&model(), &state_of(ShortcutFilter::All, "zzzzqqqq"));
    let empty = page
        .children
        .iter()
        .find(|child| child.id == page.id.child("empty"))
        .expect("the empty state");
    let ids: Vec<&str> = empty
        .children
        .iter()
        .filter_map(|child| child.text.as_ref())
        .map(|text| text.id.as_str())
        .collect();

    assert!(rows_in(&page).is_empty());
    assert_eq!(ids, ["ui-shortcuts-empty-title", "ui-shortcuts-empty-hint"]);
}

#[test]
fn a_row_is_keyed_by_its_command_and_holds_the_name_a_recorder_leaf_and_its_more_menu() {
    let model = model();
    let page = page_of(&model, &ShortcutsState::default());
    let list = child_of_kind(&page, NodeKind::List);
    let first = rows_in(&page)[0];

    assert_eq!(list.len(), 1);
    assert_eq!(first.kind, NodeKind::ListRow);
    assert_eq!(
        first.id,
        list[0].id.keyed("row", rows_of(&model)[0].command.clone())
    );
    assert_eq!(
        first.text.as_ref().map(|text| text.id.as_str()),
        Some("ui-command-cycle-layout")
    );
    let controls = node_in(&page, &first.id.child("controls")).expect("the row has its controls");
    let row_children: Vec<&NodeId> = first.children.iter().map(|child| &child.id).collect();
    assert_eq!(
        row_children,
        [&controls.id],
        "nothing in the row but its controls"
    );
    let recorder = &controls.children[0];
    assert_eq!(recorder.id, controls.id.child("recorder"));
    assert_eq!(recorder.kind, NodeKind::ShortcutRecorder);
    assert!(recorder.children.is_empty(), "the recorder is a leaf");
    assert_eq!(controls.children[2].kind, NodeKind::MenuButton);
    assert_eq!(controls.children[2].id, controls.id.child("more"));
    let prompt = recorder
        .text
        .as_ref()
        .expect("the recorder declares its prompt");
    assert_eq!(prompt.id, "ui-shortcuts-recording-prompt");
    assert!(prompt.args.is_empty());
    let name = recorder
        .accessible_name
        .as_ref()
        .expect("the recorder is named");
    assert_eq!(name.id, "ui-shortcut-change-for");
    assert_eq!(
        name.args,
        [("action", TextArg::Text(first.text.clone().unwrap()))]
    );
}

#[test]
fn shortcut_keycaps_use_tight_spacing_and_the_prompt_is_body_text() {
    let page = page_of(&model(), &ShortcutsState::default());
    let recorder = recorder_of(&page, "focus-main");

    assert_eq!(
        recorder.layout.gap,
        Some(tessera_ui::toolkit::names::Spacing::Tight)
    );
    assert_eq!(
        recorder.layout.text,
        Some(tessera_ui::toolkit::names::Text::Body)
    );
    // The caps trail beside the buttons in the wide row and in the narrow one: the measured
    // reference puts them at 121 px of a 388 px line, flush with the buttons.
    assert_eq!(
        recorder.layout.text_align_in(false),
        tessera_ui::toolkit::layout::Align::End
    );
    assert_eq!(
        recorder.layout.text_align_in(true),
        tessera_ui::toolkit::layout::Align::End
    );
}

#[test]
fn a_recorder_shows_the_accelerator_the_model_holds_and_empty_when_the_command_is_off() {
    let mut model = model();
    let accelerator = super_j();
    model
        .shortcuts
        .command_accelerators
        .insert("focus-main".into(), accelerator.clone());
    model
        .shortcuts
        .command_accelerators
        .insert("swap-cw".into(), String::new());
    let page = page_of(&model, &ShortcutsState::default());

    assert_eq!(
        recorder_of(&page, "focus-main").state,
        NodeState::Text(accelerator)
    );
    let disabled = recorder_of(&page, "swap-cw");
    assert_eq!(disabled.state, NodeState::Text(String::new()));
    let localizer = Localizer::with_locale("en");
    assert_eq!(
        disabled.shortcut_empty_text(&localizer),
        localizer.text("ui-shortcut-disabled"),
        "the caption of a disabled shortcut is the word the catalog gives"
    );
}

#[test]
fn a_recorder_follows_the_model_when_the_accelerator_changes() {
    let mut model = model();
    let before = page_of(&model, &ShortcutsState::default());
    let accelerator = alt_m();
    model
        .shortcuts
        .command_accelerators
        .insert("focus-main".into(), accelerator.clone());
    let after = page_of(&model, &ShortcutsState::default());

    assert_ne!(
        recorder_of(&before, "focus-main").state,
        recorder_of(&after, "focus-main").state
    );
    assert_eq!(
        recorder_of(&after, "focus-main").state,
        NodeState::Text(accelerator)
    );
}

#[test]
fn a_recorder_is_enabled_unless_the_session_cannot_back_its_command() {
    let mut model = model();
    let page = page_of(&model, &ShortcutsState::default());
    assert!(recorder_of(&page, "focus-main").enabled);

    model
        .general
        .unavailable
        .insert("shortcuts.focus-main".into(), "reason".into());
    let page = page_of(&model, &ShortcutsState::default());
    assert!(!recorder_of(&page, "focus-main").enabled);
    assert!(recorder_of(&page, "swap-cw").enabled);
}

#[test]
fn a_numbered_command_and_a_layout_selection_carry_their_argument() {
    let model = model();
    let page = page_of(&model, &state_of(ShortcutFilter::All, ""));
    let named = |suffix: &str| {
        rows_in(&page)
            .into_iter()
            .find(|row| row.id.to_string().ends_with(suffix))
            .and_then(|row| row.text.clone())
            .unwrap_or_else(|| panic!("{suffix} has a row"))
    };

    let screen = named("focus-screen-2");
    assert_eq!(screen.id, "ui-command-focus-screen");
    assert_eq!(screen.args, [("number", TextArg::Count(2))]);

    let layout = named("select-tall-layout");
    assert_eq!(layout.id, "ui-command-select-tall-layout");
    assert_eq!(layout.args.len(), 1);
    assert_eq!(layout.args[0].0, "layout");
    assert!(matches!(&layout.args[0].1, TextArg::Text(name) if name.id.starts_with("ui-layout-")));
}

#[test]
fn a_collision_is_no_banner_line() {
    let mut model = model();
    model.shortcuts.registration = ShortcutRegistration::Registered;
    model.shortcuts.collisions.push(collision("focus-main"));
    model
        .shortcuts
        .collision_holders
        .insert("focus-main".into(), Some("Holder".into()));
    let page = page_of(&model, &ShortcutsState::default());

    assert!(child_of_kind(&page, NodeKind::Banner).is_empty());
}

#[test]
fn an_unregistered_shortcut_state_is_reported_without_a_banner() {
    let mut registered = model();
    registered.shortcuts.registration = ShortcutRegistration::Registered;
    let not_registered = model();

    let page = page_of(&registered, &ShortcutsState::default());
    assert!(
        child_of_kind(&page, NodeKind::Banner).is_empty(),
        "a page where every shortcut works says nothing above its list"
    );
    let page = page_of(&not_registered, &ShortcutsState::default());
    let banners = child_of_kind(&page, NodeKind::Banner);
    assert_eq!(banners.len(), 1);
    assert_eq!(
        banners[0].children[0].children[0]
            .text
            .as_ref()
            .map(|text| text.id.as_str()),
        Some("ui-shortcuts-not-registered")
    );
}

#[test]
fn a_disconnected_integration_says_so_in_a_named_banner() {
    let mut disconnected = model();
    disconnected.shortcuts.registration = ShortcutRegistration::Disconnected;

    let page = page_of(&disconnected, &ShortcutsState::default());
    let banners = child_of_kind(&page, NodeKind::Banner);
    assert_eq!(banners.len(), 1);
    assert_eq!(
        banners[0].children[0].children[0]
            .text
            .as_ref()
            .map(|text| text.id.as_str()),
        Some("ui-shortcuts-integration-disconnected")
    );
    assert!(
        banners[0].accessible_name.is_some(),
        "a screen reader names the banner"
    );
}

#[test]
fn the_not_registered_banner_sits_above_the_filter_row_and_leaves_the_list_where_it_was() {
    let mut registered = model();
    registered.shortcuts.registration = ShortcutRegistration::Registered;
    let not_registered = model();
    let list = page_id().child("list");

    let page = page_of(&not_registered, &ShortcutsState::default());
    assert_eq!(
        page.children
            .iter()
            .map(|child| child.kind)
            .take(3)
            .collect::<Vec<_>>(),
        [NodeKind::Group, NodeKind::Banner, NodeKind::Group],
        "the prototype puts the banner under the head and over the filter row"
    );
    let filter = page.children[2].id.clone();

    let gap_under_filter = |model: &PreferencesModel| {
        let frames = frames_of(&tree_of(page_of(model, &ShortcutsState::default())));
        let filter_rect = rect_of(&frames, &filter);
        rect_of(&frames, &list).y - (filter_rect.y + filter_rect.height)
    };
    assert_eq!(
        gap_under_filter(&not_registered),
        gap_under_filter(&registered),
        "the banner adds no space between the filter row and the list"
    );
}

#[test]
fn a_collision_of_a_command_the_page_omits_is_not_a_banner_line() {
    let mut without_areas = model();
    without_areas.shortcuts.registration = ShortcutRegistration::Registered;
    without_areas
        .general
        .unavailable
        .insert("workspaces.assignments".into(), String::new());
    without_areas
        .shortcuts
        .collisions
        .push(collision("throw-space-3"));
    let page = page_of(&without_areas, &ShortcutsState::default());

    assert!(child_of_kind(&page, NodeKind::Banner).is_empty());
}

#[test]
fn the_base_combinations_are_a_closed_fold_that_lists_its_groups_in_its_body() {
    let closed = page_of(&model(), &ShortcutsState::default());
    let bases = closed
        .children
        .iter()
        .find(|child| child.id == page_id().child("bases"))
        .expect("the page has the base combinations");
    assert_eq!(bases.kind, NodeKind::Fold);
    assert_eq!(bases.state, NodeState::Checked(false));
    assert_eq!(
        bases.text.as_ref().map(|text| text.id.as_str()),
        Some("ui-shortcuts-bases-title")
    );
    assert_eq!(
        bases.summary.as_ref().map(|text| text.id.as_str()),
        Some("ui-verbatim")
    );

    let open = page_of(&model(), &bases_open());
    let bases = open
        .children
        .iter()
        .find(|child| child.id == page_id().child("bases"))
        .expect("the page has the base combinations");
    assert_eq!(bases.state, NodeState::Checked(true));
    assert_eq!(
        bases.children[0].children[0]
            .text
            .as_ref()
            .map(|text| text.id.as_str()),
        Some("ui-shortcuts-bases-hint")
    );
    let groups: Vec<_> = bases
        .children
        .iter()
        .filter_map(|node| node.id.key("group").map(str::to_owned))
        .collect();
    assert_eq!(groups, ["1", "2", "3", "4"]);
}

#[test]
fn the_super_key_box_reads_the_modifier_names_of_the_session_terms() {
    let open = bases_open();
    let box_text = |names: ModifierNames| {
        let mut model = model();
        model.general.terms.modifier_names = names;
        let page = page(&content(), &model, &rows_of(&model), &open);
        let node =
            node_in(&page, &base_key_id(&page_id(), 1, "command")).expect("the Super key box");
        let shown = node.text.clone().expect("the box has a text");
        let spoken = node.accessible_name.clone().expect("the box is named");
        (shown, args_of(&spoken))
    };

    // The text the box reads for the Super key, per naming, as one translation table.
    for (names, expected) in [
        (
            ModifierNames::Win,
            TextRef::new(tessera_i18n::ids::UI_KEY_WIN),
        ),
        (
            ModifierNames::Super,
            TextRef::new(tessera_i18n::ids::UI_KEY_SUPER),
        ),
        (ModifierNames::Glyphs, TextRef::verbatim("\u{2318}")),
    ] {
        assert_eq!(box_text(names).0, expected, "{names:?}");
    }
    assert!(box_text(ModifierNames::Win).1.contains("key=[ui-key-win"));
    let (_, spoken) = box_text(ModifierNames::Glyphs);
    assert!(spoken.contains("\u{2318}"), "{spoken}");
}

#[test]
fn a_query_finds_a_command_by_its_readable_combination() {
    let mut model = model();
    model
        .shortcuts
        .command_accelerators
        .insert("focus-cw".to_owned(), control_k());

    for query in ["ctrl+k", "Ctrl + K"] {
        let page = page_of(&model, &state_of(ShortcutFilter::All, query));
        assert!(
            commands_in(&page).iter().any(|id| id.ends_with("focus-cw")),
            "{query:?} finds the command bound to Ctrl + K"
        );
    }
}

#[test]
fn the_stored_shortcut_keeps_tessera_format_while_gtk_is_display_only() {
    use tessera_ui::preferences::chord::{gtk_accelerator_display, parse_accelerator};

    let stored = control_k();
    assert!(
        parse_accelerator(&stored).is_some(),
        "stored keeps Tessera syntax: {stored:?}"
    );
    let displayed = gtk_accelerator_display(&stored).expect("stored has a GTK display form");
    assert_eq!(displayed, stored, "canonical order is already GTK spelling");
    assert_eq!(stored, control_k(), "display conversion never writes back");
    let two = accelerator_of(
        ChordMods {
            control: true,
            alt: true,
            ..ChordMods::default()
        },
        ChordKey::from_char('k').expect("a character key takes a chord"),
    )
    .expect("a character key names itself");
    assert_eq!(
        gtk_accelerator_display("<Alt><Control>k").as_deref(),
        Some(two.as_str()),
        "display normalizes order without touching storage"
    );
    for row in rows_of(&model()) {
        if row.accelerator.is_empty() {
            continue;
        }
        assert!(
            parse_accelerator(&row.accelerator).is_some(),
            "stored row keeps Tessera syntax: {}={:?}",
            row.command,
            row.accelerator
        );
        assert_eq!(
            gtk_accelerator_display(&row.accelerator).as_deref(),
            Some(row.accelerator.as_str()),
            "display derives from storage for {}",
            row.command
        );
    }
}

/// Each row carries exactly one Change button; Disable and Restore default live only in
/// the row's More menu, never as row buttons (1.4).
#[test]
fn each_row_keeps_one_change_button_while_disable_and_restore_live_in_the_menu() {
    fn buttons<'a>(node: &'a TreeNode, out: &mut Vec<&'a TreeNode>) {
        if node.kind == NodeKind::Button {
            out.push(node);
        }
        for child in &node.children {
            buttons(child, out);
        }
    }
    fn menus<'a>(node: &'a TreeNode, out: &mut Vec<&'a TreeNode>) {
        if node.kind == NodeKind::MenuButton {
            out.push(node);
        }
        for child in &node.children {
            menus(child, out);
        }
    }
    let change = tessera_i18n::ids::UI_SHORTCUT_CHANGE.as_str();
    let model = model();
    let page = page_of(&model, &ShortcutsState::default());
    let list = child_of_kind(&page, NodeKind::List)[0];
    assert!(!list.children.is_empty());
    for row in &list.children {
        let mut found = Vec::new();
        buttons(row, &mut found);
        let change_buttons: Vec<_> = found
            .iter()
            .filter(|button| button.text.as_ref().is_some_and(|text| text.id == change))
            .collect();
        assert_eq!(
            change_buttons.len(),
            1,
            "one Change button per row: {}",
            row.id
        );
        assert!(
            !found
                .iter()
                .any(|button| button.id == row.id.child("disable")
                    || button.id == row.id.child("restore")),
            "no Disable/Restore row button: {}",
            row.id
        );
        let mut row_menus = Vec::new();
        menus(row, &mut row_menus);
        assert_eq!(row_menus.len(), 1, "one More menu per row: {}", row.id);
        let keys: Vec<_> = row_menus[0]
            .options
            .iter()
            .map(|option| option.key.as_str())
            .collect();
        assert!(
            keys.contains(&"restore") && keys.contains(&"disable"),
            "Disable and Restore default live in the menu: {}",
            row.id
        );
    }
}

#[test]
fn the_open_base_combinations_rows_span_the_card_and_the_hint_keeps_its_inset() {
    let frames = frames_of(&tree_of(page_of(&model(), &bases_open())));
    let bases = page_id().child("bases");
    let card = rect_of(&frames, &bases);
    let row = rect_of(&frames, &bases.keyed("group", "1"));
    assert_eq!(row.x, card.x, "a combination spans the card edge to edge");
    assert_eq!(
        row.width, card.width,
        "a combination spans the card edge to edge"
    );
    let hint = rect_of(&frames, &bases.child("hint").child("text"));
    assert!(
        hint.x > card.x,
        "the hint is inset from the card edge: card {card:?}, hint {hint:?}"
    );
    // `.pad` above (14px); at the side the hint starts on the edge the combinations' text
    // starts on, so the fold's text stands in one column.
    let hint_row = rect_of(&frames, &bases.child("hint"));
    let uses = rect_of(&frames, &bases.keyed("group", "1").child("description"));
    assert_eq!(
        hint.x, uses.x,
        "the hint starts where a combination's text starts"
    );
    assert_eq!(hint.y - hint_row.y, 14, "pads above: {hint_row:?} {hint:?}");
}

/// "Register again" is there only while the system refuses a shortcut.
#[test]
fn the_page_offers_to_register_again_only_after_a_refusal() {
    let offers = |model: &PreferencesModel| {
        let page = page_of(model, &ShortcutsState::default());
        let id = page.id.child("register-again");
        page.children.iter().any(|node| node.id == id)
    };
    let mut registered = model();
    registered.shortcuts.registration = ShortcutRegistration::Registered;
    assert!(!offers(&registered));
    assert!(!offers(&model()), "nothing was registered, nothing refused");
    registered.shortcuts.collisions = vec![ShortcutCollisionRow {
        command: tessera_ui::preferences::ShortcutAction::ALL[0]
            .action_id()
            .to_owned(),
        accelerator: "<Alt>space".to_owned(),
        owner: "Another program".to_owned(),
    }];
    assert!(offers(&registered));
}
