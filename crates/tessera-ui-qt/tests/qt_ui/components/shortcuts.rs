// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts page `tessera_ui` declares, drawn by `qml/ShortcutsPanel.qml`: the filters, the
//! search, one row per command with its recorder and its "More" menu, and the base
//! combinations. The tests read the tree the `ShortcutsController` hands to QML and drive the
//! controls that carry it.

use crate::support;
use crate::support::colour::{MUTED_TEXT_RATIO, read_contrast};
use crate::support::fixtures::{
    ALT, CONTROL, KEY_K, KEY_SPACE, OpenWindow, PinnedScheme, Probe, Shortcut, keep_both_schemes,
};
use tessera_ui::preferences::sections::{
    ShortcutFilter, describe_command_shortcuts, shortcut_change,
};

crate::support::qt_tests! {
    /// The filter tabs share one line at 960 px, and the Conflicts tab carries its count.
    fn the_filter_tabs_stand_on_one_line_with_the_conflict_count() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model = OpenWindow::open().state.areas_snapshot().0;
        let described = describe_command_shortcuts(&localizer, &model);
        let command = described[0].command.to_string();
        model.shortcuts.collisions.push(tessera_ui::ShortcutCollisionRow {
            command: command.clone(),
            accelerator: "<Super>space".to_owned(),
            owner: "org.example.Owner".to_owned(),
        });
        let conflict_count = describe_command_shortcuts(&localizer, &model)
            .iter()
            .filter(|row| row.conflict.is_some())
            .count();
        let expected_label = ShortcutFilter::Conflicts.caption(&localizer, conflict_count);
        let open = OpenWindow::builder()
            .edit(move |model| {
                model.shortcuts.collisions.push(tessera_ui::ShortcutCollisionRow {
                    command: command.clone(),
                    accelerator: "<Super>space".to_owned(),
                    owner: "org.example.Owner".to_owned(),
                })
            })
            .open();
        open.show(tessera_ui::SectionId::Shortcuts);
        assert!(open.root.set_text("preferences", "fixedWidth", "960"));
        support::settle();
        let data: serde_json::Value =
            serde_json::from_str(&open.text("shortcuts-controller", "data")).unwrap();
        let mut keys = Vec::new();
        let mut stack = vec![data["tree"].clone()];
        while let Some(node) = stack.pop() {
            if node["id"].as_str().is_some_and(|id| id.ends_with("/filters")) {
                keys = node["children"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|chip| chip["key"].as_str().unwrap().to_owned())
                    .collect();
            }
            stack.extend(node["children"].as_array().cloned().unwrap_or_default());
        }
        assert!(keys.contains(&"conflicts".to_owned()), "{keys:?}");
        let y = |key: &str| open.text(&format!("shortcuts-group-{key}"), "y");
        support::until(|| keys.iter().all(|key| y(key) == y(&keys[0])));
        for key in &keys {
            assert_eq!(y(key), y(&keys[0]), "tab {key} is on another line");
        }
        let label = open.text("shortcuts-group-conflicts", "text");
        assert_eq!(label, expected_label);
    }

    /// The panel says what the page heard through the reader, and Change of the row it names takes
    /// the focus: Space there records again, and the Space that ends a recording does not.
    fn the_panel_says_what_it_heard_and_moves_the_focus_to_change() {
        let row = Shortcut::new(None);
        assert_eq!(
            row.open.root.text_of("shortcuts-announcement", "visible").as_deref(),
            Some("false"),
            "nothing is said before an input"
        );
        row.record(KEY_K, CONTROL | ALT);
        let data: serde_json::Value =
            serde_json::from_str(&row.open.text("shortcuts-controller", "data")).unwrap();
        let said = data["heard"]["text"].as_str().unwrap_or_default().to_owned();
        assert!(!said.is_empty(), "the page heard something");
        assert!(
            support::until(|| row.open.text("shortcuts-announcement", "text") == said),
            "the panel never said {said:?}: {}",
            row.open.text("shortcuts-announcement", "text")
        );
        assert_eq!(row.open.text("shortcuts-announcement", "visible"), "true");
        assert_eq!(
            row.open.root.accessible_role("shortcuts-announcement"),
            Some(0x17),
            "the line is a status bar for a reader"
        );
        assert!(
            support::until(|| row.text("shortcuts-alter", "activeFocus") == "true"),
            "the focus never went to Change of the row"
        );
        let space = |modifiers| {
            row.open.root.press_key("", KEY_SPACE, modifiers, " ");
            row.open.root.release_key(KEY_SPACE, modifiers);
            support::settle();
        };
        space(0);
        assert_eq!(row.text("recorder", "recording"), "true", "Space does not record again");
        space(CONTROL | ALT);
        assert_eq!(row.text("recorder", "recording"), "false", "the release records again");
        assert_eq!(row.text("shortcuts-alter", "activeFocus"), "true");
    }

    /// The search field's title stands beside the field while it holds letters: the tree's
    /// words name the field for everyone, not only as the placeholder that goes when the
    /// reader types (the same rule as the rule editor's fields).
    fn the_search_field_keeps_its_title_beside_it() {
        let shortcut = Shortcut::new(None);
        // The node's text, as the controller hands it to QML.
        let data: serde_json::Value =
            serde_json::from_str(&shortcut.open.text("shortcuts-controller", "data")).unwrap();
        let mut title = String::new();
        let mut stack = vec![data["tree"].clone()];
        while let Some(node) = stack.pop() {
            if node["id"].as_str().is_some_and(|id| id.ends_with("/search")) {
                title = node["text"].as_str().unwrap_or_default().to_owned();
            }
            for child in node["children"].as_array().cloned().unwrap_or_default() {
                stack.push(child);
            }
        }
        assert!(!title.is_empty(), "the search node says what it is");
        let label = "shortcuts-filter-title";
        for (scheme, dark) in [("light", false), ("dark", true)] {
            let _theme = PinnedScheme::new(dark);
            assert_eq!(
                shortcut.open.text("preferences", "dark"),
                dark.to_string(),
                "{scheme}: the window follows the theme"
            );
            assert_eq!(shortcut.open.text(label, "text"), title, "{scheme}");
            assert_eq!(shortcut.open.text(label, "enabled"), "true", "{scheme}");
            assert_eq!(shortcut.open.text(label, "visible"), "true", "{scheme}");
            let (foreground, background) = (
                shortcut.open.text(label, "color"),
                shortcut.open.text("shortcuts-filter-background", "color"),
            );
            let ratio = read_contrast(&foreground, &background, [if dark { 30.0 } else { 252.0 }; 3]);
            assert!(
                ratio >= MUTED_TEXT_RATIO,
                "{scheme}: {label} {foreground} over {background} is {ratio:.2}:1, under {MUTED_TEXT_RATIO}:1"
            );
        }

        // The reader types: the title stays, and it is not the placeholder.
        assert!(shortcut.open.root.set_text("shortcuts-filter", "text", "mo"));
        assert!(support::until(|| {
            shortcut.open.text("shortcuts-filter", "text") == "mo"
                && shortcut.open.text(label, "visible") == "true"
                && shortcut.open.text(label, "text") == title
                && shortcut.open.text("shortcuts-filter", "placeholderText").is_empty()
        }));
        assert_eq!(shortcut.open.text(label, "visible"), "true");
        assert_eq!(shortcut.open.text(label, "text"), title);
        assert_eq!(
            shortcut.open.text("shortcuts-filter", "placeholderText"),
            "",
            "the title is drawn, not only a placeholder"
        );
        assert_eq!(shortcut.open.text("shortcuts-filter", "text"), "mo");
    }

    /// The recorder is one group: More shares its line while it fits and goes under it when it
    /// does not (the narrow row).
    fn the_more_button_goes_under_the_keys_when_the_row_is_narrow() {
        let shortcut = Shortcut::new(None);
        assert!(shortcut.open.root.set_text("preferences", "fixedWidth", "960"));
        assert!(shortcut.open.root.set_text("preferences", "compactWidth", "0"));
        support::settle();
        let number = |part: &str, property: &str| -> f64 {
            shortcut
                .open
                .text(&shortcut.part(part), property)
                .parse()
                .unwrap()
        };
        assert_eq!(
            number("more", "y"),
            number("recorder", "y"),
            "More is on the line of the keys in the wide row"
        );
        // The narrow row: a window so narrow that the row, about 200 px, cannot hold the keys
        // and the menu on one line.
        assert!(shortcut.open.root.set_text("preferences", "fixedWidth", "240"));
        assert!(shortcut.open.root.set_text("preferences", "compactWidth", "680"));
        support::settle();
        assert!(
            support::until(
                || number("more", "y") >= number("recorder", "y") + number("recorder", "height")
            ),
            "More did not go under the keys"
        );
    }

    /// A four-key combination in the compact window: More does not overlap the recorder.
    fn the_more_button_goes_under_a_four_key_shortcut_in_the_compact_window() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model
                    .shortcuts
                    .command_accelerators
                    .insert("focus-main".into(), "<Control><Alt><Shift>k".into());
            })
            .open();
        open.show(tessera_ui::SectionId::Shortcuts);
        open.choose_filter(ShortcutFilter::All);
        let shortcut = Shortcut {
            open,
            key: "focus-main".into(),
        };
        assert!(
            support::until(|| shortcut.open.root.type_of("shortcuts-keycap-focus-main-3").is_some()),
            "the row never drew its four keys"
        );
        assert!(shortcut.open.root.set_text("preferences", "compactWidth", "2000"));
        support::settle();
        let number = |part: &str, property: &str| -> f64 {
            shortcut
                .open
                .text(&shortcut.part(part), property)
                .parse()
                .unwrap()
        };
        assert!(
            number("more", "y") >= number("recorder", "y")
                && number("more", "y") + number("more", "height") <= number("band", "y") + number("band", "height") + number("more", "height"),
            "More does not overlap the recorder"
        );
    }

    /// The box shows the catalog's short "More…" and a reader hears the sentence naming the
    /// row's action ("More options for …"); Qt adds no text of its own.
    fn the_more_button_is_named_by_the_catalog_and_qt_adds_no_ellipsis() {
        let shortcut = Shortcut::new(None);
        let title = shortcut.text("title", "text");
        let named = shortcut
            .open
            .state
            .text_for_action("ui-shortcut-more-for", &title);
        let short = shortcut.open.state.text("ui-shortcuts-more");
        let text = shortcut.text("more", "displayText");
        assert_eq!(text, short, "the box shows the catalog's short label");
        assert_eq!(
            text.matches('…').count(),
            short.matches('…').count(),
            "Qt adds no ellipsis: {text}"
        );
        assert_eq!(
            shortcut.open.root.accessible_name(&shortcut.part("more")),
            Some(named),
            "a reader hears the sentence naming the action"
        );
    }

    fn the_shortcut_combination_is_named_by_the_catalog() {
        let shortcut = Shortcut::new(None);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let described = describe_command_shortcuts(&localizer, &shortcut.open.state.areas_snapshot().0);
        let row = described
            .iter()
            .find(|row| row.command == shortcut.key)
            .expect("the row the test records into");
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("action", row.label.clone());
        assert_eq!(
            shortcut
                .open
                .root
                .accessible_name(&shortcut.part("recorder")),
            Some(localizer.text_with("ui-shortcut-change-for", &args)),
            "the recorder is named by the catalog"
        );
    }

    /// The picture of the margins is drawn by the window from the node the core declares: the
    /// screen, the three windows and the panel bar.
    fn the_spacing_picture_is_drawn_by_the_window() {
        let open = OpenWindow::builder()
            .model(super::common::floating_model(&[]))
            .open();
        open.show(tessera_ui::SectionId::Spacing);
        assert!(
            open.root.type_of("appearance-spacing-canvas").is_some(),
            "the picture has its screen"
        );
        for index in 0..3 {
            assert!(
                open.root
                    .type_of(&format!("appearance-spacing-window-{index}"))
                    .is_some(),
                "the picture has its window {index}"
            );
        }
    }

    /// Two commands with one combination: each row says so under its name, beside what another
    /// program holds, and the button of the row clears the other command.
    fn an_internal_collision_is_drawn_with_the_button_that_clears_the_other_command() {
        const COMBINATION: &str = "<Super>space";
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let model = OpenWindow::open().state.areas_snapshot().0;
        let commands: Vec<String> = describe_command_shortcuts(&localizer, &model)
            .iter()
            .map(|row| row.command.to_string())
            .take(3)
            .collect();
        let (kept, other, alone) = (&commands[0], &commands[1], &commands[2]);
        let (first, second) = (kept.clone(), other.clone());
        let cleared = other.clone();
        let open = OpenWindow::builder()
            .edit(move |model| {
                let accelerators = &mut model.shortcuts.command_accelerators;
                accelerators.insert(first.clone(), COMBINATION.to_owned());
                accelerators.insert(second, COMBINATION.to_owned());
                model.shortcuts.collisions.push(tessera_ui::ShortcutCollisionRow {
                    command: first,
                    accelerator: COMBINATION.to_owned(),
                    owner: "org.example.Owner".to_owned(),
                });
            })
            .follow(move |model, _| {
                model
                    .shortcuts
                    .command_accelerators
                    .insert(cleared.clone(), String::new());
            })
            .open();
        open.show(tessera_ui::SectionId::Shortcuts);
        open.choose_filter(ShortcutFilter::All);
        for command in [kept, other] {
            let line = format!("shortcuts-duplicate-{command}");
            assert_eq!(open.text(&line, "visible"), "true", "{line}");
            assert_eq!(
                open.text(&line, "text"),
                localizer.text("ui-shortcut-collision-duplicate")
            );
            let button = format!("shortcuts-swap-{command}");
            assert_eq!(open.text(&button, "visible"), "true", "{button}");
            assert_eq!(open.text(&button, "text"), localizer.text("ui-shortcut-swap"));
        }
        assert_eq!(
            open.text(&format!("shortcuts-duplicate-{alone}"), "visible"),
            "false",
            "a combination of one command is no duplicate"
        );
        assert_eq!(
            open.text(&format!("shortcuts-conflict-{kept}"), "visible"),
            "true",
            "the line of the other program stays"
        );
        keep_both_schemes(open.root, "shortcuts-duplicate");

        open.click(&format!("shortcuts-swap-{kept}"), "clear the other command");
        assert_eq!(open.sent(), [shortcut_change(other, String::new())]);
        for command in [kept, other] {
            assert!(
                support::until(
                    || open.text(&format!("shortcuts-duplicate-{command}"), "visible") == "false"
                ),
                "{command}: the line stays after the answer"
            );
        }
    }

    fn recording_another_command_sends_set_command_shortcut() {
        let shortcut = Shortcut::on(None, Some("swap-screen-cw"));
        shortcut.record(KEY_K, CONTROL | ALT);
        assert_eq!(
            shortcut.open.sent(),
            [shortcut_change("swap-screen-cw", "<Control><Alt>k".to_owned())],
            "the change names the command the row records"
        );
    }

    /// A refusal is the window's to say: the core's failure band names the control and the
    /// session's reason; it is not a toast.
    fn a_refusal_is_said_in_the_failure_band_of_the_window() {
        let shortcut = Shortcut::on(Some("that one is taken"), Some("swap-screen-cw"));
        shortcut.record(KEY_K, CONTROL | ALT);
        assert!(
            support::until(|| shortcut
                .open
                .text("feedback", "text")
                .contains("that one is taken")),
            "the refusal is said: {}",
            shortcut.open.text("feedback", "text")
        );
    }
}
