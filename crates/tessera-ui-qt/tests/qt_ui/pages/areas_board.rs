// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Areas and windows" page (`qml/AreasPanel.qml` over `areas_bridge.rs`) loaded for real by
//! the QML engine, offscreen: the Qt counterpart of `tessera-ui-gtk-toolkit/tests/preferences_areas_page.rs`.
//! The page is the tree `tessera_ui` declares, realized through the Qt peer factory; the page
//! data the QML reads is that tree. It proves the board (one card per area with its layout and
//! window count), the list of the chosen card with the search, the one-step "Move to" of a row
//! with its undo, the drop of a row on a card, the selection bar that shows only with a
//! selection, a refused move, the session that cannot list windows, the system without areas
//! (monitors as cards), the follow switches of the Session section that sit on this page (the
//! monitor one only when windows move between monitors), and the per-row "Create rule…"
//! control.
//!
//! The "Move to" combo boxes are driven with `Root::emit_int` (`activated(index)`), the cards
//! and chips with `clicked`, the drag of a row onto a card with a real pointer drag and the
//! focus of the chips with a real Tab press (both through the QtTest `TestCase` of a wrapper
//! window), and the request for a rule is observed through the window controller.
//!
//! What this does not prove: the Rules editor that opens from that hand-off (the window's, in
//! `PreferencesWindow.qml`), the pixels of the miniature and the look of the page under the
//! KDE style.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe, keep_both_schemes};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::layout_label;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, monitor_alternative,
};
use tessera_ui_qt::platform::shim::Root;

use super::areas_common::{
    Changes, PANEL_URL, click, data, find, follow, letters, lines, listed, model, node_text,
    on_monitors, open, open_at, open_in, options, placed, plain, select, windows,
};

/// The panel inside a window that floats notices like the preferences window
/// (`qml/AreasToast.qml`): the report of a move and its Undo are that window's toast. The
/// probe's directory lives as long as the returned value, which the test keeps while the page is open.
fn toasting() -> QmlProbe {
    QmlProbe::write_file(
        "AreasToast.qml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/qml/AreasToast.qml"
        )),
    )
}

/// The panel inside a window that takes real input like `AreasToast.qml`, with the keyboard of a
/// reader without a pointer: `tabTo(name)` walks the focus chain to a control, `keySpace()` and
/// `keyDown()` press one key on whatever is focused, and `focused` names it. The window pins dark
/// (`forceDark`), so one test captures its Undo toast in both themes. The probe's directory lives
/// as long as the returned value, which the test keeps while the page is open.
fn keyboard() -> QmlProbe {
    QmlProbe::write_file(
        "AreasKeyboard.qml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/qml/AreasKeyboard.qml"
        )),
    )
}

/// The panel inside a window that takes real input: `dragGrip(grip, card)` drags the grip of a
/// row onto a card with the pointer. The window also records the hand-off of a
/// row that asked for a rule (`created` and `ruleTitle`). The probe's directory lives as long
/// as the returned value, which the test keeps while the page is open.
fn pointing() -> QmlProbe {
    QmlProbe::write_file(
        "AreasPointer.qml",
        r#"
// The areas page in a window that takes real input: the pointer drags a row's grip onto a
// card and Tab moves the focus, the way a reader works. QtTest sends the events to the
// window, so the drag handlers and the focus chain see them.
import QtQuick
import QtQuick.Controls as QQC2
import QtTest
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: 900
    height: 900
    visible: true

    AreasPanel {
        id: panel
        anchors.fill: parent
    }

    TestCase {
        id: tester
        name: "AreasPointer"
        when: false
    }

    // Drags the grip of the row `grip` onto the middle of the card `card` and lets it go there.
    function dragGrip(grip, card) {
        const from = tester.findChild(panel, "areas-grip-" + grip);
        const to = tester.findChild(panel, "areas-card-" + card);
        if (!from || !to) {
            return false;
        }
        const start = from.mapToItem(panel, from.width / 2, from.height / 2);
        const end = to.mapToItem(panel, to.width / 2, to.height / 2);
        tester.mouseDrag(panel, start.x, start.y, end.x - start.x, end.y - start.y);
        return true;
    }

}
"#,
    )
}

fn choose(root: Root, object: &str, index: i32) {
    assert!(
        root.emit_int(object, "activated", index),
        "no combo box named {object}"
    );
    support::settle();
}

fn moves(changes: &Changes) -> Vec<(u64, u32)> {
    changes
        .borrow()
        .iter()
        .filter_map(|change| match change {
            PreferencesChange::MoveWindowToArea { window, area } => Some((window.raw(), *area)),
            _ => None,
        })
        .collect()
}

/// A cycle of two and an area on a layout outside it.
fn cycle_model() -> PreferencesModel {
    let mut model = model();
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide];
    model.workspace_layout_rows[1].layout = LayoutId::Grid;
    model
}

/// A backend that cannot move a window to another area: the cards are monitors.
fn monitors_model() -> PreferencesModel {
    let mut model = model();
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    model.monitor_move_targets = vec![(7, "Left".into()), (9, "Right".into())];
    model.monitor_sizes.insert(7, (2560, 1440));
    model
}

crate::support::qt_tests! {
    fn integration_band_asks_before_applying_once() {
        let provider=tessera_ui_test_support::test_support::FakeIntegration::new(tessera_ui::IntegrationState::Absent);
        let mut session=model();
        session.debug.backend=Some(Default::default());
        session.debug.integration=Some(tessera_ui::IntegrationHandle::new(provider.clone()));
        // The whole window: a question opens in its overlay.
        let window=OpenWindow::builder().model(session).windows(OpenWindows::Unsupported).open();
        window.show(tessera_ui::SectionId::Session);
        let root=window.root;
        for answer in ["cancel","confirm"] {
            assert!(root.emit("areas-integration","triggered"));
            assert!(support::until(||root.text_of("areas-consent","opened").as_deref()==Some("true")));
            assert_eq!(provider.applied(),0);
            assert!(root.emit(&format!("areas-consent-{answer}"),"triggered"));
            assert!(support::until(||root.text_of("areas-consent","opened").as_deref()==Some("false")));
        }
        assert!(support::until(|| provider.applied()==1));
    }

    fn each_area_is_a_card_with_its_layout_and_window_count() {
        let (root, _) = open(windows(), &[]);
        let board = find(root, "/board").expect("the board");
        let cards = board["children"].as_array().unwrap();
        assert_eq!(cards.len(), 3, "one card per area");
        assert!(cards.iter().all(|card| card["kind"] == "Card"));

        // The accessible name of a card is `ui-areas-card-label`: the page hands the text to
        // the card, and its lines are the organized and the floating windows.
        assert_eq!(
            plain(cards[0]["text"].as_str().unwrap()),
            format!(
                "Workspace 1, 2 organized, 0 floating, layout {}",
                layout_label(LayoutId::Tall, &Localizer::with_locale("en"))
            )
        );
        assert_eq!(
            root.accessible_name("areas-card-0").map(|name| plain(&name)),
            Some(plain(cards[0]["text"].as_str().unwrap()))
        );
        assert_eq!(lines(root, "0").len(), 1, "an area has no resolution and no floating line");
        assert_eq!(lines(root, "1").len(), 2, "a floating window has a line of its own");

        // Each piece of the miniature carries the initial of its window: the organized ones in
        // the card's order, the floating one over the layout.
        assert_eq!(letters(root, "0", "tiled"), ["F", "M"]);
        assert!(letters(root, "0", "floating").is_empty());
        assert!(letters(root, "1", "tiled").is_empty());
        assert_eq!(letters(root, "1", "floating"), ["C"]);
        assert!(letters(root, "2", "tiled").is_empty());

        assert_eq!(root.text("areas-card-0", "checked"), "true");
        assert_eq!(root.text("areas-card-1", "checked"), "false");
        assert_eq!(root.text("areas-card-here-0", "visible"), "true");
        assert_eq!(root.text("areas-card-here-1", "visible"), "false");
        let (offered, chosen) = options(root, "/board/card:0/layout");
        assert_eq!(
            root.text("areas-card-layout-0", "currentIndex"),
            chosen.unwrap().to_string(),
            "the layout of the area is the one chosen"
        );
        assert_eq!(root.text("areas-card-layout-0", "count"), offered.len().to_string());

        // The list is the chosen card's, under its title: the window without an area is not
        // listed.
        assert_eq!(listed(root), vec![1, 2]);
        assert_eq!(
            plain(&root.text("areas-heading", "text")),
            "Windows in Workspace 1"
        );
        let label = plain(
            find(root, "/windows/row:1").unwrap()["accessibleName"]
                .as_str()
                .unwrap(),
        );
        assert_eq!(
            root.accessible_name("areas-window-1").map(|name| plain(&name)),
            Some(label)
        );
        assert_eq!(
            plain(&root.text("areas-window-app-1", "text")),
            node_text(root, "/windows/row:1/says/copy/app")
        );
        assert_eq!(
            plain(&root.text("areas-state-1", "text")),
            node_text(root, "/windows/row:1/says/mode")
        );
        // The tile of the application is the square the core sizes for it.
        let tile = root.number("areas-window-tile-1", "width");
        assert!(tile > 0.0);
        assert_eq!(tile, root.number("areas-window-tile-1", "height"));
        assert!(root.type_of("areas-window-4").is_none());

        // Choosing another card changes the list, not the session.
        click(root, "areas-card-1");
        assert_eq!(root.text("areas-card-1", "checked"), "true");
        assert_eq!(listed(root), vec![3]);
        assert_eq!(
            plain(&root.text("areas-heading", "text")),
            "Windows in Workspace 2"
        );
        assert_eq!(root.text("areas-state-3", "text"), "Floating");

        // The search narrows by application or title.
        click(root, "areas-card-0");
        assert!(root.set_text("areas-search", "text", "inbox"));
        assert!(support::until(|| root.type_of("areas-window-1").is_none()));
        assert!(root.type_of("areas-window-2").is_some());

        // An empty area says so.
        click(root, "areas-card-2");
        assert_eq!(root.text("areas-empty", "visible"), "true");
    }

    /// `.win-tags`: the mode tag is always "Arranged" or "Floating"; the main pane, pinned,
    /// scratchpad and zoomed marks come after it as tags of their own, never on a floating window.
    fn a_row_shows_its_marks_after_the_mode_tag() {
        let mut marked = placed("Firefox", Some("Docs"), 1, 0, false);
        let mut floating = placed("Calc", None, 2, 0, true);
        for (row, pane) in [(&mut marked, true), (&mut floating, true)] {
            let placement = row.placement.as_mut().unwrap();
            placement.main_pane = pane;
            placement.sticky = true;
            placement.scratchpad = true;
            placement.zoomed = true;
        }
        let (root, _changes) = open(OpenWindows::Listed(vec![marked, floating]), &[]);
        assert_eq!(root.text("areas-state-1", "text"), "Arranged");
        for mark in ["pane", "sticky", "scratchpad", "zoomed"] {
            assert!(root.type_of(&format!("areas-mark-{mark}-1")).is_some(), "{mark}");
        }
        assert_eq!(root.text("areas-mark-pane-1", "text"), "Main pane");
        assert_eq!(root.text("areas-state-2", "text"), "Floating");
        assert!(root.type_of("areas-mark-pane-2").is_none(), "a floating window has no main pane");
        assert!(root.type_of("areas-mark-sticky-2").is_some());
    }

    /// The caption of a card is the core's one short line, "N windows · M floating", and the
    /// label draws it on one line.
    fn the_card_caption_is_one_short_line() {
        let (root, _) = open(windows(), &[]);
        for (card, text) in [("0", "2 windows"), ("1", "1 window · 1 floating")] {
            let caption = plain(&node_text(root, &format!("/board/card:{card}/caption")));
            assert_eq!(caption, text);
            assert_eq!(plain(&root.text(&format!("areas-card-caption-{card}"), "text")), text);
            assert_eq!(root.text(&format!("areas-card-caption-{card}"), "lineCount"), "1");
        }
    }

    /// The empty list and the failed search say what the tree says, in the window's language.
    fn the_empty_list_and_the_failed_search_are_the_trees() {
        let portuguese = Localizer::with_locale("pt-BR");
        let (root, _) = open_in(&portuguese, PANEL_URL, model, windows(), &[]);
        assert!(find(root, "/filter").is_none());

        click(root, "areas-card-2");
        assert_eq!(
            root.text("areas-empty-text", "text"),
            portuguese.text("ui-areas-empty-area")
        );
        assert_eq!(
            root.text("areas-empty-hint", "text"),
            portuguese.text("ui-areas-empty-hint")
        );

        click(root, "areas-card-0");
        assert!(root.set_text("areas-search", "text", "zzz"));
        assert!(support::until(|| root.type_of("areas-window-2").is_none()));
        assert_eq!(
            root.text("areas-empty-text", "text"),
            portuguese.text("ui-areas-empty-search")
        );
        assert_eq!(
            root.text("areas-empty-hint", "text"),
            portuguese.text("ui-areas-empty-search-hint")
        );
    }

    fn move_to_on_a_row_moves_that_window_and_offers_undo() {
        fn stay_model() -> PreferencesModel {
            let mut m = model();
            m.general.follow_space_thrown_windows = false;
            m
        }
        let toast = toasting();
        let (root, changes) = open_at(&toast.url, stay_model, windows(), &[]);
        assert_eq!(root.text("toast", "visible"), "false");
        assert_eq!(
            plain(&root.text("areas-move-1", "displayText")),
            Localizer::with_locale("en").text("ui-areas-move-to")
        );
        assert_eq!(
            root.accessible_name("areas-move-1").map(|name| plain(&name)),
            Some("Move Firefox to".to_owned())
        );

        // Firefox is in the first area: the row lists the other two, and the first is Workspace 2.
        choose(root, "areas-move-1", 0);
        assert_eq!(moves(&changes), vec![(1, 1)]);
        assert_eq!(root.text("toast", "visible"), "true");
        assert_eq!(
            plain(&root.text("toast-message", "text")),
            "Firefox moved to Workspace 2."
        );
        assert_eq!(listed(root), vec![2], "the moved window left this area");
        assert_eq!(root.text("areas-undo", "visible"), "true");
        assert_eq!(
            root.text("areas-undo", "text"),
            Localizer::with_locale("en").text("ui-areas-undo")
        );
        // With `TESSERA_QML_SCREENSHOT_DIR` set, the notice with its Undo is kept as a picture,
        // in the wide window and in a narrow one.
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("toast-undo.png");
            assert!(root.grab_png(&path), "the window renders to {path:?}");
            assert!(root.set_text("wrapper", "width", "430"));
            support::settle();
            let path = dir.join("toast-undo-compact.png");
            assert!(root.grab_png(&path), "the window renders to {path:?}");
            assert!(root.set_text("wrapper", "width", "900"));
        }

        click(root, "areas-undo");
        assert_eq!(moves(&changes)[1..], [(1, 0)]);
        assert_eq!(listed(root), vec![1, 2]);
        // The KDE style fades the popup out: it stays `visible` until that ends.
        assert!(
            support::until(|| root.text("toast", "visible") == "false"),
            "the Undo did not close the notice"
        );
    }

    /// A row dropped on a card is the choice its own pop-up offers for that card; a card the
    /// pop-up does not offer (the area the row is in) takes nothing.
    fn a_row_dropped_on_a_card_moves_that_window() {
        let (root, changes) = open_at(PANEL_URL, model, windows(), &[]);
        let row = find(root, "/windows/row:1").expect("the row")["id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(root.invoke_text("dropRow", &row, 0));
        support::settle();
        assert!(changes.borrow().is_empty(), "the window is already there");

        assert!(root.invoke_text("dropRow", &row, 1));
        support::settle();
        assert_eq!(moves(&changes), vec![(1, 1)]);
        assert_eq!(
            plain(data(root)["notice"]["text"].as_str().unwrap()),
            "Firefox moved to Workspace 2."
        );
    }

    /// Three windows under a layout that shows one: the picture of the card counts the other two
    /// in a badge that lies inside it.
    fn covered_windows_are_counted_in_a_badge_on_the_card() {
        fn stacked() -> PreferencesModel {
            let mut model = model();
            model.workspace_layout_rows[0].layout = LayoutId::Maximized;
            model
        }
        let three = OpenWindows::Listed(
            (1..=3).map(|window| placed("Firefox", None, window, 0, false)).collect(),
        );
        let probe = pointing();
        let (root, _) = open_at(&probe.url, stacked, three, &[]);
        let card = find(root, "/board/card:0/thumbnail").expect("the picture of the card");
        assert_eq!(card["miniature"]["badge"]["label"], "+2");
        let badge = "areas-card-badge-0";
        assert_eq!(root.text(badge, "visible"), "true");
        assert_eq!(root.text(&format!("{badge}-text"), "text"), "+2");
        let [x, y, width, height] = root.item_rect(badge).expect("the badge is drawn");
        let [left, top, wide, tall] = root.item_rect("areas-card-preview-0").expect("the picture");
        assert!(width > 0.0 && height > 0.0, "the badge has an area");
        assert!(
            x >= left && y >= top && x + width <= left + wide && y + height <= top + tall,
            "the badge lies inside the picture"
        );
        let fill = root.item_pixel(badge, 2.0, height / 2.0).expect("the badge paints");
        assert_eq!(fill[0], u8::MAX, "the badge is opaque (ARGB): {fill:?}");
        keep_both_schemes(root, "areas-badge");
    }

    /// A layout that shows every window covers none, so the card has no badge.
    fn a_card_without_covered_windows_has_no_badge() {
        let (root, _) = open(windows(), &[]);
        let card = find(root, "/board/card:0/thumbnail").expect("the picture of the card");
        assert!(card["miniature"]["badge"].is_null());
        assert_eq!(root.text("areas-card-badge-0", "visible"), "false");
    }

    /// The card of a portrait monitor has a picture taller than wide in the middle of its picture
    /// area, at each width of the window, and a long name and the mark move no line of the row.
    fn a_portrait_monitor_has_a_centred_picture_and_the_lines_of_its_card_stand_level() {
        const LONG: &str = "A portrait monitor with a name longer than the line of its card";
        fn monitors() -> PreferencesModel {
            let mut model = model();
            model.monitors = vec![(1, "Left".into()), (2, LONG.into())];
            model.monitor_move_targets = model.monitors.clone();
            model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
            model.focused_output = Some(1);
            model.general.unavailable.insert("workspaces.assignments".into(), "monitors".into());
            model
        }
        let probe = pointing();
        let (root, _) = open_at(&probe.url, monitors, OpenWindows::Listed(Vec::new()), &[]);
        let part = |part: &str, key: u32| format!("areas-card-{part}-{key}");
        for width in ["900", "620"] {
            assert!(root.set_text("wrapper", "width", width));
            support::settle();
            let area = part("preview", 2);
            let (wide, tall) = (root.number(&area, "width"), root.number(&area, "height"));
            let (left, drawn) = (root.number(&area, "pictureLeft"), root.number(&area, "pictureWidth"));
            assert!(drawn < tall, "at {width}: the picture is {drawn} x {tall}");
            assert!((left - (wide - drawn) / 2.0).abs() < 0.5, "at {width}: {left} of {wide}");
            assert_eq!(root.number(&part("preview", 1), "pictureWidth"), root.number(&part("preview", 1), "width"));
            // The ground of the picture is painted from one side to the other, and the card shows
            // through at both sides of it.
            let middle = tall / 2.0;
            let pixel = |x: f64| root.item_pixel(&area, x, middle).expect("the area paints");
            let ground = pixel(1.0);
            assert_eq!(ground, pixel(wide - 2.0), "at {width}: the free sides differ");
            assert_ne!(ground, pixel(left + 3.0), "at {width}: the picture starts at its left");
            assert_ne!(ground, pixel(left + drawn - 3.0), "at {width}: the picture ends at its right");
            for line in ["name", "caption", "layout"] {
                let top = |key| root.item_rect(&part(line, key)).expect("the line is drawn")[1];
                assert!((top(1) - top(2)).abs() < 0.5, "at {width}: the {line} lines are at {} and {}", top(1), top(2));
            }
            assert_eq!(root.text(&part("name", 2), "lineCount"), "1");
        }
        assert_eq!(root.text(&part("name", 2), "truncated"), "true", "the long name is cut");
        let spoken = root.accessible_name("areas-card-2").expect("the card is accessible");
        assert!(plain(&spoken).contains(LONG), "the card speaks the whole name: {spoken}");
        keep_both_schemes(root, "areas-portrait");
    }

    /// The cards of one row stand as tall as the tallest. Only a page in a window has its board
    /// laid out.
    fn the_cards_of_a_row_stand_as_tall_as_the_tallest() {
        let probe = pointing();
        let (root, _) = open_at(&probe.url, model, windows(), &[]);
        assert!(root.set_text("areas-card-1", "topPadding", "60"));
        support::settle();
        let card = |key: u32, property: &str| root.number(&format!("areas-card-{key}"), property);
        assert!(card(1, "x") > card(0, "x"), "the cards stand side by side");
        assert_eq!(card(0, "y"), card(1, "y"), "the first two cards share a row");
        assert!(card(1, "implicitHeight") > card(0, "implicitHeight"));
        assert_eq!(card(0, "height"), card(1, "height"));
    }

    /// The drop a pointer makes: the grip carries the row over the card and the drop of the
    /// drag is what moves it. The page's `dropRow` is the same hand-off, only without the
    /// drag around it.
    fn a_row_dragged_onto_a_card_moves_that_window() {
        let probe = pointing();
        let (root, changes) = open_at(&probe.url, model, windows(), &[]);
        assert!(
            root.invoke_text("dragGrip", "1", 1),
            "the grip of row 1 or the card 1 is not found"
        );
        support::settle();
        assert_eq!(moves(&changes), vec![(1, 1)]);
        assert_eq!(
            plain(data(root)["notice"]["text"].as_str().unwrap()),
            "Firefox moved to Workspace 2."
        );
    }

    fn the_selection_bar_shows_only_with_a_selection() {
        let toast = toasting();
        let (root, changes) = open_at(&toast.url, model, windows(), &[]);
        assert_eq!(root.text("areas-selection-bar", "visible"), "false");

        select(root, 1);
        select(root, 2);
        assert_eq!(root.text("areas-selection-bar", "visible"), "true");
        assert_eq!(
            plain(&root.text("areas-selection", "text")),
            "2 selected windows"
        );

        // "Clear selection" drops it and the bar goes away.
        click(root, "areas-clear");
        assert_eq!(root.text("areas-selection-bar", "visible"), "false");
        assert!(changes.borrow().is_empty(), "clearing changes nothing");

        // The bar's "Move to" sends every selected window to the chosen destination: the other
        // areas, the first being Workspace 2.
        select(root, 1);
        select(root, 2);
        // Every area is offered, the one the windows are in included.
        let (offered, _) = options(root, "/selection/move");
        assert_eq!(root.text("areas-bar-move", "count"), offered.len().to_string());
        let workspace_2 = offered.iter().position(|text| plain(text).contains("Workspace 2")).unwrap();
        choose(root, "areas-bar-move", workspace_2 as i32);
        assert_eq!(moves(&changes), vec![(1, 1), (2, 1)]);
        assert_eq!(
            plain(&root.text("toast-message", "text")),
            "2 windows moved to Workspace 2."
        );
        assert_eq!(root.text("areas-selection-bar", "visible"), "false");
        assert_eq!(root.text("areas-undo", "visible"), "true");
    }

    /// A move with nothing to move (every selected window is already there) is no new notice:
    /// the last move's toast and its Undo stay as they are, and the report count does not rise.
    fn a_move_with_nothing_to_move_reports_nothing_new() {
        let toast = toasting();
        let (root, changes) = open_at(&toast.url, model, windows(), &[]);
        select(root, 1);
        select(root, 2);
        let (offered, _) = options(root, "/selection/move");
        let workspace_2 = offered
            .iter()
            .position(|text| plain(text).contains("Workspace 2"))
            .unwrap();
        choose(root, "areas-bar-move", workspace_2 as i32);
        assert_eq!(moves(&changes), vec![(1, 1), (2, 1)]);
        let notice = data(root)["notice"]["id"].as_u64().expect("the notice identity");

        // Both windows are in Workspace 2 now: the card that lists them offers the same
        // destination again, and it has nothing to move.
        click(root, "areas-card-1");
        select(root, 1);
        select(root, 2);
        choose(root, "areas-bar-move", workspace_2 as i32);
        assert_eq!(moves(&changes), vec![(1, 1), (2, 1)], "a window moved again");
        assert_eq!(
            data(root)["notice"]["id"].as_u64(),
            Some(notice),
            "the last move's notice floated again"
        );
        assert_eq!(
            plain(&root.text("toast-message", "text")),
            "2 windows moved to Workspace 2."
        );
        assert_eq!(root.text("areas-undo", "visible"), "true");
    }

    fn a_refused_move_stays_selected_and_is_reported() {
        let toast = toasting();
        let (root, changes) = open_at(&toast.url, model, windows(), &[2]);
        select(root, 1);
        select(root, 2);
        let (offered, _) = options(root, "/selection/move");
        let workspace_2 = offered.iter().position(|text| plain(text).contains("Workspace 2")).unwrap();
        choose(root, "areas-bar-move", workspace_2 as i32);

        assert_eq!(moves(&changes), vec![(1, 1), (2, 1)]);
        assert_eq!(
            plain(&root.text("toast-message", "text")),
            "1 window moved to Workspace 2. 1 could not be moved and stays selected. Reason: no such window"
        );
        assert_eq!(root.text("areas-window-2", "checked"), "true");
        assert_eq!(root.text("areas-selection-bar", "visible"), "true");
    }

    /// The keyboard moves and undoes a window the way a reader without a pointer does: Tab walks
    /// to the control and one key acts. The move the core refuses leaves its window selected, and
    /// the Undo comes from the keyboard too. The notice with its Undo is kept as a picture in
    /// both themes.
    fn the_keyboard_moves_and_undoes_a_window_and_keeps_the_refused_one_selected() {
        let probe = keyboard();
        let (root, changes) = open_at(&probe.url, model, windows(), &[2]);

        // The check boxes of the two rows, from the keyboard. The rows redraw when the model
        // turns over; the box the reader pressed keeps the focus.
        assert!(
            root.invoke_text("tabTo", "areas-window-1", 0),
            "the first check box is not in the tab chain; focus chain was: {}",
            root.text("wrapper", "trace")
        );
        let before = tessera_ui_qt::platform::shim::windows();
        tessera_ui_qt::platform::shim::key_trace_start();
        assert!(root.invoke("keySpace"));
        support::settle();
        let keys = tessera_ui_qt::platform::shim::key_trace_take();
        assert_eq!(
            root.text("areas-window-1", "checked"),
            "true",
            "Space checks the focused box; windows before Space:\n{before}\nafter:\n{}\nkeys:\n{keys}",
            tessera_ui_qt::platform::shim::windows()
        );
        assert_eq!(
            root.text("wrapper", "focused"),
            "areas-window-1",
            "the box lost the focus when the rows were drawn again"
        );
        assert!(
            root.invoke_text("tabTo", "areas-window-2", 0),
            "the second check box is not in the tab chain; focus chain was: {}",
            root.text("wrapper", "trace")
        );
        assert!(root.invoke("keySpace"));
        support::settle();
        assert_eq!(root.text("areas-selection-bar", "visible"), "true");

        // The move: the choice of the selection bar's box, from the keyboard. The first
        // destination the closed box takes is Workspace 2, and the window the core refuses
        // stays selected with the report that says so.
        assert!(
            root.invoke_text("tabTo", "areas-bar-move", 0),
            "the move box is not in the tab chain"
        );
        assert!(root.invoke("keyDown"));
        support::settle();
        assert_eq!(moves(&changes), vec![(1, 1), (2, 1)]);
        assert_eq!(
            plain(&root.text("toast-message", "text")),
            "1 window moved to Workspace 2. 1 could not be moved and stays selected. Reason: no such window"
        );
        assert_eq!(
            root.text("areas-window-2", "checked"),
            "true",
            "the unmoved window is not selected"
        );
        assert_eq!(root.text("areas-selection-bar", "visible"), "true");

        // With `TESSERA_QML_SCREENSHOT_DIR` set, the notice with its Undo is kept as a picture,
        // in both themes.
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            for (scheme, forced) in [("light", "0"), ("dark", "1")] {
                assert!(root.set_text("wrapper", "forceDark", forced));
                support::settle();
                let path = dir.join(format!("toast-undo-keyboard-{scheme}.png"));
                assert!(root.grab_png(&path), "the window renders to {path:?}");
            }
            assert!(root.set_text("wrapper", "forceDark", "0"));
            support::settle();
        }

        // The Undo of the move, from the keyboard.
        assert!(
            root.invoke_text("tabTo", "areas-undo", 0),
            "the Undo is not in the tab chain"
        );
        assert!(root.invoke("keySpace"));
        support::settle();
        assert_eq!(moves(&changes)[2..], [(1, 0)]);
        assert_eq!(listed(root), vec![1, 2]);
    }

    /// With one other monitor the arrows of the closed box have nowhere to go: the open list
    /// takes the window to it.
    fn the_open_list_of_the_move_box_reaches_the_only_destination() {
        let probe = keyboard();
        let (root, changes) = open_at(&probe.url, monitors_model, on_monitors(), &[]);
        select(root, 1);
        assert_eq!(options(root, "/selection/move").0.len(), 1);
        assert!(root.invoke_text("tabTo", "areas-bar-move", 0));
        assert!(root.invoke("keySpace"));
        support::settle();
        assert!(root.invoke("keyReturn"));
        support::settle();
        assert_eq!(
            changes.borrow().as_slice(),
            [PreferencesChange::MoveWindowToMonitor {
                window: tessera_core::layout::WindowId::new(1),
                output: 9
            }]
        );
    }

    fn a_session_that_cannot_list_windows_says_so() {
        let (root, _) = open(OpenWindows::Unsupported, &[]);
        assert_eq!(
            root.text("areas-unavailable", "text"),
            Localizer::with_locale("en").text("ui-areas-unsupported")
        );
        assert_eq!(root.text("areas-unavailable", "visible"), "true");
        assert_eq!(root.text("areas-selection-bar", "visible"), "false");
        assert_eq!(root.text("areas-list", "visible"), "false");
        assert!(
            root.text_of("areas-card-0", "checked").is_some(),
            "the cards stay"
        );
    }

    fn the_follow_switch_lives_on_this_page() {
        let toast = toasting();
        let (root, changes) = open_at(&toast.url, model, windows(), &[]);
        assert_eq!(
            root.text(&follow(ControlId::FollowThrown), "label"),
            Localizer::with_locale("en").text("ui-label-follow-space-thrown-windows")
        );
        // The reader flips the switch: the value the page shows is no change, so the test
        // asks for the opposite one.
        let target = root.text(&follow(ControlId::FollowThrown), "checked") != "true";
        assert!(root.set_text(
            &follow(ControlId::FollowThrown),
            "checked",
            &target.to_string()
        ));
        assert!(root.emit(&follow(ControlId::FollowThrown), "toggled"));
        support::settle();
        assert!(
            changes.borrow().iter().any(|change| matches!(
                change,
                PreferencesChange::SetFollowSpaceThrownWindows(on) if *on == target
            ))
        );
        // A write failure has no `rejection()`; the window says it, on screen, with the notice
        // the core declares for the change.
        assert!(
            support::until(|| root.text("toast", "visible") == "true"),
            "the write failure was never said"
        );
        assert_eq!(
            plain(&root.text("toast-message", "text")),
            Localizer::with_locale("en")
                .text(PreferencesChange::SetFollowSpaceThrownWindows(target).not_saved_toast_id().as_str())
        );
        assert_eq!(
            root.text(&follow(ControlId::FollowThrown), "checked"),
            target.to_string(),
            "the page keeps the value that waits for its retry"
        );
    }

    fn a_card_layout_is_a_change_of_that_area() {
        // The pop-up lists the cycle (Tall, Wide, Maximized, Column by default): its second
        // entry is Wide, not the second layout of the whole table.
        let toast = toasting();
        let (root, changes) = open_at(&toast.url, model, windows(), &[]);
        choose(root, "areas-card-layout-1", 1);
        assert!(
            changes.borrow().iter().any(|change| matches!(
                change,
                PreferencesChange::SetWorkspaceLayout { workspace: 1, layout }
                    if *layout == LayoutId::Wide
            )),
            "{:?}",
            changes.borrow()
        );
        assert_eq!(options(root, "/board/card:1/layout").1, Some(1));
        assert_eq!(
            root.text("areas-card-layout-1", "currentIndex"),
            "1",
            "the page keeps the value that waits for its retry"
        );
        assert_eq!(
            plain(&root.text("toast-message", "text")),
            Localizer::with_locale("en").text(
                PreferencesChange::SetWorkspaceLayout { workspace: 1, layout: LayoutId::Wide }
                    .not_saved_toast_id()
                    .as_str()
            )
        );
    }

    fn a_card_combo_offers_the_cycle_plus_the_layout_in_use() {
        let (root, changes) = open_at(PANEL_URL, cycle_model, windows(), &[]);
        let english = Localizer::with_locale("en");
        let names = |ids: &[LayoutId]| -> Vec<String> {
            ids.iter().map(|id| layout_label(*id, &english)).collect()
        };

        // An area on a layout of the cycle: the cycle, the layout in use selected.
        let (offered, chosen) = options(root, "/board/card:0/layout");
        assert_eq!(offered, names(&[LayoutId::Tall, LayoutId::Wide]));
        assert_eq!(chosen, Some(0));
        assert_eq!(root.text("areas-card-layout-0", "count"), "2");

        // An area on a layout outside the cycle: the cycle, then that layout, selected.
        let (offered, chosen) = options(root, "/board/card:1/layout");
        assert_eq!(
            offered,
            names(&[LayoutId::Tall, LayoutId::Wide, LayoutId::Grid])
        );
        assert_eq!(chosen, Some(2));
        assert_eq!(root.text("areas-card-layout-1", "count"), "3");
        assert_eq!(root.text("areas-card-layout-1", "currentIndex"), "2");

        // The index maps back through the same list: the third entry of that card is Grid, the
        // second of the other card is Wide.
        choose(root, "areas-card-layout-1", 2);
        choose(root, "areas-card-layout-2", 1);
        let set: Vec<_> = changes
            .borrow()
            .iter()
            .filter_map(|change| match change {
                PreferencesChange::SetWorkspaceLayout { workspace, layout } => {
                    Some((*workspace, *layout))
                }
                _ => None,
            })
            .collect();
        assert_eq!(set, [(1, LayoutId::Grid), (2, LayoutId::Wide)]);
    }

    fn choosing_a_card_changes_nothing_in_the_session() {
        let (root, changes) = open(windows(), &[]);
        click(root, "areas-card-1");
        assert_eq!(find(root, "/board/card:1").unwrap()["checked"], true);
        assert_eq!(find(root, "/board/card:0").unwrap()["checked"], false);
        assert!(changes.borrow().is_empty());
    }

    fn without_areas_the_cards_are_monitors() {
        let toast = toasting();
        let (root, changes) = open_at(&toast.url, monitors_model, on_monitors(), &[]);
        let board = find(root, "/board").expect("the board");
        let cards = board["children"].as_array().unwrap();
        assert_eq!(cards.len(), 2);
        assert!(plain(cards[0]["text"].as_str().unwrap()).starts_with("Left"));
        assert!(plain(cards[1]["text"].as_str().unwrap()).starts_with("Right"));
        assert_eq!(root.text("areas-card-layout-7", "visible"), "true");
        // A monitor card shows the size Tessera arranges on it, when the session knows it.
        assert!(lines(root, "7").contains(&"2560 × 1440".to_owned()));
        assert_eq!(lines(root, "9").len(), 1, "an unknown size has no line");
        // The session page says it moves windows between monitors.
        let app = tessera_ui_qt::platform::bridge::app().expect("the window");
        let session = tessera_ui_qt::preferences::shell::nav(&app.model(), &app.localizer())
            .into_iter()
            .find(|page| page.section == tessera_ui::SectionId::Session)
            .expect("the session page");
        assert_eq!(
            session.description,
            tessera_i18n::Localizer::with_locale("en").text("ui-header-desc-session-monitors")
        );

        // Without a focused monitor the list shows the first card, under its title.
        assert_eq!(root.text("areas-card-7", "checked"), "true");
        assert_eq!(
            plain(&root.text("areas-heading", "text")),
            "Windows in Left"
        );
        assert_eq!(listed(root), vec![1], "the window on output 9 is hidden");

        // "Move to" on a row lists the other monitors only and sends the move the neutral
        // decision (`monitor_alternative`) gives, as the mac does: to a monitor, not to an area.
        let right = monitor_alternative(&monitors_model()).expect("the monitors are offered")[1].0;
        assert_eq!(root.text("areas-move-1", "visible"), "true");
        assert_eq!(root.text("areas-move-1", "count"), "1");
        choose(root, "areas-move-1", 0);
        assert_eq!(
            changes.borrow().as_slice(),
            [PreferencesChange::MoveWindowToMonitor {
                window: tessera_core::layout::WindowId::new(1),
                output: right
            }]
        );
        assert_eq!(
            plain(&root.text("toast-message", "text")),
            "Firefox moved to Right."
        );

        // A monitor card highlights and narrows the list to the windows on that output; the
        // destinations are then the other monitors.
        let (root, _) = open_at(PANEL_URL, monitors_model, on_monitors(), &[]);
        assert_eq!(root.text("areas-card-9", "checked"), "false");
        click(root, "areas-card-9");
        assert_eq!(root.text("areas-card-9", "checked"), "true");
        assert_eq!(listed(root), vec![2], "the window on output 7 is hidden");
        let (offered, _) = options(root, "/windows/row:2/controls/move");
        assert_eq!(offered.len(), 1);
        assert!(plain(&offered[0]).starts_with("Left"));
    }

    /// The focus decides the monitor the list opens on.
    fn the_list_opens_on_the_monitor_of_the_focus() {
        fn focused() -> PreferencesModel {
            let mut model = monitors_model();
            model.focused_output = Some(9);
            model
        }
        let (root, _) = open_at(PANEL_URL, focused, on_monitors(), &[]);
        assert_eq!(root.text("areas-card-9", "checked"), "true");
        assert_eq!(listed(root), vec![2]);
    }

    /// "When moving" is drawn only while areas move windows: a monitor move has no area to
    /// follow.
    fn the_when_moving_group_is_not_drawn_for_monitor_moves() {
        let (root, _) = open_at(PANEL_URL, monitors_model, windows(), &[]);
        assert_eq!(
            root.text_of(&follow(ControlId::FollowThrown), "visible"),
            None,
            "a session that moves windows to monitors only declares no follow switch"
        );
        assert_eq!(root.text("areas-on-move", "visible"), "false");
    }

    /// No area move and no monitor to send a window to: the page says nothing about why and
    /// draws no destination control (the reason is the diagnostics page's).
    fn the_page_states_no_reason_for_a_missing_destination() {
        fn lone() -> PreferencesModel {
            let mut model = model();
            model
                .general
                .unavailable
                .insert("workspaces.assignments".into(), "Cannot move".into());
            model
        }
        let (root, changes) = open_at(PANEL_URL, lone, windows(), &[]);
        for gone in [
            "areas-unsupported-areas",
            "areas-unavailable-reason",
            "areas-no-destination",
        ] {
            assert!(root.type_of(gone).is_none(), "{gone} still says why");
        }
        assert_eq!(root.text("areas-move-1", "visible"), "false");
        select(root, 1);
        assert_eq!(root.text("areas-selection-bar", "visible"), "true");
        assert_eq!(root.text("areas-bar-move", "visible"), "false");
        assert!(!data(root).to_string().contains("Cannot move"));
        assert!(changes.borrow().is_empty());
    }

    /// The row that asks for a rule goes through the window controller: it shows the Rules
    /// page with its editor open on the application of the row and the title of its window.
    fn create_rule_opens_the_rules_editor_on_the_row_application_and_title() {
        let probe = pointing();
        let (root, _) = open_at(&probe.url, model, windows(), &[]);
        click(root, "areas-rule-1");
        let app = tessera_ui_qt::platform::bridge::app().expect("the window runs");
        let controller = app.controller();
        assert_eq!(controller.shown(), tessera_ui::SectionId::Rules);
        let editor = controller
            .page()
            .and_then(|page| page.dialog())
            .expect("the Rules page opened its editor");
        let texts: Vec<String> = editor
            .nodes()
            .flat_map(|node| match &node.state {
                tessera_ui::toolkit::component::NodeState::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|text| text.contains("Firefox")), "{texts:?}");
        assert!(texts.iter().any(|text| text.contains("Docs")), "{texts:?}");
    }

    /// The map of monitors: each node is its screen's pixels at the map scale (never under the
    /// least size), the nodes sit centred in the map, and the band that names the scope is
    /// under them.
    fn the_monitor_map_sizes_each_node_from_its_screen_and_puts_the_scope_band_under_it() {
        // Areas with two monitors that can take a window: the topology selector is drawn.
        fn sized() -> PreferencesModel {
            let mut model = model();
            model.monitor_move_targets = vec![(7, "Left".into()), (9, "Right".into())];
            model.monitor_sizes.insert(7, (2560, 1440));
            model.monitor_sizes.insert(9, (1920, 1080));
            model
        }
        // In a 600 px window: the bare panel has no width to lay the map out in.
        let probe = QmlProbe::write_file(
            "AreasCreateRule.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/AreasCreateRule.qml")),
        );
        let (root, _) = open_at(&probe.url, sized, on_monitors(), &[]);
        support::settle();
        // 2560 x 1440 at .048 is 123 x 69; 1920 x 1080 gives 92 x 52, so the least (76 x 56) wins
        // on the height only.
        assert_eq!(root.number("areas-monitor-node-7", "width"), 123.0);
        assert_eq!(root.number("areas-monitor-node-7", "height"), 69.0);
        assert_eq!(root.number("areas-monitor-node-9", "width"), 92.0);
        assert_eq!(root.number("areas-monitor-node-9", "height"), 56.0);

        // The nodes stand on one line, in order, with a gap between them.
        let first = root.number("areas-monitor-node-7", "x");
        let second = root.number("areas-monitor-node-9", "x");
        assert_eq!(root.number("areas-monitor-node-7", "y"), root.number("areas-monitor-node-9", "y"));
        assert!(second > first + 123.0, "the nodes touch: {first} {second}");

        // The row of nodes is centred in the map.
        let map = root.number("areas-monitor-map", "width");
        let row_x = root.number("areas-monitor-nodes", "x");
        let row_width = root.number("areas-monitor-nodes", "width");
        assert_eq!(row_width, second + 92.0, "the row is as wide as its nodes");
        assert_eq!(row_x * 2.0 + row_width, map, "the nodes are not centred");

        // The band is the next thing under the map and is as wide as the card.
        assert_eq!(
            root.number("areas-monitor-band", "y"),
            root.number("areas-monitor-map", "height")
        );
        assert_eq!(
            root.number("areas-monitor-band", "width"),
            root.number("areas-monitor-selector", "width")
        );
        assert_eq!(root.text("areas-monitor-band", "visible"), "true");
    }

    fn area_tags_have_semicircular_ends() {
        let probe = QmlProbe::write_file(
            "AreasCreateRule.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/AreasCreateRule.qml")),
        );
        let (open, _) = open_at(&probe.url, model, windows(), &[]);
        let tag = "areas-state-1";
        assert!(
            support::until(|| open.item_rect(tag).is_some()),
            "the window state tag is drawn"
        );
        let [_, _, width, height] = open.item_rect(tag).expect("the window state tag is drawn");
        let radius: f64 = open.text(tag, "radius").parse().expect("the radius is numeric");
        assert!(radius >= height.min(width) / 2.0, "{width}×{height} tag has radius {radius}");
    }

    /// Brand pills use the core's legible accent ink; muted pills use secondary ink.
    /// The icon and monitor selector retain the preview scheme's accent fill.
    fn the_pills_take_the_brand_stroke_or_the_muted_ink_as_the_tree_says() {
        fn rgb_of(color: &str) -> String {
            let hex = color.strip_prefix('#').unwrap_or(color).to_ascii_lowercase();
            match hex.len() {
                6 => hex,
                8 => hex[2..].to_owned(),
                _ => panic!("{color} is not a colour"),
            }
        }
        // Two monitors draw the selector the `brand` binding feeds.
        fn monitored() -> PreferencesModel {
            let mut model = model();
            model.monitor_move_targets = vec![(7, "Left".into()), (9, "Right".into())];
            model.monitor_sizes.insert(7, (2560, 1440));
            model.monitor_sizes.insert(9, (1920, 1080));
            model
        }

        let mut marked = placed("Firefox", Some("Docs"), 1, 0, false);
        let mut floating = placed("Calc", None, 2, 0, true);
        marked.placement.as_mut().unwrap().zoomed = true;
        floating.placement.as_mut().unwrap().sticky = true;
        // The map's first card narrows the list to its own output.
        for row in [&mut marked, &mut floating] {
            row.placement.as_mut().unwrap().output = Some(7);
        }

        // Every stroke token is its own colour: the brand stroke must win over the warm window
        // outline and the accent's own outline, and each scheme its own brand.
        let mut drawn = support::fixtures::themed_drawn();
        drawn.light.preview.accent.fill = tessera_ui::preview::PreviewColor(0x0f, 0x76, 0x6e);
        drawn.dark.preview.accent.fill = tessera_ui::preview::PreviewColor(0x5f, 0xd6, 0xc8);
        for scheme in [&mut drawn.light, &mut drawn.dark] {
            scheme.preview.accent.stroke = tessera_ui::preview::PreviewColor(0xc0, 0x1c, 0xc0);
            scheme.preview.window.stroke = tessera_ui::preview::PreviewColor(0x8a, 0x5a, 0x2a);
        }
        let brand = [false, true].map(|dark| {
            rgb_of(&tessera_ui::preferences::diagram::stroke_color(&drawn, dark).hex())
        });

        let probe = QmlProbe::write_file(
            "AreasTones.qml",
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {\n objectName: \"wrapper\"\n width: 800\n height: 480\n \
             visible: true\n property int forceDark: 0\n property bool dark: forceDark > 0\n \
             readonly property color accent: Ui.accentColor\n readonly property color ground: Translation.colorCard\n readonly property color windowGround: Translation.colorWindowBackground\n readonly property color sidebarGround: Translation.colorSidebar\n \
             AreasPanel { anchors.fill: parent }\n}\n",
        );
        let open = OpenWindow::builder()
            .model(monitored())
            .windows(OpenWindows::Listed(vec![marked, floating]))
            .drawn(drawn)
            .open_at(&probe.url);

        for (scheme, force_dark, dark) in [("light", "0", false), ("dark", "1", true)] {
            assert!(open.root.set_text("wrapper", "forceDark", force_dark));
            support::settle();
            let brand = &brand[usize::from(dark)];
            let rgb = |property| tessera_ui::accent::parse_hex_rgb(&open.text("wrapper", property)).expect("theme colour");
            let accent = tessera_ui::accent::raw_accent_in_force(dark).unwrap_or_else(|| rgb("accent"));
            let paint = tessera_ui::accent::AccentPaint::in_preferences(accent, dark, rgb("windowGround"), rgb("ground"), rgb("sidebarGround"));
            let ink = rgb_of(&tessera_ui::accent::to_hex(paint.text()));
            // The muted ink is what the window titles of the same row draw in.
            let muted = rgb_of(&open.text("areas-window-title-1", "color"));
            assert_eq!(
                rgb_of(&open.text("areas-state-1", "tone")),
                ink,
                "{scheme}: the Arranged pill takes the legible accent ink"
            );
            assert_eq!(
                rgb_of(&open.text("areas-mark-zoomed-1", "tone")),
                ink,
                "{scheme}: a brand mark takes the legible accent ink"
            );
            for pill in ["areas-state-2", "areas-mark-sticky-2"] {
                let tone = rgb_of(&open.text(pill, "tone"));
                assert_eq!(tone, muted, "{scheme}: {pill} takes the muted ink");
                assert_ne!(tone, ink, "{scheme}: {pill} is not the accent ink");
            }
            // `.app-ic` draws the icon in `var(--brand)` over the soft fill: the ink is the
            // brand stroke of the scheme, never the window outline.
            assert_eq!(
                rgb_of(&open.text("areas-window-icon-1", "color")),
                *brand,
                "{scheme}: the app icon ink is the brand stroke of the scheme"
            );
            // The monitor map's brand binding (the tint and outline of a selected node) is the
            // same brand stroke.
            assert_eq!(
                rgb_of(&open.text("areas-monitor-selector", "brand")),
                *brand,
                "{scheme}: the monitor selector's brand is the brand stroke of the scheme"
            );
        }
    }

    /// The dark check keeps the theme's paired highlight and ink as the system accent changes.
    /// Its separate focus outline follows the same highlight without changing the focus state.
    fn a_focused_area_check_repaints_with_the_native_selection_pair() {
        fn rgb(color: &str) -> [f64; 3] {
            let hex = color.strip_prefix('#').unwrap_or(color);
            let hex = match hex.len() {
                6 => hex.to_owned(),
                8 => hex[2..].to_owned(),
                _ => panic!("{color} is not a colour"),
            };
            std::array::from_fn(|i| {
                u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("two hex digits") as f64 / 255.0
            })
        }
        fn luminance([r, g, b]: [f64; 3]) -> f64 {
            let channel = |c: f64| {
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
        }
        fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
            let (hi, lo) = (luminance(a).max(luminance(b)), luminance(a).min(luminance(b)));
            (hi + 0.05) / (lo + 0.05)
        }

        let probe = QmlProbe::write_file(
            "AreasBorder.qml",
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {\n objectName: \"wrapper\"\n width: 800\n height: 480\n \
             visible: true\n property int forceDark: 0\n property bool dark: forceDark > 0\n \
             readonly property color card: Ui.surfaceBackground\n \
             readonly property color nativeCheck: Translation.colorOnAccent\n \
             readonly property color nativeHighlight: Translation.colorAccent\n \
             AreasPanel { anchors.fill: parent }\n}\n",
        );
        let open = OpenWindow::builder()
            .model(model())
            .windows(OpenWindows::Listed(vec![
                placed("Firefox", Some("Docs"), 1, 0, false),
                placed("Calc", None, 2, 0, true),
            ]))
            .drawn(support::fixtures::themed_drawn())
            .open_at(&probe.url);
        assert!(open.root.set_text("wrapper", "forceDark", "1"));
        support::settle();
        let card = rgb(&open.text("wrapper", "card"));
        for (state, checked) in [("unchecked", "false"), ("checked", "true")] {
            assert!(open.root.set_text("areas-window-1", "checked", checked));
            support::settle();
            let border = rgb(&open.text("areas-window-1", "indicator.border.color"));
            let measured = ratio(border, card);
            assert!(
                measured >= 3.0,
                "dark: the {state} checkbox border is {measured:.2}:1 against the card, \
                 expected at least 3:1"
            );
        }
        let _accent = support::fixtures::PinnedAccent::new((0x3d, 0xae, 0xe9));
        support::settle();
        let pick = "areas-window-1";
        assert!(open.root.emit(pick, "forceActiveFocus"));
        // The checked glyph and focus outline belong to the same checkbox but have different grounds.
        let face = || open.text(pick, "indicator.color");
        let check = || open.text("areas-window-1-check", "color");
        assert_eq!(face(), open.text("wrapper", "nativeHighlight"));
        assert_eq!(check(), open.text("wrapper", "nativeCheck"));
        let edge = rgb(&open.text("areas-window-1-focus", "border.color"));
        assert_eq!(edge, rgb(&open.text("wrapper", "nativeHighlight")));
        let prior = edge;
        let _second = support::fixtures::PinnedAccent::new((0xb8, 0x43, 0x14));
        let edge = rgb(&open.text("areas-window-1-focus", "border.color"));
        assert_ne!(edge, prior, "the focus edge kept the previous accent");
        assert_eq!(edge, rgb(&open.text("wrapper", "nativeHighlight")));
        assert_eq!(face(), open.text("wrapper", "nativeHighlight"));
        assert_eq!(check(), open.text("wrapper", "nativeCheck"));
    }
}
