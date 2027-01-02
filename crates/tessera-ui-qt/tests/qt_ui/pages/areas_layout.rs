// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{PinnedScheme, Probe, QmlProbe, logged_on_stderr, wait_until_still};
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_qt::platform::shim::Root;

use super::areas_common::{
    PANEL_URL, click, data, find, follow, letters, lines, listed, model, on_monitors, open,
    open_at, open_in, placed, plain, select, windows,
};

/// Areas with two monitors that can take a window.
fn two_monitors_model() -> PreferencesModel {
    let mut model = model();
    model.monitor_move_targets = vec![(7, "Left".into()), (9, "Right".into())];
    model.monitor_sizes.insert(7, (2560, 1440));
    model.monitor_sizes.insert(9, (1920, 1080));
    model
}

fn one_monitor_model() -> PreferencesModel {
    let mut model = model();
    model.monitor_move_targets = vec![(7, "Left".into())];
    model
}

/// The window's picture, kept as evidence when `TESSERA_QML_SCREENSHOT_DIR` is set.
/// The top of `name` in the window: the heading and the switches it titles stand in different
/// parents (the switches in their form list), so their own `y` are not comparable.
fn window_top(root: Root, name: &str) -> f64 {
    root.item_rect(name)
        .unwrap_or_else(|| panic!("{name} is in the window"))[1]
}

fn keep_screenshot(root: Root, name: &str) {
    if let Some(dir) = support::fixtures::kept_screenshot_dir() {
        let path = dir.join(name);
        assert!(root.grab_png(&path), "the window renders to {path:?}");
    }
}

/// The page in a 600 px window that is not compact. The probe's directory lives as long as the
/// returned probe, which the test keeps while the page is open.
fn wide() -> (QmlProbe, Root) {
    let probe = QmlProbe::write_file(
        "AreasCreateRule.qml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/qml/AreasCreateRule.qml"
        )),
    );
    let (root, _) = open_at(&probe.url, model, windows(), &[]);
    (probe, root)
}

/// The page beside the sidebar of the Preferences window at its default width, where the
/// "here" mark cut the first card's title.
fn beside_sidebar() -> (QmlProbe, Root) {
    fn named() -> PreferencesModel {
        let mut named = model();
        for (row, name) in named.workspace_layout_rows.iter_mut().zip(1..) {
            row.name = format!("Área de trabalho {name}");
        }
        named
    }
    let window_width = WindowSpec::PREFERENCES.width();
    let wrapper = format!(
        r#"
import QtQuick
import app.tesseratiling.tessera

Window {{
objectName: "wrapper"
width: {window_width}
height: 816
visible: true

AreasPanel {{
    anchors.fill: parent
    anchors.leftMargin: Translation.values.measureSidebarWidth
}}
}}
"#
    );
    let probe = QmlProbe::write_file("AreasBesideSidebar.qml", &wrapper);
    let (root, _) = open_at(&probe.url, named, windows(), &[]);
    (probe, root)
}

/// The compact page probe, at the core's narrowest width.
fn compact_probe() -> QmlProbe {
    let width = WindowSpec::PREFERENCES.narrow_width().to_string();
    let qml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/qml/AreasCompact.qml"
    ))
    .replace("@NARROW_WIDTH@", &width);
    QmlProbe::write_file("AreasCompact.qml", &qml)
}

/// The page in a compact window at the core's narrowest width.
fn compact() -> (QmlProbe, Root) {
    let probe = compact_probe();
    let (root, _) = open_at(&probe.url, model, windows(), &[]);
    (probe, root)
}

/// The whole window on the Areas page at 960 px, in pt-BR: three cards on one
/// line, each with its letters, the mark on the first.
fn wide_960_window() -> (crate::support::fixtures::OpenWindow, Vec<String>) {
    let window = crate::support::fixtures::OpenWindow::builder()
        .locale("pt-BR")
        .model(model())
        .windows(windows())
        .open();
    window.show(tessera_ui::SectionId::Session);
    assert!(window.root.set_text("preferences", "fixedWidth", "960"));
    crate::support::settle();
    (
        window,
        vec![
            "areas-card-0".into(),
            "areas-card-1".into(),
            "areas-card-2".into(),
        ],
    )
}

crate::support::qt_tests! {
    fn the_area_cards_are_three_on_one_line_at_960() {
        let (window, cards) = wide_960_window();
        let root = window.root;
        for card in &cards {
            assert_eq!(root.number(card, "y"), root.number(&cards[0], "y"), "{card} is on another line");
            assert!(root.number(card, "width") >= 170.0, "{card} is narrow");
        }
        assert_eq!(root.text("areas-card-here-0", "visible"), "true");
    }
    /// A name that does not fit beside the "you are here" mark ends in an ellipsis on its line, and
    /// the card speaks it whole.
    fn a_long_area_name_stays_on_one_line_beside_the_mark() {
        let mut model = model();
        model.workspace_layout_rows[0].name = "Área de trabalho 1".into();
        let window = crate::support::fixtures::OpenWindow::builder()
            .locale("pt-BR")
            .model(model)
            .windows(windows())
            .open();
        window.show(tessera_ui::SectionId::Session);
        assert!(window.root.set_text("preferences", "fixedWidth", "960"));
        crate::support::settle();
        let root = window.root;
        let (name, mark) = ("areas-card-name-0", "areas-card-here-0");
        assert_eq!(root.text(mark, "visible"), "true");
        assert!(
            root.number(mark, "x") >= root.number(name, "x") + root.number(name, "width"),
            "the mark overlaps the name"
        );
        assert_eq!(root.text(name, "lineCount"), "1");
        let spoken = root.accessible_name("areas-card-0").expect("the card is accessible");
        assert!(plain(&spoken).contains("Área de trabalho 1"), "{spoken}");
    }

    fn the_board_columns_are_the_count_the_core_gives_for_the_window_width() {
        use tessera_ui::preferences::pages::areas::board_layout;
        use tessera_ui::toolkit::layout::Size;
        let (window, cards) = wide_960_window();
        let root = window.root;
        let mut seen = Vec::new();
        for width in ["960", "420", "1400"] {
            assert!(root.set_text("preferences", "fixedWidth", width));
            crate::support::settle();
            let size = Size { width: root.number("preferences", "width") as u32, height: 0 };
            let core = board_layout(WindowSpec::PREFERENCES.viewport(size), cards.len()).columns;
            assert_eq!(root.number("areas-board", "columns") as usize, core, "at {width}");
            seen.push(core);
        }
        assert!(seen.iter().max() > seen.iter().min(), "the widths must cross a count: {seen:?}");
    }

    fn two_monitors_offer_one_topology_selector_and_one_hides_it() {
        let (root, _) = open_at(PANEL_URL, two_monitors_model, on_monitors(), &[]);
        assert_eq!(root.text("areas-monitor-selector", "visible"), "true");
        let topology = find(root, "/monitor-scope").expect("the monitor topology");
        assert_eq!(topology["monitorTopology"]["minimumNodeWidth"], 72.0);
        let monitors = topology["monitorTopology"]["monitors"].as_array().unwrap();
        assert_eq!(monitors.len(), 2);
        assert_eq!(monitors[0]["id"], 7);
        assert_eq!(monitors[0]["active"], true);
        assert_eq!(root.text("areas-monitor-scope", "text"), "Workspaces on Left");
        assert_eq!(root.text("areas-monitor-resolution", "text"), "2560 × 1440");
        for (id, checked) in [(7, "true"), (9, "false")] {
            let node = format!("areas-monitor-node-{id}");
            assert_eq!(root.text(&node, "checked"), checked);
            assert!(root.number(&node, "width") >= 72.0);
        }
        assert!(root.type_of("areas-monitor-7").is_none(), "duplicate monitor tab remains");
        assert_eq!(listed(root), vec![1]);
        assert_eq!(letters(root, "0", "tiled"), ["F"]);

        click(root, "areas-monitor-node-9");
        assert_eq!(root.text("areas-monitor-node-9", "checked"), "true");
        assert_eq!(root.text("areas-monitor-node-7", "checked"), "false");
        assert_eq!(listed(root), vec![2]);
        assert_eq!(letters(root, "0", "tiled"), ["M"]);

        // A press on the monitor that is shown leaves its mark.
        assert!(root.emit("areas-monitor-node-9", "toggle"));
        click(root, "areas-monitor-node-9");
        assert_eq!(root.text("areas-monitor-node-9", "checked"), "true");
        assert_eq!(listed(root), vec![2]);

        let (root, _) = open_at(PANEL_URL, one_monitor_model, on_monitors(), &[]);
        assert_eq!(root.text("areas-monitor-selector", "visible"), "false");
        assert_eq!(listed(root), vec![1, 2]);
    }

    fn the_chosen_card_is_checked_not_filled() {
        let (_probe, root) = wide();
        assert_eq!(root.text("areas-card-0", "checked"), "true");
        assert_eq!(root.text("areas-card-1", "checked"), "false");
        assert_eq!(root.text("areas-card-0", "highlighted"), "false");
        assert_eq!(
            root.number("areas-card-0", "y"),
            root.number("areas-card-1", "y"),
            "the cards share the page width, one line"
        );
        keep_screenshot(root, "areas-600.png");
    }

    fn choosing_a_card_names_it_in_the_list_heading() {
        let (root, _) = open(windows(), &[]);
        click(root, "areas-card-1");
        assert!(plain(&root.text("areas-heading", "text")).contains("Workspace 2"));
    }

    fn the_card_counts_share_one_line() {
        let (root, _) = open(windows(), &[]);
        assert_eq!(lines(root, "0").len(), 1);
    }

    fn the_filter_sits_beside_the_list_heading() {
        let (_probe, root) = wide();
        let heading = root.number("areas-heading", "y");
        let field = root.number("areas-search", "y");
        assert!(
            (heading - field).abs() <= root.number("areas-search", "height"),
            "the title is at {heading}px and the filter at {field}px"
        );
        assert!(root.number("areas-search", "x") > root.number("areas-heading", "x"));
        assert_eq!(
            root.text("areas-search", "placeholderText"),
            Localizer::with_locale("en").text("ui-areas-search-placeholder")
        );
        assert_eq!(
            root.accessible_name("areas-search").as_deref(),
            Some(Localizer::with_locale("en").text("ui-areas-search").as_str())
        );
    }

    fn a_row_shows_its_label_and_the_state_beside_it() {
        let (root, _) = open(windows(), &[]);
        let label = plain(
            find(root, "/windows/row:1").unwrap()["accessibleName"]
                .as_str()
                .unwrap(),
        );
        assert_eq!(
            root.accessible_name("areas-window-1").map(|name| plain(&name)),
            Some(label)
        );
        assert!(root.number("areas-state-1", "x") > root.number("areas-window-app-1", "x"));
    }

    fn the_window_state_is_a_pill_beside_the_name() {
        let (_probe, root) = wide();
        assert_eq!(root.text("areas-state-1", "text"), "Arranged");
        assert_eq!(root.text("areas-mark-pane-1", "text"), "Main pane");
        // The list shows the windows of the chosen card: the floating one is on the second.
        click(root, "areas-card-1");
        assert_eq!(root.text("areas-state-3", "text"), "Floating");
    }

    fn the_rule_button_names_its_application() {
        let ((root, _), logged) = logged_on_stderr(|| open(windows(), &[]));
        assert!(root.text("areas-rule-1", "icon.source").starts_with("image://tessera-symbol/"));
        assert_eq!(
            root.accessible_name("areas-rule-1").as_deref().map(plain),
            Some("Create rule for Firefox".to_owned())
        );
        assert!(
            !(logged.contains("Binding loop detected") && logged.contains("AreaRow.qml")),
            "AreaRow.qml logged a binding loop: {logged}"
        );
    }

    fn the_follow_help_sits_beside_its_switch_in_the_wide_window() {
        let (_probe, root) = wide();
        let row = follow(ControlId::FollowThrown);
        // Form row: the help to the right of the switch, on the switch's line.
        assert!(
            root.number(&format!("{row}-description"), "x") > root.number(&format!("{row}-switch"), "x"),
            "the help follows the switch"
        );
    }

    fn the_follow_switch_sits_under_its_label() {
        let (_probe, root) = wide();
        assert_eq!(
            root.text("areas-on-move-heading-title", "text"),
            Localizer::with_locale("en").text("ui-section-areas-on-move")
        );
        assert!(
            window_top(root, &follow(ControlId::FollowThrown)) > window_top(root, "areas-on-move-heading"),
            "the switch follows its title"
        );
        assert_eq!(
            root.text(&follow(ControlId::FollowThrown), "description"),
            Localizer::with_locale("en").text("ui-tooltip-follow-space-thrown-windows")
        );
    }

    fn a_selected_row_is_drawn_whole() {
        let (root, _) = open(windows(), &[]);
        let plain_row = root.text("areas-row-bg-1", "color");
        select(root, 1);
        assert_ne!(root.text("areas-row-bg-1", "color"), plain_row);
        assert_eq!(root.text("areas-row-bg-2", "color"), plain_row);
    }

    fn the_selection_bar_is_one_line_before_the_follow_switch() {
        let (root, _) = open(windows(), &[]);
        select(root, 1);
        select(root, 2);
        assert_eq!(root.text("areas-clear", "flat"), "true");
        assert!(root.number("areas-selection-bar", "y") < root.number("areas-on-move", "y"));
        let bar = root.number("areas-selection-bar", "height");
        assert!(
            bar < 4.0 * root.number("areas-clear", "height"),
            "the bar is {bar}px high: its controls are not on one line"
        );
        assert_eq!(
            root.accessible_name("areas-bar-move").as_deref(),
            Some(
                Localizer::with_locale("en")
                    .text("ui-areas-move-selected-to")
                    .as_str()
            )
        );
        // Nothing is chosen in it: a reader hears its name alone.
        assert_eq!(root.accessible_description("areas-bar-move").unwrap_or_default(), "");
    }

    fn an_empty_list_is_centred_with_its_hint() {
        let (root, _) = open(windows(), &[]);
        click(root, "areas-card-2");
        let centre = "AlignHCenter";
        assert_eq!(
            root.text("areas-empty-text", "horizontalAlignment"),
            centre
        );
        assert_eq!(
            root.text("areas-empty-hint", "horizontalAlignment"),
            centre
        );
    }
    /// The heading of the list and the title of an empty area take the weight of their nodes.
    fn the_titles_draw_the_weight_of_their_nodes() {
        let (root, _) = open(windows(), &[]);
        click(root, "areas-card-2");
        for object in ["areas-heading", "areas-empty-text"] {
            let id = root.text(object, "nodeId");
            let node = find(root, &id).unwrap_or_else(|| panic!("no node {id}"));
            assert_eq!(root.text(object, "font.weight"), node["weight"].to_string(), "{object}");
        }
    }

    fn the_empty_hint_reads_at_aa_contrast_in_both_schemes() {
        let (window, _) = wide_960_window();
        let root = window.root;
        click(root, "areas-card-2");
        assert_eq!(root.text("areas-empty-hint", "visible"), "true");
        assert!(!root.text("areas-empty-hint", "text").trim().is_empty(), "empty hint must carry text");
        for (scheme, dark) in [("light", false), ("dark", true)] {
            let _theme = PinnedScheme::new(dark);
            assert_eq!(
                root.text("preferences", "dark"),
                dark.to_string(),
                "{scheme}: the window follows the theme"
            );
            let text = root.text("areas-empty-hint", "color");
            let ground = root.text("areas-list", "background.color");
            let ratio = crate::support::colour::read_contrast(&text, &ground, [if dark { 30.0 } else { 252.0 }; 3]);
            assert!(
                ratio >= crate::support::colour::MUTED_TEXT_RATIO,
                "{scheme}: {text} over areas-list.background.color {ground} is {ratio:.2}:1, under {}:1",
                crate::support::colour::MUTED_TEXT_RATIO
            );
        }
    }

    fn the_here_mark_does_not_cover_the_card_title() {
        let (_probe, root) = beside_sidebar();
        let name = "areas-card-name-0";
        let here = "areas-card-here-0";
        assert_eq!(root.text(here, "visible"), "true");
        // Only the name beside the mark may end in an ellipsis.
        for card in ["areas-card-name-1", "areas-card-name-2"] {
            assert_eq!(root.text(card, "truncated"), "false", "{card} is elided");
        }
        let apart_across =
            root.number(name, "x") + root.number(name, "width") <= root.number(here, "x");
        let apart_down =
            root.number(name, "y") + root.number(name, "height") <= root.number(here, "y");
        assert!(apart_across || apart_down, "the mark overlaps the title");
        keep_screenshot(root, "areas-default-width.png");
    }

    /// At 960 px the "here" mark stays clear of the title beside it, and no other title is elided.
    fn the_here_mark_stays_beside_the_title_at_960() {
        let (window, _cards) = wide_960_window();
        let root = window.root;
        for key in ["1", "2"] {
            let name = format!("areas-card-name-{key}");
            assert_eq!(
                root.text(&name, "truncated"),
                "false",
                "{name} is elided at 960 px"
            );
        }
        let name = "areas-card-name-0";
        let here = "areas-card-here-0";
        assert_eq!(root.text(here, "visible"), "true");
        let apart_across =
            root.number(name, "x") + root.number(name, "width") <= root.number(here, "x");
        let apart_down =
            root.number(name, "y") + root.number(name, "height") <= root.number(here, "y");
        assert!(apart_across || apart_down, "the mark overlaps the title at 960 px");
        keep_screenshot(root, "areas-960px-title.png");
    }

    fn the_area_cards_keep_the_least_width_the_tree_declares() {
        // The board's columns come from the card's `AreaCardMinWidth`; a card never narrower.
        let least = f64::from(
            DesignValues::metric(Measure::AreaCardMinWidth).expect("the tree declares the measure"),
        );
        let (_probe, root) = compact();
        for card in ["areas-card-0", "areas-card-1"] {
            assert!(root.number(card, "width") >= least, "{card} is under the least width");
        }
    }

    fn the_area_cards_keep_multiple_per_line_in_the_compact_window() {
        let (_probe, root) = compact();
        assert_eq!(
            root.number("areas-card-0", "y"),
            root.number("areas-card-1", "y")
        );
        assert!(root.number("areas-card-1", "x") > root.number("areas-card-0", "x"));
        assert_eq!(root.text("areas-card-name-1", "truncated"), "false");
        keep_screenshot(root, "areas-430.png");
    }

    fn the_narrow_card_keeps_its_name_layout_choice_and_mark_inside_it() {
        fn named() -> PreferencesModel {
            let mut named = model();
            for row in &mut named.workspace_layout_rows {
                row.name = "Desenvolvimento".into();
            }
            named
        }
        let probe = compact_probe();
        let (root, _) = open_in(
            &Localizer::with_locale("pt-BR"),
            &probe.url,
            named,
            windows(),
            &[],
        );
        for key in ["0", "1"] {
            let card = format!("areas-card-{key}");
            let name = format!("areas-card-name-{key}");
            let combo = format!("areas-card-layout-{key}");
            let inner = root.number(&card, "leftPadding");
            let card_width = root.number(&card, "width");
            // The name beside the mark gives way to it.
            assert!(
                key == "0" || root.text(&name, "truncated") == "false",
                "{name} is elided"
            );
            assert!(
                root.number(&name, "contentWidth") <= root.number(&name, "width") + 0.5,
                "{name} is cut"
            );
            assert!(
                root.number(&combo, "implicitContentWidth") <= root.number(&combo, "availableWidth") + 0.5,
                "{combo} cuts its text"
            );
            assert!(
                inner + root.number(&combo, "x") + root.number(&combo, "width") <= card_width + 0.5,
                "{combo} leaves the card"
            );
        }
        let here = "areas-card-here-0";
        assert!(
            root.number("areas-card-0", "leftPadding") + root.number(here, "x") + root.number(here, "width")
                <= root.number("areas-card-0", "width") + 0.5,
            "the mark leaves the card"
        );
        keep_screenshot(root, "areas-430-named.png");
    }

    fn the_move_choice_is_indented_under_the_window_in_the_compact_window() {
        let (_probe, root) = compact();
        assert_eq!(root.text("areas-row-1", "columns"), "2");
        assert!(root.number("areas-move-1", "x") >= root.number("areas-window-1", "width"));
        assert!(root.number("areas-move-1", "y") > root.number("areas-window-1", "y"));
        // The filter goes under the title.
        assert!(root.number("areas-search", "y") > root.number("areas-heading", "y"));
    }

    fn the_follow_switch_sits_under_its_label_in_the_compact_window() {
        let (_probe, root) = compact();
        assert!(window_top(root, &follow(ControlId::FollowThrown)) > window_top(root, "areas-on-move-heading"));
        assert!(root.number(&follow(ControlId::FollowThrown), "width") <= 430.5);
    }

    /// With a list longer than the viewport the bar stays its `footGap` above the foot of the
    /// page, whatever the scroll.
    fn the_selection_bar_sticks_to_the_foot_of_the_viewport() {
        let many = OpenWindows::Listed(
            (1..=40)
                .map(|id| placed("Firefox", Some("Docs"), id, 0, false))
                .collect(),
        );
        let probe = compact_probe();
        let (root, _) = open_at(&probe.url, model, many, &[]);
        select(root, 1);
        select(root, 2);
        let foot = |root: Root| {
            root.number("areas-selection-bar", "y") + root.number("areas-selection-bar", "height")
        };
        let viewport = root.number("areas-page", "height");
        assert!(
            root.number("areas-selection-slot", "y") > viewport,
            "the list must be longer than the viewport"
        );
        for scrolled in [0, 300, 1000] {
            assert!(root.invoke_text("scrollTo", "", scrolled));
            support::settle();
            let gap = root.number("areas-selection-bar", "footGap");
            assert!(gap > 0.0, "the bar has a gap above the foot");
            assert_eq!(foot(root), viewport - gap, "scrolled by {scrolled}");
        }
    }

    /// The cells of a card's miniature take the window stroke of the scheme, which the core draws in the theme accent.
    fn the_miniature_cells_take_the_stroke_of_the_scheme() {
        let (root, _) = open(windows(), &[]);
        let cell = root.text("areas-card-preview-0", "cell").to_lowercase();
        let drawn = &data(root)["drawn"];
        let strokes = ["light", "dark"].map(|scheme| {
            drawn[scheme]["window"]["stroke"].as_str().unwrap().to_lowercase()
        });
        assert!(strokes.iter().any(|stroke| stroke[1..] == cell[cell.len() - 6..]), "{cell} is not in {strokes:?}");
    }

    /// The shadow of a floating piece in the miniature is the thumbnail's of the core, not a
    /// literal of the QML: the page hands the card those values.
    fn the_floating_shadow_is_the_one_the_core_names() {
        let (root, _) = open(windows(), &[]);
        let drawn = &data(root)["drawn"];
        let want = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.thumbnail;
        assert_eq!(drawn["shadowLayers"], want.shadow_layers);
        assert_eq!(drawn["shadowOffset"], want.shadow_offset);
        assert_eq!(drawn["shadowGrowth"], want.shadow_growth);
        assert_eq!(drawn["shadowAlpha"], want.shadow_alpha);
        assert_eq!(drawn["shadowColor"], want.shadow_color.hex());
    }
    /// The board and its cards obey the drawn values of `tessera_ui` (`board_gap`,
    /// `card_padding`, `selected_border_width`, `thumbnail_aspect`, `filter_width`)
    /// at the 704 px column width and keep the heading gap above the window list.
    fn the_areas_board_and_cards_keep_the_drawn_geometry() {
        let (window, cards) = wide_960_window();
        let root = window.root;
        assert!(root.set_text("preferences", "fixedWidth", "1120"));
        wait_until_still(root);

        let want = tessera_ui::toolkit::drawn::DrawnValues::for_design(
            tessera_ui::Design::Kde,
        )
        .areas;
        assert_eq!(root.number("areas-board", "columnSpacing"), 10.0);
        assert_eq!(root.number("areas-board", "rowSpacing"), 10.0);

        let pad = f64::from(want.card_padding);
        // The three cards share the 704 px of the page column, the core's gap between them.
        let between = root.corner("areas-card-1")[0]
            - root.corner("areas-card-0")[0]
            - root.number("areas-card-0", "width");
        let width = (704.0 - 2.0 * between) / 3.0;
        assert!((10.0..=12.0).contains(&between), "{between} px between the cards");
        for card in &cards {
            assert_eq!(root.number(card, "leftPadding"), pad);
            assert_eq!(root.number(card, "rightPadding"), pad);
            assert_eq!(root.number(card, "topPadding"), pad);
            assert_eq!(root.number(card, "bottomPadding"), pad);
            assert!((root.number(card, "width") - width).abs() <= 1.5);
        }

        let thumb_w = root.number("areas-card-preview-0", "width");
        let thumb_h = root.number("areas-card-preview-0", "height");
        let inset = f64::from(window.app().drawn().card.padding_inline);
        assert!((thumb_w - (width - 2.0 * inset)).abs() <= 1.5, "thumb_w={thumb_w}");
        assert!(
            (thumb_h - thumb_w * want.thumbnail_aspect).abs() < 2.0,
            "thumb_h={thumb_h} for thumb_w={thumb_w}"
        );
        // The tree leads the head and the choice by the related gap. The solver gives whole pixels:
        // each end of a gap can move by less than one.
        let gap = f64::from(tessera_ui::toolkit::design_values::DesignValues::spacing(
            tessera_ui::toolkit::names::Spacing::Related,
        ));
        let under = |above: &str, below: &str| {
            root.number(below, "y") - root.number(above, "y") - root.number(above, "height")
        };
        for (above, below) in [
            ("areas-card-preview-0", "areas-card-head-0"),
            ("areas-card-caption-0", "areas-card-layout-0"),
        ] {
            let space = under(above, below);
            let places = ["preview", "head", "caption", "layout"]
                .map(|part| (part, root.item_rect(&format!("areas-card-{part}-0"))));
            assert!((space - gap).abs() <= 1.0, "{space} px between {above} and {below}, not {gap}: {places:?}");
        }
        assert_eq!(root.number("areas-card-layout-0", "height"), 32.0);
        assert_eq!(
            root.number("areas-card-0", "background.border.width"),
            f64::from(want.selected_border_width)
        );
        assert_eq!(root.number("areas-card-1", "background.border.width"), 1.0);
        assert!(
            root.number("areas-search", "width") >= f64::from(want.filter_width) - 0.5,
            "search width {}",
            root.number("areas-search", "width")
        );
        assert!(
            root.number("areas-list", "y")
                > root.number("areas-list-head", "y") + root.number("areas-list-head", "height"),
            "areas-list collides with its heading"
        );
    }
}
