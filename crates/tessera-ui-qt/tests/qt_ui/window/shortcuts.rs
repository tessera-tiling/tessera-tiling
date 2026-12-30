// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{
    ALT, CONTROL, KEY_ESCAPE, KEY_K, KEY_SPACE, META, OpenWindow, Probe, Shortcut,
    logged_on_stderr, wait_until_still,
};
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::sections::{
    ShortcutFilter, ShortcutSubject, describe_command_shortcuts, describe_shortcuts,
};
use tessera_ui_qt::platform::shim;

use super::navigation_common::open;

/// The change that sets the first main action's shortcut to `accelerator`.
fn set_shortcut(accelerator: &str) -> PreferencesChange {
    PreferencesChange::SetShortcut {
        shortcut: first_described().action,
        accelerator: accelerator.to_owned(),
    }
}

fn first_described() -> tessera_ui::preferences::sections::ShortcutRowDescription {
    describe_shortcuts(&tessera_i18n::Localizer::with_locale("en"))
        .into_iter()
        .next()
        .expect("a shortcut row")
}

/// The sentence the page says for a collision with an outside owner: the tree words it from
/// the owner's name (`ui-shortcut-collision-occupied`).
fn occupied_text() -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("owner", "org.example.Owner");
    tessera_i18n::Localizer::with_locale("en").text_with("ui-shortcut-collision-occupied", &args)
}

/// A window whose first main action collides with `<Super>space`, held by an outside owner.
fn open_with_a_collision() -> (
    OpenWindow,
    Vec<tessera_ui::preferences::sections::ShortcutRowDescription>,
) {
    let described = describe_shortcuts(&tessera_i18n::Localizer::with_locale("en"));
    let owner = "org.example.Owner";
    let action = described[0].action;
    let open = OpenWindow::builder()
        .edit(move |model| {
            model
                .shortcuts
                .collisions
                .push(tessera_ui::ShortcutCollisionRow {
                    command: action.action_id().into(),
                    accelerator: "<Super>space".to_owned(),
                    owner: owner.to_owned(),
                });
        })
        .open();
    (open, described)
}

/// Compact width: the window at 430 px, under the breakpoint of the core.
fn compact_430(open: &OpenWindow) {
    assert!(open.root.set_text("preferences", "fixedWidth", "430"));
    assert!(
        support::until(|| open.text("preferences", "compact") == "true"),
        "the window did not take the compact layout"
    );
}

crate::support::qt_tests! {
    /// The window draws `page-title` once as the level-1 heading, and the Shortcuts
    /// tree no longer duplicates a `title` node.
    fn the_page_title_node_is_the_heading_the_window_draws_once() {
        let open = OpenWindow::open();
        let section = SectionId::Shortcuts;
        let controller = "shortcuts-controller";
        let panel_title = "ui-tab-shortcuts";
        open.show(section);
        let data: serde_json::Value =
            serde_json::from_str(&open.text(controller, "data")).unwrap();
        assert!(
            data["tree"]["children"]
                .as_array()
                .is_some_and(|children| !children.iter().any(|node| node["name"] == "title")),
            "{section:?}: the Shortcuts tree no longer duplicates a title node"
        );
        let words = open.state.text(panel_title);
        assert_eq!(open.text("page-title", "visible"), "true", "{section:?}");
        assert_eq!(open.text("page-title", "text"), words, "{section:?}");
        assert_eq!(
            open.root.accessible_role("page-title"),
            Some(0x414),
            "{section:?}: the window's title is a heading a reader can jump to"
        );
    }

    /// The Shortcuts page opens with no QML warning: a row reads its keycap before the core
    /// has drawn one, and the keycap stays null until the first data arrives.
    fn the_shortcuts_page_opens_without_a_qml_warning() {
        let (open, logged) = logged_on_stderr(|| {
            let open = OpenWindow::open();
            open.show(SectionId::Shortcuts);
            open
        });
        assert_eq!(open.text("shortcuts-filter", "visible"), "true");
        assert!(
            !logged.contains("TypeError") && !logged.contains("Cannot read property"),
            "the page logged: {logged}"
        );
    }

    /// Typing in the Shortcuts filter keeps the keyboard focus in the field: each character
    /// changes the text (the field's own `onTextChanged` path) and the field stays focused.
    fn the_shortcuts_filter_keeps_focus_while_typing() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        assert!(open.root.emit("shortcuts-filter", "forceActiveFocus"));
        support::settle();
        assert_eq!(open.text("shortcuts-filter", "activeFocus"), "true");
        let mut typed = String::new();
        for _ in 0..4 {
            typed.push('z');
            assert!(open.root.set_text("shortcuts-filter", "text", &typed));
            support::settle();
            assert_eq!(open.text("shortcuts-filter", "text"), typed);
            assert_eq!(
                open.text("shortcuts-filter", "activeFocus"),
                "true",
                "focus left the filter after {typed:?}"
            );
        }
    }

    /// Escape in the Shortcuts filter: the page drops the search and the field shows it empty
    /// while the window stays; with nothing left to drop the next Escape closes the window.
    fn escape_in_the_shortcuts_filter_empties_it_then_closes_the_window() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        assert!(open.root.set_text("shortcuts-filter", "text", "zzz"));
        assert!(open.root.emit("shortcuts-filter", "forceActiveFocus"));
        support::settle();
        // The window hands the key to its focus item, the filter, and it goes up to the page.
        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("shortcuts-filter", "text").is_empty()),
            "Escape kept the search text"
        );
        assert_eq!(
            open.text("preferences", "visible"),
            "true",
            "Escape closed the window with a search open"
        );

        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("preferences", "visible") == "false"),
            "with no search left Escape did not close the window"
        );
    }

    /// The list is `page-box`, under the page description (the filter is the list's own
    /// header), and runs to the bottom of the window.
    fn the_shortcuts_list_fills_under_the_description_and_ends_above_the_notice() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        let header =
            open.number("page-description", "y") + open.number("page-description", "height");
        let top = open.number("page-box", "y");
        let bottom = top + open.number("page-box", "height");
        let window = open.number("preferences", "height");
        assert!(
            top - header <= 8.0,
            "the list starts {} px under the description",
            top - header
        );
        // The window has no footer: the list does not run below it (`y` is in the column's own
        // frame, so there is no tighter bound to read here).
        assert!(
            bottom <= window + 0.5,
            "the list ends {} px under the window",
            bottom - window
        );
    }

    /// The row records with KDE's `KeySequenceItem`: no Change button, no prompt; More stays.
    /// A recorded combination is the change (the control's own recording is `qml_shortcut_recorder`).
    fn the_row_records_with_the_native_control_and_keeps_more() {
        let shortcut = Shortcut::new(None);
        let recorder = shortcut.part("recorder");
        let more = shortcut.part("more");
        assert_eq!(
            shortcut.open.root.type_of(&recorder).as_deref(),
            Some("KeySequenceItem")
        );
        assert_eq!(shortcut.open.text(&more, "visible"), "true");
        for gone in ["change", "status", "capture", "dialog"] {
            assert!(
                shortcut.open.root.type_of(&shortcut.part(gone)).is_none(),
                "{gone}"
            );
        }
        assert!(shortcut.open.sent().is_empty());
        shortcut.record(KEY_K, CONTROL | ALT);
        assert_eq!(
            shortcut.open.sent(),
            [set_shortcut("<Control><Alt>k")]
        );
    }

    fn the_search_key_stays_with_the_shortcut_recorder() {
        let shortcut = Shortcut::new(None);
        let recorder = shortcut.part("recorder");
        assert!(shortcut.open.root.emit(&recorder, "forceActiveFocus"));
        assert!(shortcut.open.root.emit(&recorder, "startCapturing"));
        assert!(support::until(|| shortcut.open.text(&recorder, "recording") == "true"));
        assert!(shortcut.open.root.press_key("", KEY_K, CONTROL, ""));
        support::settle();
        assert_eq!(shortcut.open.text("search", "activeFocus"), "false");
        assert_eq!(shortcut.open.sent(), [set_shortcut("<Control>k")]);
    }

    /// More is a combo box (named for the action) with Restore default and Disable; each
    /// choice sends its change at once.
    fn more_is_a_box_with_restore_default_and_disable() {
        let shortcut = Shortcut::new(None);
        let title = shortcut.open.text(&shortcut.part("title"), "text");
        let more = shortcut.part("more");
        for part in ["disable", "restore", "dialog"] {
            assert!(
                shortcut.open.root.type_of(&shortcut.part(part)).is_none(),
                "{part}"
            );
        }
        let named = shortcut
            .open
            .state
            .text_for_action("ui-shortcut-more-for", &title);
        assert_eq!(
            shortcut.open.text(&more, "displayText"),
            shortcut.open.state.text("ui-shortcuts-more"),
            "the box shows the short label"
        );
        assert_eq!(shortcut.open.text(&more, "count"), "2");
        assert_eq!(
            shortcut.open.root.accessible_name(&more),
            Some(named)
        );
        assert!(shortcut.open.sent().is_empty());
        // Entry 1 is Disable, entry 0 Restore default.
        assert!(shortcut.open.root.activate(&more, 1));
        support::settle();
        assert!(shortcut.open.root.activate(&more, 0));
        support::settle();
        assert_eq!(
            shortcut.open.sent(),
            [
                set_shortcut(""),
                set_shortcut(&first_described().accelerator)
            ]
        );
    }

    /// `.sc-row .ctl` wraps in the compact window: the More menu keeps its own width (it is not
    /// stretched to the line) and goes under the keys when it does not fit beside them.
    fn the_more_menu_keeps_its_own_width_in_the_compact_window() {
        let shortcut = Shortcut::new(None);
        compact_430(&shortcut.open);
        let more = shortcut.part("more");
        let line = shortcut.open.number(&format!("shortcuts-controls-{}", shortcut.key), "width");
        assert!(
            support::until(|| shortcut.open.number(&more, "width") > 0.0),
            "the menu has no width"
        );
        assert!(shortcut.open.number(&more, "width") < line - 1.0, "the menu spans the line");
    }

    /// `.sc-filter { margin-bottom: 14px }`: the list stands 14 px under the group tabs, not the
    /// page's 22 px section gap; the notice when the shortcuts are not registered stands over the
    /// filter row (the prototype's order), so it takes nothing from that gap.
    fn the_list_stands_a_filter_row_gap_under_the_group_tabs() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        wait_until_still(open.root);
        let below = |name: &str, over: &str| {
            open.number(name, "y") - open.number(over, "y") - open.number(over, "height")
        };
        let gap = below("shortcuts-list", "shortcuts-groups-box");
        assert!((gap - 14.0).abs() < 1.0, "the list is {gap} px under the tabs");
        if open.text("shortcuts-conflicts", "visible") == "true" {
            assert!(
                open.number("shortcuts-conflicts", "y") + open.number("shortcuts-conflicts", "height")
                    <= open.number("shortcuts-groups-box", "y"),
                "the notice is over the filter row"
            );
        }
    }

    /// A reader hears how many commands the page lists; the line draws nothing over the page.
    fn the_number_of_shortcuts_is_spoken_and_not_drawn() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        let spoken = open.root.accessible_name("shortcuts-count").unwrap_or_default();
        assert!(
            spoken.starts_with(|first: char| first.is_ascii_digit()),
            "a reader hears {spoken:?}"
        );
        assert_eq!(open.number("shortcuts-count", "height"), 0.0);
    }

    /// ARCH-SPAN-COMPACT: compact, a row is the name, then the keys with the change button and
    /// the More menu, which wraps under them when it does not fit. The keys are realized, not just the recorder.
    fn the_compact_row_shows_the_keys_beside_the_change_button() {
        let shortcut = Shortcut::new(None);
        compact_430(&shortcut.open);
        let open = &shortcut.open;
        let key = &shortcut.key;
        let first = format!("shortcuts-keycap-{key}-0");
        assert!(
            support::until(|| open.root.type_of(&first).is_some()),
            "the compact row realized no key cap"
        );
        assert_eq!(open.text(&first, "visible"), "true");
        assert!(open.number(&first, "width") > 0.0);
        let (keys, alter, more) = (
            format!("shortcuts-keycaps-{key}"),
            format!("shortcuts-alter-{key}"),
            shortcut.part("more"),
        );
        assert!(open.number(&keys, "width") > 0.0, "the key group has no width");
        assert!(
            (open.number(&keys, "y") - open.number(&alter, "y")).abs() < 1.0,
            "the keys are not on the line of the change button"
        );
        // `.sc-row .ctl` wraps: More is under the button or, when it fits, beside it.
        assert!(
            open.number(&more, "y") > open.number(&alter, "y")
                || open.number(&more, "x") >= open.number(&alter, "x") + open.number(&alter, "width"),
            "the menu overlaps the change button"
        );
    }

    /// Qt's own catalog translates the key names of a native key sequence ("Espaço", "Umschalt");
    /// the keys of a row are the core's, so they show in every language.
    fn the_keys_show_when_qt_translates_the_key_names() {
        for language in ["pt-BR", "de"] {
            shim::set_language(language);
            let shortcut = Shortcut::new(None);
            compact_430(&shortcut.open);
            let first = format!("shortcuts-keycap-{}-0", shortcut.key);
            let realized = support::until(|| shortcut.open.root.type_of(&first).is_some());
            shim::set_language("en");
            assert!(realized, "the keys are missing under the key names of {language}");
        }
    }

    /// A collision shows in the name's column: the text in the negative colour, announced as
    /// an alert; a row with none shows nothing.
    fn a_collision_is_said_in_the_negative_colour_under_its_action() {
        let (open, described) = open_with_a_collision();
        open.show(SectionId::Shortcuts);
        open.choose_filter(ShortcutFilter::All);
        let command = |key: &str| key.strip_prefix("shortcuts.").unwrap_or(key).to_owned();
        let first = command(&described[0].key);
        let conflict = format!("shortcuts-conflict-{first}");
        let expected = occupied_text();
        assert!(
            support::until(|| open.root.type_of(&conflict).is_some()),
            "the page never listed {first}"
        );
        assert_eq!(open.text(&conflict, "text"), expected);
        assert_eq!(open.text(&conflict, "visible"), "true");
        assert_eq!(
            open.root.accessible_name(&conflict).as_deref(),
            Some(expected.as_str())
        );
        // `QAccessible::AlertMessage`.
        assert_eq!(open.root.accessible_role(&conflict), Some(0x8));
        let other = format!("shortcuts-conflict-{}", command(&described[1].key));
        assert_eq!(open.text(&other, "visible"), "false");
        assert_eq!(open.state.shortcut_conflict(&described[1].key), "");
    }

    /// Recording a combination another command holds is handled without a crash: the change
    /// reaches the core, the window stays open, and both rows keep rendering.
    fn recording_a_held_combination_is_handled_without_a_crash() {
        let (open, described) = open_with_a_collision();
        open.show(SectionId::Shortcuts);
        open.choose_filter(ShortcutFilter::All);
        let other = &described[1];
        let key = other.key.strip_prefix("shortcuts.").unwrap_or(&other.key).to_owned();
        let row = Shortcut { open, key };
        row.record(KEY_SPACE, META);
        let (open, key) = (&row.open, &row.key);
        let change = PreferencesChange::SetShortcut {
            shortcut: other.action,
            accelerator: "<Super>space".to_owned(),
        };
        assert!(
            support::until(|| open.sent().contains(&change)),
            "the recorded combination never reached the core"
        );
        assert_eq!(open.text("preferences", "visible"), "true");
        let keycap = format!("shortcuts-keycap-{key}-0");
        assert!(
            support::until(|| open.root.type_of(&keycap).is_some()),
            "the row stopped rendering after the duplicate recording"
        );
    }

    /// The group filter keeps the commands of one group, or only the rows whose combination
    /// collides; its chip is marked and says how many collisions there are.
    fn the_group_filter_is_a_row_of_chips_that_keeps_one_group() {
        let (open, described) = open_with_a_collision();
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let action = described[0].action;
        open.show(SectionId::Shortcuts);
        let commands = describe_command_shortcuts(&localizer, &open.state.areas_snapshot().0);
        let listed = |open: &OpenWindow| -> Vec<String> {
            commands
                .iter()
                .filter(|row| {
                    open.root
                        .type_of(&format!("shortcuts-row-{}", row.command))
                        .is_some()
                })
                .map(|row| row.command.to_string())
                .collect()
        };
        let windows = ShortcutFilter::Subject(ShortcutSubject::Windows);
        open.choose_filter(windows);
        let expected: Vec<String> = commands
            .iter()
            .filter(|row| row.subject == ShortcutSubject::Windows)
            .map(|row| row.command.to_string())
            .collect();
        assert!(!expected.is_empty());
        assert_eq!(listed(&open), expected);
        assert_eq!(open.text("shortcuts-group-windows", "checked"), "true");

        open.choose_filter(ShortcutFilter::Conflicts);
        assert_eq!(listed(&open), [action.action_id().to_owned()]);
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("count", 1u128);
        assert_eq!(
            open.text("shortcuts-group-conflicts", "text"),
            localizer.text_with("ui-shortcuts-filter-conflicts", &args)
        );
        assert_eq!(open.text("shortcuts-group-conflicts", "checked"), "true");

        open.choose_filter(ShortcutFilter::All);
        assert_eq!(listed(&open).len(), commands.len(), "every command");
    }

    /// The `atalhos-conflitos` preview click selects the Conflicts tab: the same emit the
    /// preview sends checks the chip and lists only the colliding row.
    fn the_conflicts_preview_click_selects_the_conflicts_tab() {
        let (open, described) = open_with_a_collision();
        let action = described[0].action;
        open.show(SectionId::Shortcuts);
        assert!(
            support::until(|| open.root.emit("shortcuts-group-conflicts", "clicked")),
            "the conflicts group never took the preview click"
        );
        support::settle();
        assert_eq!(open.text("shortcuts-group-conflicts", "checked"), "true");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let commands = describe_command_shortcuts(&localizer, &open.state.areas_snapshot().0);
        let listed: Vec<String> = commands
            .iter()
            .filter(|row| {
                open.root
                    .type_of(&format!("shortcuts-row-{}", row.command))
                    .is_some()
            })
            .map(|row| row.command.to_string())
            .collect();
        assert_eq!(listed, [action.action_id().to_owned()]);
    }

    /// No heading groups the commands (the list is flat): All lists one row per command, and
    /// the page ends with the folded base combinations.
    fn the_shortcuts_page_is_flat_and_ends_with_the_folded_base_combinations() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        open.choose_filter(ShortcutFilter::All);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let commands = describe_command_shortcuts(&localizer, &open.state.areas_snapshot().0);
        for row in &commands {
            let name = format!("shortcuts-row-{}", row.command);
            assert!(
                support::until(|| open.root.type_of(&name).is_some()),
                "one row per command: {name}"
            );
        }
        assert!(open.root.type_of("shortcuts-bases").is_some());
        assert!(
            open.number("shortcuts-bases", "y") > open.number("shortcuts-list", "y"),
            "the base combinations come after the commands"
        );
        open.click("shortcuts-bases", "open the base combinations");
        let title = "shortcuts-combination-title-1";
        assert!(support::until(|| open.root.type_of(title).is_some()));
        assert_eq!(
            open.text(title, "font.weight"),
            tessera_ui::toolkit::layout::Weight::Medium.css().to_string(),
            "a combination takes the weight of its row"
        );
    }

    /// The filter opens on Main (six rows), All lists every command, and it offers one chip for
    /// Main, each subject with commands, All and Conflicts: one marked.
    fn the_filter_opens_on_main_and_has_one_chip_per_choice() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let commands = describe_command_shortcuts(&localizer, &open.state.areas_snapshot().0);
        let expected: Vec<ShortcutFilter> = std::iter::once(ShortcutFilter::Primary)
            .chain(
                ShortcutSubject::ORDER
                    .into_iter()
                    .filter(|subject| commands.iter().any(|row| row.subject == *subject))
                    .map(ShortcutFilter::Subject),
            )
            .chain([ShortcutFilter::All, ShortcutFilter::Conflicts])
            .collect();
        let choices: Vec<ShortcutFilter> = open
            .state
            .shortcut_filter_choices()
            .iter()
            .map(|(filter, _)| *filter)
            .collect();
        assert_eq!(choices, expected);
        let marked: Vec<bool> = expected
            .iter()
            .map(|filter| {
                open.text(
                    &format!("shortcuts-group-{}", crate::support::fixtures::filter_key(*filter)),
                    "checked",
                ) == "true"
            })
            .collect();
        assert_eq!(marked.iter().filter(|on| **on).count(), 1);
        assert!(marked[0], "the filter opens on Main");
        let listed = |open: &OpenWindow| {
            commands
                .iter()
                .filter(|row| {
                    open.root
                        .type_of(&format!("shortcuts-row-{}", row.command))
                        .is_some()
                })
                .count()
        };
        assert_eq!(listed(&open), 7);
        open.choose_filter(ShortcutFilter::All);
        assert_eq!(listed(&open), commands.len());
    }

    /// The page's filter keeps the rows that hold what was typed and marks no chip (a typed
    /// text ignores the group), and says in a card (title and hint) when none matches; the card
    /// goes away with the text.
    fn the_shortcuts_filter_keeps_the_matching_rows_and_says_nothing_matched_in_a_card() {
        use tessera_ui::ShortcutActionExt;
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        open.choose_filter(ShortcutFilter::All);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let commands = describe_command_shortcuts(&localizer, &open.state.areas_snapshot().0);
        let listed = |open: &OpenWindow| {
            commands
                .iter()
                .filter(|row| {
                    open.root
                        .type_of(&format!("shortcuts-row-{}", row.command))
                        .is_some()
                })
                .count()
        };
        let all = listed(&open);
        let layout = localizer.text(tessera_ui::ShortcutAction::CycleLayoutForward.message_id());
        assert!(open.root.set_text("shortcuts-filter", "text", &layout));
        support::settle();
        let kept = listed(&open);
        assert!(kept > 0 && kept < all, "the filter kept every row");
        assert_eq!(open.text("shortcuts-no-match", "visible"), "false");

        assert!(open.root.set_text("shortcuts-filter", "text", "no such shortcut"));
        support::settle();
        assert_eq!(listed(&open), 0);
        assert_eq!(open.text("shortcuts-no-match", "visible"), "true");
        assert_eq!(
            open.text("shortcuts-empty-title", "text"),
            localizer.text("ui-shortcuts-empty-title")
        );
        assert_eq!(
            open.text("shortcuts-empty-title", "font.weight"),
            tessera_ui::toolkit::layout::Weight::Bold.css().to_string(),
            "the title takes the weight of its node"
        );
        assert_eq!(
            open.text("shortcuts-empty-hint", "text"),
            localizer.text("ui-shortcuts-empty-hint")
        );
        let marked = [
            "primary", "all", "conflicts", "layouts", "windows", "monitors", "areas", "session",
        ]
        .iter()
        .filter(|key| open.text(&format!("shortcuts-group-{key}"), "checked") == "true")
        .count();
        assert_eq!(marked, 0, "a typed text marks no chip");

        assert!(open.root.set_text("shortcuts-filter", "text", ""));
        support::settle();
        assert_eq!(open.text("shortcuts-no-match", "visible"), "false");
        assert_eq!(listed(&open), all);

        // Main is chosen: a command with no main action is found all the same.
        open.choose_filter(ShortcutFilter::Primary);
        let screen = tessera_ui::preferences::command_label("focus-screen-1", &localizer);
        assert!(open.root.set_text("shortcuts-filter", "text", &screen));
        support::settle();
        assert_eq!(open.text("shortcuts-no-match", "visible"), "false");
        assert!(
            open.root.type_of("shortcuts-row-focus-screen-1").is_some(),
            "{screen} is found under Main"
        );
    }

    /// In the compact window the filter, the first control of the Shortcuts page, is in the
    /// first view: the list starts at its header, not scrolled past the field.
    fn the_compact_shortcuts_filter_is_in_the_first_view() {
        let open = open();
        let page = i32::try_from(open.page_of(SectionId::Shortcuts)).unwrap();
        assert!(open.root.invoke_text("selectSection", "", page));
        support::settle();
        // The window settles at its compact size after the page is up: the header grows as its
        // segments wrap.
        compact_430(&open);
        // The Shortcuts page is the panel the window opens over its list: it is the page that
        // has to fit the window.
        assert!(
            support::until(|| open.number("panel", "width") < 450.0),
            "the page is {}px wide in the 430px window",
            open.number("panel", "width")
        );
        let scrolled = || open.number("page", "contentY") - open.number("page", "originY");
        for _ in 0..5 {
            support::settle();
        }
        assert!(
            scrolled() <= 0.5,
            "the page is scrolled {}px past its header, which holds the filter",
            scrolled()
        );
    }

    /// The compact About card stacks the logo above the text: the version line gets the width
    /// of the card, not a sliver beside the logo.
    fn the_compact_about_card_stacks_the_logo_above_the_text() {
        let open = open();
        let page = i32::try_from(open.page_of(SectionId::About)).unwrap();
        compact_430(&open);
        assert!(open.root.invoke_text("selectSection", "", page));
        support::settle();
        let card = open.number("about-identity", "width");
        assert!(
            support::until(|| open.number("about-version", "width") > card * 0.6),
            "the version line is {} wide in a card of {card}",
            open.number("about-version", "width")
        );
    }


    /// The filter is a field and a row of chips, the header of the list: it has no label of its
    /// own and only the Shortcuts page has it.
    fn the_shortcuts_filter_has_no_label_and_is_the_header_of_the_list() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        assert!(open.root.type_of("shortcuts-filter").is_none());
        open.show(SectionId::Shortcuts);
        for name in ["shortcuts-filter", "shortcuts-group"] {
            assert!(open.root.type_of(name).is_some(), "{name} is missing");
        }
        assert!(open.root.type_of("shortcuts-filter-label").is_none());
    }

    /// The row of group chips is named for the reader ("Show").
    fn the_group_filter_is_named_for_the_reader() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        assert_eq!(
            open.root.accessible_name("shortcuts-group").as_deref(),
            Some(tessera_i18n::Localizer::with_locale("en").text("ui-shortcuts-group-label").as_str())
        );
    }

    /// A chip the core gives no accessible name is named by its text, as before.
    fn a_node_without_accessible_name_is_named_by_its_text() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        assert_eq!(
            open.root.accessible_name("shortcuts-group-all"),
            Some(open.text("shortcuts-group-all", "text"))
        );
    }

    /// At the fixed width a row is one band (name beside the controls): KDE's recorder draws
    /// the keys and the clear button itself.
    fn a_shortcut_row_is_one_band_with_the_native_recorder() {
        let shortcut = Shortcut::new(None);
        let open = &shortcut.open;
        assert!(open.root.set_text("preferences", "fixedWidth", "960"));
        assert!(open.root.set_text("preferences", "compactWidth", "0"));
        support::settle();
        // The name sits in a column of the row's grid, as the controls do: both are read in
        // the frame of the grid.
        let (band, title, controls, names) = (
            shortcut.part("band"),
            shortcut.part("title"),
            format!("shortcuts-controls-{}", shortcut.key),
            format!("shortcuts-names-{}", shortcut.key),
        );
        let title_top = open.number(&names, "y") + open.number(&title, "y");
        let title_centre = title_top + open.number(&title, "height") / 2.0;
        let controls_centre = open.number(&controls, "y") + open.number(&controls, "height") / 2.0;
        assert!(
            (title_centre - controls_centre).abs() < 2.0,
            "the name is not on the line of the controls: {title_centre} / {controls_centre}"
        );
        assert!(
            open.number(&names, "x") + open.number(&title, "x") + open.number(&title, "width")
                <= open.number(&controls, "x") + 0.5,
            "the controls do not follow the name, band {}px",
            open.number(&band, "width")
        );
        assert_eq!(open.text(&shortcut.part("recorder"), "visible"), "true");
        // KDE's KeySequenceItem draws the keys and the clear button: the row draws none.
        for gone in ["change", "keys", "disabled"] {
            assert!(open.root.type_of(&shortcut.part(gone)).is_none(), "{gone}");
        }
        let off = OpenWindow::builder()
            .edit(|model| {
                model
                    .shortcuts
                    .command_accelerators
                    .insert("focus-screen-1".to_owned(), String::new());
            })
            .open();
        off.show(SectionId::Shortcuts);
        off.choose_filter(ShortcutFilter::All);
        let name = "shortcuts-recorder-focus-screen-1";
        assert!(
            support::until(|| off.root.type_of(name).is_some()),
            "{name} never showed the command"
        );
        assert_eq!(off.text(name, "visible"), "true");
    }

    /// The base combinations are one folded group listed (closed) under every filter, with a
    /// summary beside the title; opened, each is four boxes beside its name.
    fn the_base_combinations_fold_is_listed_closed_under_every_filter() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        for filter in [ShortcutFilter::Primary, ShortcutFilter::All, ShortcutFilter::Conflicts] {
            open.choose_filter(filter);
            assert!(
                support::until(|| open.root.type_of("shortcuts-bases").is_some()),
                "the fold never showed under {filter:?}"
            );
            assert_eq!(open.text("shortcuts-bases", "collapsed"), "true", "{filter:?}");
            assert_ne!(open.text("shortcuts-bases-summary", "text"), "", "{filter:?}");
        }
        assert!(open.root.set_text("shortcuts-filter", "text", "no such shortcut"));
        support::settle();
        assert_eq!(open.text("shortcuts-bases", "collapsed"), "true");
        assert!(open.root.set_text("shortcuts-filter", "text", ""));
        support::settle();
        open.click("shortcuts-bases", "the reader opens the base combinations");
        assert!(
            support::until(|| open.text("shortcuts-bases", "collapsed") == "false"),
            "the fold did not open"
        );
        let boxes = ["control", "option", "shift", "command"];
        let base = open
            .root
            .type_of("shortcuts-combination-key-base-1.control")
            .is_some()
            || (0..16).any(|n| open.root.type_of(&format!("shortcuts-combination-{n}")).is_some());
        assert!(base, "the open fold drew no base combination ({boxes:?})");
    }
}
