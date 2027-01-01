// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page and the Shortcuts filter of the preferences window
//! (`qml/PreferencesWindow.qml`, `qml/RulesPagePanel.qml`) loaded for real by the QML engine,
//! offscreen, and driven with real key events (a key press that carries its text):
//!
//! - Rules is its own page: no back button, the panel is the page, one New rule button.
//! - New rule is the native default action in the wide and the compact window.
//! - Typing in the Shortcuts filter keeps the keyboard focus: four `z` keys leave `zzzz` in the
//!   field and the field focused.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, wait_until_still};
use std::rc::Rc;
use tessera_settings::FloatingBundle;
use tessera_ui::SectionId;
use tessera_ui::preferences::{OpenWindows, RulesState, WorkspaceAssignmentRow};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_tables::qt::QtTable;
use tessera_ui_test_support::conformance::{SWEPT_WIDTHS, SessionState, swept_session};

const KEY_Z: i32 = 0x5a;

/// The `Spacing::Related` gap declared by the core, in logical pixels.
const RELATED_GAP: f64 = DesignValues::spacing(Spacing::Related) as f64;

/// The `Spacing::OptionColumn` gap the core declares between the radios of one control.
const OPTION_COLUMN_GAP: f64 = DesignValues::spacing(Spacing::OptionColumn) as f64;

/// Every option is spaced by the related gap from the one above it, and an option is exactly
/// its line, the gap under it and its help: the step is the font's own metrics plus the gaps the
/// core declares, with no padding of the row's own, so no host font is baked into the test.
fn assert_option_step(page: &str, previous: &str, object: &str, open: &OpenWindow) {
    let number = |object: &str, property: &str| open.number(object, property);
    let step = number(object, "y") - number(previous, "y");
    assert!(
        (step - number(previous, "height") - OPTION_COLUMN_GAP).abs() < 0.5,
        "{page} {object}: {step} px of step is not the option's height plus the option-column gap"
    );
    let parts = number(previous, "lineHeight")
        + number(previous, "helpGap")
        + number(previous, "helpHeight");
    assert!(
        (number(previous, "height") - parts).abs() < 0.5,
        "{page} {previous}: height {} px is not its line, the gap and its help ({parts} px)",
        number(previous, "height")
    );
}

/// The blank between a radio option, its help and the next option, on the page of
/// `section`: the page must have radio options, each help sits at most 4 px under its
/// line and the options leave at most the related gap between one and the next.
fn assert_radio_options_are_grouped(open: &OpenWindow, section: SectionId) {
    let page = open.show(section);
    let mut seen = 0;
    for row in 0..open.state.rows_of(page).len() {
        let name = open.item(page, row);
        if open.root.type_of(&name).as_deref() != Some("RadioRow") {
            continue;
        }
        let mut previous: Option<String> = None;
        for option in 0..4 {
            let object = format!("{name}-option-{option}");
            if open.root.text_of(&object, "helpGap").is_none() {
                continue;
            }
            seen += 1;
            let number = |property: &str| open.number(&object, property);
            assert!(
                number("helpGap") <= 4.0,
                "{section:?} {object}: help {} px under its line",
                number("helpGap")
            );
            let blank = number("topPadding") + number("bottomPadding");
            assert!(
                blank <= RELATED_GAP,
                "{section:?} {object}: {blank} px of blank around the option"
            );
            assert!(
                blank == 0.0,
                "{section:?} {object}: {blank} px of own padding"
            );
            if number("helpPixelSize") > 0.0 {
                assert!(
                    number("helpPixelSize") <= number("optionPixelSize"),
                    "{section:?} {object}: help font larger than the option's"
                );
            }
            if let Some(prev) = &previous {
                let gap = number("y") - open.number(prev, "y") - open.number(prev, "height");
                assert!(
                    gap <= RELATED_GAP,
                    "{section:?} {object}: {gap} px under the previous option"
                );
                if number("helpGap") > 0.0 || open.number(prev, "helpGap") > 0.0 {
                    assert_option_step(&format!("{section:?}"), prev, &object, open);
                }
            }
            previous = Some(object);
        }
    }
    assert!(seen > 0, "{section:?} has no radio option to measure");
}

/// The widest compact window, and a narrow one.
fn compact_widths() -> [String; 2] {
    [WindowSpec::PREFERENCES.compact_width(), 430].map(|width| width.to_string())
}

fn set_width(open: &OpenWindow, width: &str) {
    assert!(open.root.set_text("preferences", "fixedWidth", width));
    support::settle();
}

fn with_exception() -> OpenWindow {
    OpenWindow::builder()
        .edit(|model| {
            model.floating.applications = vec![FloatingBundle {
                bundle_id: "org.mozilla.firefox".to_owned(),
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }];
        })
        .open()
}

/// The text of the node whose id ends with `suffix`, out of the data the rules controller
/// hands to QML.
fn node_text(open: &OpenWindow, suffix: &str) -> Option<String> {
    node_field(open, suffix, "text")
}

/// The text in `field` of that node, empty when it holds none.
fn node_field(open: &OpenWindow, suffix: &str, field: &str) -> Option<String> {
    fn walk(node: &serde_json::Value, suffix: &str, field: &str) -> Option<String> {
        if node["id"].as_str().is_some_and(|id| id.ends_with(suffix)) {
            return Some(node[field].as_str().unwrap_or_default().to_owned());
        }
        node["children"]
            .as_array()?
            .iter()
            .find_map(|child| walk(child, suffix, field))
    }
    let data: serde_json::Value =
        serde_json::from_str(&open.text("rules-controller", "data")).expect("the page data");
    walk(&data["tree"], suffix, field).or_else(|| walk(&data["dialog"], suffix, field))
}

/// Every pair of `names` where the second starts above the end of the first.
fn covered(open: &OpenWindow, at: &str, names: &[&str]) -> Vec<String> {
    let rect = |name: &str| {
        open.root
            .item_rect(name)
            .unwrap_or_else(|| panic!("{at}: {name} is in the window"))
    };
    names
        .windows(2)
        .filter_map(|pair| {
            let ([_, top, _, height], below) = (rect(pair[0]), rect(pair[1])[1]);
            let end = top + height;
            (below < end - 1.0).then(|| {
                format!(
                    "{at}: {} starts at {below}, {} ends at {end}",
                    pair[1], pair[0]
                )
            })
        })
        .collect()
}

/// The rows of the two lists whose last button stands outside them, or that leave their list.
fn rows_out_of_their_line(open: &OpenWindow, width: u32) -> Vec<String> {
    let rect = |name: String| {
        open.root
            .item_rect(&name)
            .unwrap_or_else(|| panic!("{name} is drawn"))
    };
    let inside = |part: [f64; 4], whole: [f64; 4]| {
        part[0] + part[2] <= whole[0] + whole[2] + 1.0
            && part[1] + part[3] <= whole[1] + whole[3] + 1.0
    };
    [("areas", 2), ("exceptions", 3)]
        .iter()
        .flat_map(|(list, rows)| (0..*rows).map(move |row| (list, row)))
        .filter_map(|(list, row)| {
            let line = rect(format!("rules-{list}-line-{row}"));
            let button = rect(format!("rules-{list}-remove-{row}"));
            let card = rect(format!("rules-{list}-list"));
            (!inside(button, line) || !inside(line, card)).then(|| {
                format!("at {width}: {list} {row}: button {button:?}, row {line:?}, list {card:?}")
            })
        })
        .collect()
}

crate::support::qt_tests! {
    /// How to change the order is drawn once, with its key caps, and read as one sentence.
    fn the_way_to_order_the_rules_is_said_once() {
        let open = OpenWindow::open();
        open.show(SectionId::Rules);
        assert!(support::until(|| open.root.type_of("rules-areas-hint").is_some()));
        support::settle();
        let caps = [("alt", String::new()), ("up", String::new()), ("down", String::new())];
        let sentence = open.app().localizer().text_with_pairs("ui-rules-order-hint", &caps);
        let start = sentence.split(',').next().expect("the first words of the sentence");
        let dump = open.root.tree_dump().expect("the window's tree");
        // The box of the hint carries its whole text as a property and draws none.
        let drawn: Vec<&str> = dump
            .lines()
            .filter(|line| !line.split('\t').nth(1).unwrap_or_default().contains("Flow"))
            .filter_map(|line| line.split('\t').nth(7))
            .filter(|text| text.contains(start))
            .collect();
        assert_eq!(drawn.len(), 1, "{start:?} is drawn as {drawn:?}");
        let spoken = open.root.accessible_name("rules-areas-hint-more").unwrap_or_default();
        assert!(spoken.contains(start), "a reader hears {spoken:?}");
    }

    /// A long sentence wraps in the narrow window: its words before the key caps are not cut.
    fn the_way_to_order_the_rules_wraps_in_the_narrow_window() {
        let open = OpenWindow::builder().locale("de").open();
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        open.show(SectionId::Rules);
        wait_until_still(open.root);
        let words = "rules-areas-hint-words";
        let (wants, room) = (
            open.number(words, "implicitWidth"),
            open.number("rules-areas-hint", "width"),
        );
        assert!(wants > room, "the words need only {wants} px of {room}: the test proves nothing");
        let width = open.number(words, "width");
        assert!(width <= room, "the words are {width} px wide in a line of {room}");
        assert!(open.number(words, "lineCount") > 1.0);
    }

    /// The one workspace rule says under its words why it cannot move.
    fn the_only_workspace_rule_says_why_it_does_not_move() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.workspace_assignment_rows = vec![WorkspaceAssignmentRow {
                    id: "org.x".to_owned(),
                    window_titles: Vec::new(),
                    destination: tessera_core::rules::RuleDestination::named(tessera_core::model::WorkspaceId::new(0)),
                    enabled: true,
                }];
            })
            .open();
        open.show(SectionId::Rules);
        let line = "rules-areas-only-0";
        assert_eq!(open.root.text_of(line, "visible").as_deref(), Some("true"));
        assert_eq!(open.text(line, "text"), open.state.text("ui-rules-only-rule"));
    }

    /// The core knows nothing of the open editor nor of the line that says what the last input
    /// did: the page tells it their room. A row of a list holds its buttons.
    fn no_part_of_the_rules_page_covers_the_next_one() {
        let mut wrong = Vec::new();
        for width in SWEPT_WIDTHS {
            let (model, windows) = swept_session(SessionState::Populated, tessera_ui::Platform::Linux);
            let open = OpenWindow::builder()
                .locale("en")
                .model(model)
                .windows(OpenWindows::Listed(windows))
                .open();
            assert!(open.root.set_text("preferences", "fixedWidth", &width.to_string()));
            open.show(SectionId::Rules);
            let mut at_rest = |found: &dyn Fn() -> Vec<String>| {
                wait_until_still(open.root);
                wrong.extend(found());
            };
            at_rest(&|| rows_out_of_their_line(&open, width));
            at_rest(&|| covered(&open, &format!("at {width}"), &["rules-tester", "rules-areas", "rules-exceptions", "rules-others"]));

            open.click("rules-new", "the page offers a new rule");
            let at = format!("editor at {width}");
            at_rest(&|| covered(&open, &at, &["rules-tester", "rules-editor", "rules-areas"]));
            at_rest(&|| covered(&open, &at, &["rules-save", "rules-areas"]));
            assert!(open.root.emit("rules-editor", "rejected"), "Escape closes the editor");
            support::settle();

            open.click("rules-exceptions-remove-0", "a rule can be removed");
            assert_eq!(open.text("rules-announcement", "visible"), "true");
            at_rest(&|| covered(&open, &format!("removed at {width}"), &["rules-announcement", "rules-tester"]));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The pointer of the probe reaches the button as the user's does: it reads the pointer over it,
    /// then the button held down.
    fn the_new_rule_button_reads_the_pointer_and_the_press() {
        let open = OpenWindow::open();
        open.show(SectionId::Rules);
        let reads = |flag: &str| open.text("rules-new", flag);
        // The offscreen platform has no theme to turn hover on.
        assert!(open.root.set_text("rules-new", "hoverEnabled", "true"));
        assert_eq!((reads("hovered"), reads("down")), ("false".into(), "false".into()));
        assert!(open.root.point_at("rules-new", false));
        support::settle();
        assert_eq!((reads("hovered"), reads("down")), ("true".into(), "false".into()));
        assert!(open.root.point_at("rules-new", true));
        support::settle();
        assert_eq!((reads("hovered"), reads("down")), ("true".into(), "true".into()));
        assert!(!open.root.point_at("no-such-item", false));
    }

    /// Typing in the Shortcuts filter, one real key at a time: the text grows and the field
    /// keeps the focus (the model reset a character causes must not take it away).
    fn typing_in_the_shortcuts_filter_keeps_the_focus() {
        let open = OpenWindow::open();
        open.show(SectionId::Shortcuts);
        assert!(open.root.emit("shortcuts-filter", "forceActiveFocus"));
        support::settle();
        assert_eq!(open.text("shortcuts-filter", "activeFocus"), "true");
        let mut typed = String::new();
        for _ in 0..4 {
            typed.push('z');
            assert!(
                open.root.press_key("", KEY_Z, 0, "z"),
                "the key was refused"
            );
            support::settle();
            assert_eq!(
                open.text("shortcuts-filter", "text"),
                typed,
                "the filter lost a typed character"
            );
            assert_eq!(
                open.text("shortcuts-filter", "activeFocus"),
                "true",
                "the focus left the filter after {typed:?}"
            );
        }
    }

    /// Rules is its own page, and New rule is its one primary button in both widths.
    fn the_rules_page_has_no_back_button_and_new_rule_is_the_primary_action() {
        let open = OpenWindow::open();
        open.show(SectionId::Rules);
        assert_ne!(
            open.root.text_of("panel-back", "visible").as_deref(),
            Some("true")
        );
        for width in compact_widths() {
            set_width(&open, &width);
            assert_eq!(
                open.root
                    .count_buttons("", &open.state.text("ui-rules-new")),
                1,
                "width {width}"
            );
            assert_eq!(open.text("rules-new", "visible"), "true", "width {width}");
            assert_eq!(
                open.text("rules-new", "primary"),
                "true",
                "width {width}"
            );
        }
    }

    /// The rows of the Rules page scroll inside the host that sits below the page header and
    /// clips them: scrolled content cannot be drawn over the title, the description or the rule.
    fn the_scrolled_rules_content_does_not_sit_under_the_page_header() {
        let open = with_exception();
        open.show(SectionId::Rules);
        for width in compact_widths() {
            set_width(&open, &width);
            let host_top = open.number("panel-host", "y");
            let header_bottom = open.number("page-header-rule", "y")
                + open.number("page-header-rule", "height");
            assert!(
                host_top >= header_bottom - 0.5,
                "width {width}: the rows start at {host_top} px, over the header that ends at {header_bottom} px"
            );
            assert_eq!(
                open.text("page", "clip"),
                "true",
                "width {width}: the rows scroll in a host that does not clip them"
            );
        }
    }

    /// The radio buttons of Application keep their help right under them; the
    /// Rules page's own radios (the default for the windows no rule names) declare their help
    /// as the note under the option.
    fn the_radio_help_sits_under_its_option_on_rules_and_application() {
        let open = with_exception();
        assert_radio_options_are_grouped(&open, SectionId::Application);
        open.show(SectionId::Rules);
        assert!(
            node_text(&open, "/others/card/mode/option:tile/hint").is_some(),
            "the help of the option is under it"
        );
        assert_option_step("Rules", "rules-mode-tile", "rules-mode-float", &open);
        let checked = open.text("rules-mode-tile", "indicatorColor");
        assert_eq!(
            checked,
            open.text("rules-mode-tile", "accentColor"),
            "the checked radio wears the accent"
        );
        assert_ne!(
            open.text("rules-mode-float", "indicatorColor"),
            checked,
            "the unchecked radio does not"
        );
    }

    /// The title of "Unmatched windows" stands over its options, and the note under them, at the
    /// spaces the core declares; the padding of the row closes it.
    fn the_unmatched_windows_row_keeps_the_declared_spaces() {
        let open = with_exception();
        open.show(SectionId::Rules);
        let space = |suffix: &str, field: &str| {
            let name = node_field(&open, suffix, field).expect("the core declares the space");
            let found = Spacing::ALL.iter().find(|item| format!("{item:?}").to_lowercase() == name);
            f64::from(DesignValues::spacing(*found.expect("a name of the core")))
        };
        let gap = space("/others/card/mode", "gap");
        let lead = space("/others/card/mode/default-note", "lead");
        for width in ["1120", "430"] {
            set_width(&open, width);
            let rect = |name: &str| {
                open.root.item_rect(name).unwrap_or_else(|| panic!("{width} px: {name} is not drawn"))
            };
            let [_, top, _, height] = rect("settings-row-rules-mode");
            let [_, title, _, title_height] = rect("rules-mode-title");
            let [_, first, ..] = rect("rules-mode-tile");
            let [_, last, _, last_height] = rect("rules-mode-float");
            let [_, note, _, note_height] = rect("rules-default-note");
            for (what, seen, asked) in [
                ("above the options", first - title - title_height, gap),
                ("above the note", note - last - last_height, lead),
                ("under the note", top + height - note - note_height, 10.0),
            ] {
                assert!((seen - asked).abs() < 1.0, "{width} px: {seen} px {what}, not {asked}");
            }
        }
        for property in ["color", "font.pointSize", "lineHeight"] {
            assert_eq!(open.text("rules-default-note", property), open.text("rules-small-windows-help", property));
        }
        // The line of an option with a help is as high as its text; the whole option is the target.
        let line = open.number("rules-mode-tile", "lineHeight");
        let least = f64::from(QtTable::REFERENCE.metric(Measure::MinTarget));
        assert!(line < least, "the line of the option is {line} px high");
        assert!(open.number("rules-mode-tile", "height") >= least);
    }

    /// What the exceptions read under the default is said once: by the radio row, not again
    /// under the list of exceptions.
    fn the_no_coverage_text_is_said_once() {
        let open = with_exception();
        open.show(SectionId::Rules);
        let rules = {
            let (model, _) = open.state.areas_snapshot();
            RulesState::new(
                model,
                open.state.localizer(),
                Rc::new(|| OpenWindows::Unsupported),
                None,
            )
        };
        let flips = rules.default_flips_text(true);
        let said = {
            fn collect(node: &serde_json::Value, texts: &mut Vec<String>) {
                if let Some(text) = node["text"].as_str() {
                    texts.push(text.to_owned());
                }
                for child in node["children"].as_array().into_iter().flatten() {
                    collect(child, texts);
                }
            }
            let data: serde_json::Value =
                serde_json::from_str(&open.text("rules-controller", "data")).expect("the page data");
            let mut all = Vec::new();
            collect(&data["tree"], &mut all);
            all.into_iter().filter(|text| *text == flips).count()
        };
        assert_eq!(said, 1, "the page says {flips:?} once");
    }

    /// One " · " between the application and its condition; a rule with no condition says
    /// "All windows of" the application and needs none.
    fn a_rule_row_has_one_separator() {
        let titled = OpenWindow::builder()
            .edit(|model| {
                model.floating.applications = vec![FloatingBundle {
                    bundle_id: "org.mozilla.firefox".to_owned(),
                    window_titles: vec![tessera_core::rules::literal_title_pattern("Docs")],
                    enabled: true,
                    open_in_main: false,
                    sticky: false,
                    open_fullscreen: false,
                    float_placement: None,
                }];
            })
            .open();
        titled.show(SectionId::Rules);
        let condition = titled.text("rules-exceptions-text-0", "text");
        assert_eq!(
            condition.matches('·').count(),
            1,
            "the row names its condition after one separator: {condition:?}"
        );
        let open = with_exception();
        open.show(SectionId::Rules);
        let all = open.text("rules-exceptions-text-0", "text");
        assert_eq!(
            all.matches('·').count(),
            1,
            "a rule for all windows has one separator: {all:?}"
        );
    }
}
