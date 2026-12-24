// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window (`qml/PreferencesWindow.qml`) loaded for real by the QML engine,
//! offscreen, and walked the way a reader walks it: the sidebar opens a section, the section
//! page offers the rich panel of that section (the rules editor, the gallery of the layouts, the
//! diagnostics report), the panel opens over the page, and the way back leads to the page.
//!
//! Before this test the three panels were registered in the QML module and instantiated by no
//! file: nothing in the window led to them. Each panel is asked for by the QML type it is
//! drawn with (`Panel::component`), so a window that cannot reach a panel, or that reaches
//! another one, fails here.

use crate::support;
use crate::support::fixtures::{
    ABOUT_VIEW, BACK, KEY_DOWN, KEY_RETURN, OPEN_PANEL, OpenWindow, PANEL, Probe, ScriptedPicker,
    keep_both_schemes,
};
use tessera_ui::SectionId;
use tessera_ui_qt::platform::{bridge, shim};
use tessera_ui_qt::preferences::navigation::{Panel, panel_of};

use super::navigation_common::{builder, open};

/// Every group caption is drawn by the first section of its group, above the title of that
/// section, and the untitled last group has no caption at all.
fn assert_captions_in_model_order(open: &OpenWindow, when: &str) {
    let pages = open.state.pages();
    let mut checked = 0;
    for (position, page) in pages.iter().enumerate() {
        let starts_group =
            !page.group.is_empty() && (position == 0 || pages[position - 1].group != page.group);
        if !starts_group {
            continue;
        }
        let header = format!("group-header-{}", page.group);
        assert_eq!(
            open.text(&header, "parent.objectName"),
            format!("section-{position}"),
            "{when}: `{}` is not drawn by the first section of its group",
            page.group
        );
        assert_eq!(open.text(&header, "text"), page.group, "{when}");
        assert!(
            open.number(&header, "y") + open.number(&header, "height")
                <= open.number(&format!("section-{position}"), "topPadding") + 0.5,
            "{when}: `{}` overlaps the content of its first section",
            page.group
        );
        checked += 1;
    }
    assert!(checked > 0, "{when}: the sidebar draws no group caption");
    assert!(
        open.root.type_of("group-header-").is_none(),
        "{when}: the untitled last group has a caption"
    );
}

crate::support::qt_tests! {
    /// The page head of the compact Application page spaces as the prototype's: title 21.86 px
    /// tall, 4 px to the description.
    fn application_page_head_spaces_as_the_prototype() {
        let open = builder().locale("pt-BR").open();
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        open.choose(SectionId::Application);
        assert!(
            support::until(|| open.text("preferences", "compact") == "true"),
            "the window did not take the compact layout"
        );
        support::settle();
        let head = open.number("page-header", "y");
        let desc = open.number("page-description", "y");
        let pairs = [
            ("title height", open.number("page-title", "height"), 21.86),
            ("title to description", desc - head, 25.86),
        ];
        for (what, got, want) in pairs {
            assert!((got - want).abs() < 0.6, "{what}: {got}, prototype {want}");
        }
    }

    /// Long descriptions remain inside the compact window and wrap instead of clipping.
    fn a_long_description_wraps_inside_compact_window() {
        let open = builder().locale("pt-BR").open();
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        open.choose(SectionId::Shortcuts);
        assert!(
            support::until(|| open.text("preferences", "compact") == "true"),
            "the window did not take the compact layout"
        );
        support::settle();
        let right = open.number("page-column", "x")
            + open.number("page-description", "x")
            + open.number("page-description", "width");
        // The prototype's compact page padding is 14 px: a zero inset (the old self-referencing
        // `spacingPage`/`measureCompactInset` bindings) puts the text on the window edge.
        let left = open.number("page-column", "x") + open.number("page-description", "x");
        assert!((left - 14.0).abs() < 0.5, "description starts {left} px from the edge, prototype has 14");
        assert!(right <= open.number("body", "width") - 14.0 + 0.5, "description ends at {right}");
        let text_width = open.number("page-description", "contentWidth");
        let width = open.number("page-description", "width");
        assert!(text_width <= width + 0.5, "description text {text_width} exceeds {width}");
        assert!(open.number("page-description", "lineCount") > 1.0);
    }

    /// The sidebar takes its metrics from the live `Translation.qml` table: the search field is
    /// `measureSearchHeight` high with its own magnifier and key cap, set `measureSidebarInset`
    /// in from the column, and a row that opens no group is `measureNavRowHeight` high.
    fn the_sidebar_follows_the_translation_metrics() {
        let open = open();
        assert!(open.root.invoke("collectFrames"));
        let table: serde_json::Value =
            serde_json::from_str(&open.text("preferences", "translation")).unwrap();
        let value = |name: &str| table[name].as_f64().unwrap();
        assert_eq!(open.number("search-box", "height"), value("measureSearchHeight"));
        assert_eq!(open.number("search-home", "x"), value("measureSidebarInset"));
        assert_eq!(open.text("search-icon", "visible"), "true");
        assert_eq!(open.text("search-hint", "visible"), "true");
        let pages = open.state.pages();
        let inside = (1..pages.len())
            .find(|&i| pages[i].group == pages[i - 1].group && !pages[i].group.is_empty())
            .expect("a group with two sections");
        assert_eq!(
            open.number(&format!("section-{inside}"), "height"),
            value("measureNavRowHeight")
        );
    }

    /// The page keeps the inset the tree gives it (`Spacing::Page`, read live as `pageInset`)
    /// from the column's edges on every page: the column itself has no margin. The description
    /// stops at `measureDescriptionMaxWidth`, so the right edge is the column's inset, or the cap
    /// when the column is wider.
    fn the_page_keeps_the_trees_inset_on_every_page() {
        let open = open();
        let inset = open.number("preferences", "pageInset");
        assert!(open.root.invoke("collectFrames"));
        let table: serde_json::Value =
            serde_json::from_str(&open.text("preferences", "translation")).unwrap();
        let cap = table["measureDescriptionMaxWidth"].as_f64().unwrap();
        for page in open.state.pages() {
            open.choose(page.section);
            if open.text("page-description", "visible") != "true" {
                continue;
            }
            let left = open.number("page-description", "x");
            let right = open.number("page-column", "width")
                - left
                - open.number("page-description", "width");
            assert!(
                (left - inset).abs() < 0.5
                    && ((right - inset).abs() < 0.5
                        || (right > inset && (open.number("page-description", "width") - cap).abs() < 0.5)),
                "{:?}: the inset is {left} px on the left and {right} px on the right, the tree gives {inset}",
                page.section
            );
        }
    }

    /// The scroll-bar gutter stands outside the 704 px the core caps the page column at: the rows
    /// (the list of a page, the blocks of a settings page) measure `measurePageColumnMaxWidth`.
    fn the_rows_measure_the_page_column_width_the_core_names() {
        let open = open();
        // The window the prototype states: wide enough that the column is not shrunk.
        assert!(open.root.set_text("preferences", "fixedWidth", "1120"));
        crate::support::settle();
        assert!(open.root.invoke("collectFrames"));
        let table: serde_json::Value =
            serde_json::from_str(&open.text("preferences", "translation")).unwrap();
        let cap = table["measurePageColumnMaxWidth"].as_f64().unwrap();
        let mut checked = 0;
        for page in open.state.pages() {
            open.choose(page.section);
            for (name, property) in [("page", "width"), ("settings-block-0", "width")] {
                if open.root.type_of(name).is_none() || open.text(name, "visible") != "true" {
                    continue;
                }
                let width = open.number(name, property);
                assert!(
                    (width - cap).abs() < 0.5,
                    "{:?}: `{name}` {property} is {width} px, the core names {cap}",
                    page.section
                );
                checked += 1;
            }
        }
        assert!(checked > 0, "no page was measured");
    }

    /// Every caption has a rule, and the open row keeps the native highlight.
    fn groups_keep_captions_and_open_row_uses_native_highlight() {
        let open = open();
        let pages = open.state.pages();
        assert_captions_in_model_order(&open, "current sidebar contract");
        for (position, page) in pages.iter().enumerate() {
            let starts_group =
                !page.group.is_empty() && (position == 0 || pages[position - 1].group != page.group);
            let rule = format!("group-rule-{position}");
            if starts_group {
                assert_eq!(open.text(&rule, "visible"), "true", "missing caption rule above row {position}");
                assert!(open.number(&rule, "width") > 0.0, "caption rule above row {position} has no width");
            } else {
                assert!(
                    open.root.type_of(&rule).is_none(),
                    "unexpected caption rule above row {position}"
                );
            }
        }
        let open_row = open.page_of(SectionId::Spacing);
        open.choose(SectionId::Spacing);
        for row in 0..pages.len() {
            assert_eq!(
                open.root.accessible_selected(&format!("section-{row}")),
                Some(row == open_row),
                "selection of row {row}"
            );
        }
        let highlighted = || open.text(&format!("section-{open_row}"), "highlighted");
        assert_eq!(highlighted(), "true", "the open row has no native highlight");
        assert!(open.root.emit(&format!("section-{open_row}"), "pressed"));
        assert!(open.root.emit("sections", "forceActiveFocus"));
        support::settle();
        assert_eq!(highlighted(), "true", "a press cleared the open-row highlight");
        for _ in 0..pages.len() {
            if open.text("sections", "currentIndex") == open_row.to_string() {
                break;
            }
            assert!(open.root.press_key("sections", KEY_DOWN, 0, ""));
            support::settle();
        }
        assert_eq!(open.text("sections", "currentIndex"), open_row.to_string());
        assert_eq!(
            highlighted(),
            "true",
            "keyboard focus changed the open-row highlight"
        );
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("preferences.png");
            assert!(open.root.grab_png(&path), "the window renders to {path:?}");
        }
    }

    /// `.nav-item[aria-current=page]` on KDE: the open row is the accent at 30 % with a 1 px
    /// accent outline, a bold title in the ordinary ink; the Breeze solid fill with white text
    /// is a deviation.
    fn the_open_row_is_the_prototype_accent_tint_with_an_outline() {
        let open = open();
        let row = format!("section-{}", open.page_of(SectionId::Spacing));
        assert!(open.root.emit(&row, "pressed"));
        open.choose(SectionId::Spacing);
        assert_eq!(open.number(&row, "background.border.width"), 1.0);
        let accent = open.text(&row, "background.border.color");
        let fill = open.text(&row, "background.color");
        assert_eq!(
            super::spacing::premultiplied(&fill)[0],
            (0.3_f64 * 255.0).round() as u8,
            "the fill {fill} is not the accent at the selection opacity"
        );
        assert_eq!(fill.trim_start_matches('#')[2..], accent.trim_start_matches('#')[..6]);
        let title = format!("{row}-title");
        assert_eq!(open.text(&title, "font.bold"), "true");
        assert_ne!(
            open.text(&title, "color"),
            open.text(&row, "palette.highlightedText"),
            "the title is drawn in the Breeze white of a solid selection"
        );
    }

    /// A native highlighted delegate begins below its group caption and covers its title.
    fn the_highlight_of_the_open_section_skips_the_group_caption() {
        let open = open();
        let pages = open.state.pages();
        let mut checked = 0;
        for (row, page) in pages.iter().enumerate() {
            if page.group.is_empty() || (row > 0 && pages[row - 1].group == page.group) {
                continue;
            }
            open.choose(page.section);
            let item = format!("section-{row}");
            assert_eq!(open.text(&item, "highlighted"), "true", "row {row} is not open");
            let header = format!("group-header-{}", page.group);
            assert_eq!(open.text(&header, "parent.objectName"), item);
            let caption_end = open.number(&header, "y") + open.number(&header, "height");
            let inset = open.number(&item, "topInset");
            let caption_height = open.number(&item, "captionHeight");
            assert!(
                (inset - caption_height).abs() < 0.5,
                "row {row}: native highlight inset {inset} does not clear caption {caption_height}"
            );
            assert!(
                caption_end <= inset + 0.5,
                "row {row}: caption ends at {caption_end}, past native highlight inset {inset}"
            );
            let title = open.number(&item, "contentItem.y");
            let title_end = title + open.number(&item, "contentItem.height");
            assert!(
                inset <= title + 0.5 && title_end <= open.number(&item, "height") + 0.5,
                "row {row}: native highlight inset {inset} misses title {title}..{title_end}"
            );
            checked += 1;
        }
        assert!(checked >= 2, "{checked} group captions in the sidebar");
    }


    /// The sidebar lists the sections in the order of the shared table, and the last group draws
    /// no caption.
    fn the_sidebar_follows_the_shared_section_order() {
        let open = open();
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let pages = open.state.pages();
        assert_eq!(pages.len(), SectionId::all().len());
        for (position, section) in SectionId::all().iter().copied().enumerate() {
            assert_eq!(pages[position].section, section, "page {position}");
            assert_eq!(
                open.text(&format!("section-{position}-title"), "text"),
                section.title(&localizer),
                "sidebar row {position}"
            );
        }
        assert!(
            pages.last().is_some_and(|page| page.group.is_empty()),
            "the last group has a title"
        );
        // The footer group (About, Support) is the last and draws no caption; every group before
        // it does.
        let footer = pages
            .iter()
            .position(|page| page.group.is_empty())
            .expect("the sidebar has a footer group");
        assert!(
            pages[footer..].iter().all(|page| page.group.is_empty()),
            "the footer group has a title"
        );
        assert!(
            pages[..footer].iter().all(|page| !page.group.is_empty()),
            "a group before the footer has no title"
        );
        // The list builds a section item for the untitled last group and shows it itself, so
        // `visible` cannot tell: no caption is a caption without text and without height.
        if let Some(height) = open.root.text_of("group-header-", "height") {
            assert_eq!(
                height.parse::<f64>().unwrap(),
                0.0,
                "the untitled group draws a caption"
            );
        }
        assert_eq!(
            open.root
                .text_of("group-header-", "text")
                .unwrap_or_default(),
            "",
            "the untitled group draws a caption"
        );
    }

    /// The caption of a group is the catalog's text: no capitals
    /// forced and no rule beside it.
    fn group_captions_keep_their_case() {
        let open = open();
        let mut seen = 0;
        for page in open
            .state
            .pages()
            .iter()
            .filter(|page| !page.group.is_empty())
        {
            let header = format!("group-header-{}", page.group);
            if let Some(text) = open.root.text_of(&header, "text") {
                assert_eq!(text, page.group, "{header}");
                seen += 1;
            }
        }
        assert!(seen > 0, "the sidebar draws no group caption");
    }

    /// The sidebar draws the core's navigation rows: each caption on the first section of
    /// its group and the line over the untitled last group (About), over its title. The line
    /// takes no focus.
    fn the_sidebar_draws_the_core_navigation_rows() {
        use tessera_ui_test_support::conformance::{
            RealizedNavRow, assert_navigation_rows_match,
        };
        let open = open();
        let pages = open.state.pages();
        let mut realized = Vec::new();
        for (position, page) in pages.iter().enumerate() {
            let row = format!("section-{position}");
            let header = format!("group-header-{}", page.group);
            if open.root.text_of(&header, "parent.objectName").as_deref() == Some(row.as_str()) {
                realized.push(RealizedNavRow::Caption(open.text(&header, "text")));
            }
            if open.root.text_of("group-separator", "parent.objectName").as_deref()
                == Some(row.as_str())
            {
                assert_eq!(open.text("group-separator", "visible"), "true");
                assert_eq!(open.text("group-separator", "activeFocusOnTab"), "false");
                assert!(
                    open.number("group-separator", "y") + open.number("group-separator", "height")
                        <= open.number(&row, "topPadding") + 0.5,
                    "the line overlaps the content of its section"
                );
                realized.push(RealizedNavRow::Separator);
            }
            realized.push(RealizedNavRow::Item(page.section));
        }
        let offered: Vec<SectionId> = pages.iter().map(|page| page.section).collect();
        assert_navigation_rows_match(
            &offered,
            &tessera_i18n::Localizer::with_locale("en"),
            &realized,
        );
        assert!(realized.contains(&RealizedNavRow::Separator));
    }

    /// The line over About has the thickness, the distances and the insets the core declares.
    /// The distance above is measured from the row's own box: the style keeps a margin under
    /// the painted row.
    fn the_sidebar_line_stands_above_about_in_the_core_geometry() {
        let open = open();
        let drawn = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Kde);
        let line = drawn.sidebar_separator;
        let about = open
            .state
            .pages()
            .iter()
            .position(|page| page.section == SectionId::About)
            .expect("the sidebar offers About");
        let rect = |name: &str| {
            open.root
                .item_rect(name)
                .unwrap_or_else(|| panic!("the sidebar draws no {name}"))
        };
        let above = rect(&format!("section-{}", about - 1));
        let item = rect(&format!("section-{about}"));
        let row = rect(&format!("section-{about}-row"));
        let [x, y, width, height] = rect("group-separator");
        for (what, found, wanted) in [
            ("thickness", height, line.thickness),
            ("distance to the row above", y - (above[1] + above[3]), line.gap_above),
            ("distance to the row below", row[1] - (y + height), line.gap_below),
            ("inset at the start", x - item[0], line.inset),
            ("inset at the end", item[0] + item[2] - (x + width), line.inset),
        ] {
            assert!(
                (found - f64::from(wanted)).abs() <= 0.5,
                "{what}: {found}, the core declares {wanted}; line at {:?}, row at {row:?}",
                [x, y, width, height]
            );
        }
        keep_both_schemes(open.root, "sidebar-line");
    }

    /// `tessera --preferences` run again on an open window replaces the state and refreshes
    /// the window: the captions stay with their groups, once and again.
    fn the_group_captions_keep_their_place_after_a_refresh() {
        let open = open();
        assert_captions_in_model_order(&open, "fresh window");
        for round in 1..=3 {
            bridge::announce(bridge::Announcement::Refresh);
            support::settle();
            assert_captions_in_model_order(&open, &format!("refresh {round}"));
        }
    }

    /// `tessera --preferences` run again after the layouts were restored: the runtime swaps in a
    /// state built from the session, refreshes the window and shows About. The captions stay
    /// with their groups and the last group has none.
    fn the_group_captions_survive_a_restore_and_a_second_open() {
        let open = open();
        let about = open.page_of(SectionId::About);
        for round in 1..=(2 * SectionId::all().len()) {
            assert!(open.root.invoke_text(
                "selectSection",
                "",
                i32::try_from(round % SectionId::all().len()).unwrap()
            ));
            support::settle();
            // The restore reloads the window, and `tessera --preferences` reloads it again
            // before the first rebuild has been laid out.
            for _ in 0..2 {
                let session = OpenWindow::builder().locale("en").session();
                session.register(&session.state());
                bridge::announce(bridge::Announcement::Refresh);
                support::settle();
            }
            assert!(
                open.root
                    .invoke_text("selectSection", "", i32::try_from(about).unwrap())
            );
            assert!(open.root.invoke("present"));
            support::settle();
            let when = format!("second open {round}");
            assert_captions_in_model_order(&open, &when);
            let pages = open.state.pages();
            let group = |section: SectionId| pages[open.page_of(section)].group.clone();
            let (tessera, organisation, input) = (
                group(SectionId::Application),
                group(SectionId::Session),
                group(SectionId::Shortcuts),
            );
            for section in [SectionId::Layouts, SectionId::Rules, SectionId::Spacing] {
                assert_eq!(organisation, group(section), "{when}: {section:?}");
            }
            assert_eq!(input, group(SectionId::Mouse), "{when}");
            let headers = [&tessera, &organisation, &input];
            for (i, header) in headers.iter().enumerate() {
                assert!(
                    !headers[i + 1..].contains(header),
                    "{when}: headers repeat"
                );
            }
            assert!(pages[about].group.is_empty(), "{when}: About has a caption");
        }
    }

    fn only_the_sections_that_have_a_panel_offer_it() {
        let open = open();
        let mut offered = 0;
        for page in open.state.pages() {
            open.choose(page.section);
            let expected = panel_of(page.section);
            let visible = open.root.text_of(OPEN_PANEL, "visible");
            match expected {
                // An inline panel is the page's own cards: no button opens it.
                Some(panel) if panel.inline() => {
                    assert_ne!(visible.as_deref(), Some("true"));
                    assert_eq!(open.panel().as_deref(), Some(panel.component()));
                    offered += 1;
                }
                Some(panel) => {
                    assert_eq!(
                        visible.as_deref(),
                        Some("true"),
                        "the {:?} page does not offer its panel",
                        page.section
                    );
                    // The label is the catalog's text for the panel, not its id.
                    let label = open.text(OPEN_PANEL, "text");
                    assert_eq!(label, open.state.text(panel.title_id()));
                    assert_ne!(label, panel.title_id());
                    offered += 1;
                }
                None => assert_ne!(
                    visible.as_deref(),
                    Some("true"),
                    "the {:?} page offers a panel it does not have",
                    page.section
                ),
            }
        }
        assert_eq!(offered, Panel::ALL.len(), "a panel was never offered");
    }

    /// Every sidebar icon, the pictograms the application ships and the standard ones, resolves
    /// with `QT_QPA_PLATFORMTHEME=generic`, where only the icon theme the host has is searched,
    /// from an icon theme: under Plasma, Kirigami asks KDE's icon loader, which searches themes
    /// only, so an icon the host has not installed draws as a filled square.
    fn every_section_icon_resolves_under_the_generic_platform_theme() {
        for section in SectionId::all().iter().copied() {
            let icon = section.icon_name();
            assert!(
                shim::icon_resolves(icon),
                "{section:?}: Qt cannot find {icon}"
            );
        }
    }

    /// A screen reader presses a row, or puts the focus on it and the person presses Return.
    fn a_screen_reader_opens_a_row_by_a_press_and_by_focus_and_return() {
        let open = open();
        let row = |section| {
            let sections = open.app().sections();
            let at = sections.iter().position(|id| *id == section);
            format!("section-{}", at.expect("the sidebar lists the section"))
        };
        assert!(open.root.accessible_press(&row(SectionId::Spacing)), "the row offers a press");
        support::until(|| open.app().controller().shown() == SectionId::Spacing);
        assert_eq!(open.app().controller().shown(), SectionId::Spacing);

        assert!(open.root.emit(&row(SectionId::Mouse), "forceActiveFocus"));
        support::settle();
        assert_eq!(open.app().controller().shown(), SectionId::Spacing, "the focus opens nothing");
        assert!(open.root.press_key("", KEY_RETURN, 0, "\r"));
        support::until(|| open.app().controller().shown() == SectionId::Mouse);
        assert_eq!(open.app().controller().shown(), SectionId::Mouse);
    }

    fn every_rich_panel_opens_over_its_section_from_the_sidebar() {
        for panel in Panel::ALL {
            let open = open();
            open.choose(panel.section());
            if !panel.inline() {
                assert_eq!(
                    open.panel(),
                    None,
                    "{panel:?} is open before the reader asked for it"
                );
                open.open_panel(panel);
            }
            assert_eq!(
                open.panel().as_deref(),
                Some(panel.component()),
                "the window did not reach {}",
                panel.component()
            );
            assert_eq!(
                open.text(PANEL, "visible"),
                "true",
                "{} is loaded but not shown",
                panel.component()
            );
            let width: f64 = open.text(PANEL, "width").parse().unwrap();
            assert!(width > 0.0, "{} has no width", panel.component());
        }
    }

    fn the_rules_page_is_its_panel_without_a_back_button() {
        let open = open();
        open.choose(SectionId::Rules);
        let page = open.page_of(SectionId::Rules);
        assert_eq!(open.panel().as_deref(), Some(Panel::Rules.component()));
        // The panel is the page: no button opens it, none leaves it, the generic rows are gone.
        assert_ne!(
            open.root.text_of(OPEN_PANEL, "visible").as_deref(),
            Some("true")
        );
        assert_ne!(open.root.text_of(BACK, "visible").as_deref(), Some("true"));
        assert_eq!(open.text("page", "visible"), "false");
        // The heading of the page stays: the title is the rules section's own.
        assert_eq!(
            open.text("page-title", "text"),
            open.state.pages()[page].title
        );
        assert_eq!(open.text("page-title", "visible"), "true");
        // The panel draws the whole page from the rules tree, the group of the other windows
        // included, at the end: no generic row is left to draw.
        assert_eq!(open.text("rules-others", "visible"), "true");
        assert_eq!(
            open.text("rules-others-title", "text"),
            open.state.text("ui-rules-others-title")
        );
    }

    /// The new-rule button is in the page header, right of the title, in the wide window and
    /// under the description in the compact one; one control either way opens the editor.
    fn the_new_rule_button_is_in_the_header_and_opens_the_editor() {
        let open = open();
        open.choose(SectionId::Rules);
        for compact in ["0", "2000"] {
            assert!(open.root.set_text("preferences", "compactWidth", compact));
            support::settle();
            assert_eq!(
                open.root
                    .count_buttons("", &open.state.text("ui-rules-new")),
                1,
                "the rules page offers New rule more than once in compact mode {compact}"
            );
            assert_eq!(
                open.text("rules-new", "visible"),
                "true",
                "compact {compact}"
            );
            assert_eq!(
                open.text("rules-new", "text"),
                open.state.text("ui-rules-new")
            );
            open.click("rules-new", "the rules page has no New rule button");
            assert_eq!(open.text("rules-editor", "visible"), "true", "compact {compact}");
            open.click("rules-cancel", "the editor has no Cancel");
            assert_eq!(open.text("rules-editor", "visible"), "false", "compact {compact}");
        }
    }

    fn another_section_closes_the_open_panel() {
        let open = open();
        open.choose(SectionId::Rules);
        assert_eq!(open.panel().as_deref(), Some(Panel::Rules.component()));

        open.choose(SectionId::Spacing);
        assert_eq!(
            open.panel().as_deref(),
            Some(tessera_ui_qt::preferences::navigation::SETTINGS_COMPONENT),
            "the panel stayed over another section"
        );
        let page = open.page_of(SectionId::Spacing);
        assert_eq!(
            open.text("page-title", "text"),
            open.state.pages()[page].title
        );
        assert_eq!(open.text("page-title", "visible"), "true");
    }

    /// An order to open a page that waited in the queue while the reader went elsewhere: the
    /// window stays on the page the reader chose, and its panel does not take the controller
    /// back to the old page.
    fn a_late_order_for_a_page_left_since_does_not_move_the_window() {
        let open = open();
        open.choose(SectionId::Rules);
        open.choose(SectionId::About);
        let about = open.page_of(SectionId::About).to_string();
        bridge::announce(bridge::Announcement::OpenSection(
            i32::try_from(open.page_of(SectionId::Rules)).unwrap(),
        ));
        for _ in 0..5 {
            support::settle();
            assert_eq!(
                open.text("preferences", "section"),
                about,
                "the window went back to a page the reader left"
            );
            assert_eq!(
                open.panel().as_deref(),
                Some("AboutPanel"),
                "the panel of a page the reader left came back"
            );
        }
    }

    fn leaving_the_rules_panel_ends_a_running_pick() {
        let picker = ScriptedPicker::waiting();
        let open = builder().picker(&picker).open();
        open.choose(SectionId::Rules);
        open.click("rules-new", "the rules page has no way to open the editor");
        open.click("rules-pick", "the editor has no pick by click");
        assert!(picker.running(), "the pick did not start");

        open.choose(SectionId::Spacing);
        assert!(
            support::until(|| picker.cancelled()),
            "the rules page left the screen: its pick is still armed"
        );
    }

    fn a_search_answer_leaves_the_panel_for_the_control_it_names() {
        let open = open();
        open.choose(SectionId::Rules);
        assert_eq!(open.panel().as_deref(), Some(Panel::Rules.component()));

        // What the sidebar's search does: the section and the control to scroll to.
        let page = open.page_of(SectionId::About);
        let index = i32::try_from(page).unwrap();
        assert!(
            open.root
                .invoke_text("selectSection", "debug.show-info", index)
        );
        support::settle();
        // The About page is its own cards; the answer unfolds the log group the switch is in.
        assert_eq!(
            open.panel().as_deref(),
            Some("AboutPanel"),
            "the answer left the rules panel over the page"
        );
        assert_eq!(open.text("page-title", "visible"), "true");
        assert_eq!(open.text("diag-log", "collapsed"), "false");
        assert_eq!(open.text("diag-log-rows", "visible"), "true");
    }

    /// A search answer for a control in a folded About group scrolls the page to the group's
    /// fold: unfolding the group alone leaves the fold below the view.
    fn a_search_answer_on_the_about_page_scrolls_its_group_into_view() {
        let open = open();
        let page = i32::try_from(open.page_of(SectionId::About)).unwrap();
        for (anchor, card) in [
            ("debug.show-info", "diag-log"),
            ("about.license-view", "about-license-toggle"),
        ] {
            // Each answer opens the page afresh, as one chosen from another section does.
            open.choose(SectionId::Application);
            assert!(
                open.root.invoke_text("selectSection", anchor, page),
                "{anchor}"
            );
            let shown = || {
                let (top, height) = open.about_card_in_view(card);
                (0.0..height).contains(&top)
            };
            if !support::until(shown) {
                let (top, height) = open.about_card_in_view(card);
                panic!("{anchor}: `{card}` starts at {top}, outside the view of height {height}");
            }
        }
    }

    /// A card that the page hides while the view sits at its end pulls the view up to the new
    /// end (Flickable's fixup), which is not the reader scrolling: the view keeps following the
    /// revealed card, so a group unfolded above it afterwards leaves the card in view.
    fn a_page_that_shrinks_at_its_end_keeps_following_the_revealed_card() {
        let open = open();
        let page = i32::try_from(open.page_of(SectionId::About)).unwrap();
        let card = "diag-log";
        assert!(
            open.root
                .invoke_text("selectSection", "debug.show-info", page)
        );
        let number =
            |object: &str, property: &str| -> f64 { open.text(object, property).parse().unwrap() };
        let at_end = || {
            number(ABOUT_VIEW, "contentY")
                == (number(ABOUT_VIEW, "contentHeight") - number(ABOUT_VIEW, "height")).max(0.0)
        };
        // Copying shows the confirmation above the card (once the page is loaded); `reload`
        // (a refresh of the window) hides it.
        assert!(support::until(|| open.root.emit("about-copy", "clicked")));
        assert!(support::until(|| open.text("about-status", "visible") == "true"));
        assert!(
            support::until(|| at_end() && open.about_top(card) > 0.0),
            "the revealed log card does not end the page"
        );
        bridge::announce(bridge::Announcement::Refresh);
        support::settle();

        // Two groups above the card unfold: the card moves down, and only a following view
        // keeps it shown.
        assert!(open.root.set_text("diag-details", "collapsed", "false"));
        assert!(open.root.set_text("diag-recovery", "collapsed", "false"));
        // They lay out at the next polish: until then the card has not moved.
        support::settle();
        let shown = || {
            let (top, height) = open.about_card_in_view(card);
            (0.0..height).contains(&top)
        };
        if !support::until(shown) {
            let (top, height) = open.about_card_in_view(card);
            panic!("`{card}` starts at {top}, outside the view of height {height}");
        }
    }

    /// Only the Flickable's own fixup of a resize is ignored: a reader who scrolls the view to
    /// exactly the end (Page Down, the bar dragged to the end) lets go of the revealed card, so
    /// a group unfolded above it afterwards does not pull the view back to the card.
    fn a_reader_who_scrolls_to_the_end_lets_go_of_the_revealed_card() {
        let open = open();
        let page = i32::try_from(open.page_of(SectionId::About)).unwrap();
        let card = "diag-recovery";
        assert!(
            open.root
                .invoke_text("selectSection", tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS, page)
        );
        let number =
            |object: &str, property: &str| -> f64 { open.text(object, property).parse().unwrap() };
        let end = || (number(ABOUT_VIEW, "contentHeight") - number(ABOUT_VIEW, "height")).max(0.0);
        // The recovery fold is followed by the log group and the license: a long log under it
        // makes what lies below the fold taller than the view, so the view can rest on the
        // fold with the end of the page still below it.
        assert!(open.root.set_text("diag-log", "collapsed", "false"));
        assert!(
            open.root
                .set_text("diag-log-rows", "implicitHeight", "3000")
        );
        // The fold's place on the page is read from its own y plus the card's: the card's
        // border and padding may add a pixel or two, which is not the view missing the fold.
        assert!(
            support::until(|| {
                let top = number(ABOUT_VIEW, "contentY");
                (top - open.about_top(card)).abs() < 3.0 && top < end() - 1.0
            }),
            "the view does not rest on the revealed card above the end of the page: \
         contentY {} fold {} end {}",
            number(ABOUT_VIEW, "contentY"),
            open.about_top(card),
            end()
        );

        // The page is at rest when the reader scrolls straight to its end.
        support::settle();
        let reached = end();
        assert!(
            open.root
                .set_text(ABOUT_VIEW, "contentY", &reached.to_string())
        );
        support::settle();

        // A group above the card unfolds: a view that still follows the card moves to it.
        assert!(open.root.set_text("diag-details", "collapsed", "false"));
        support::settle();
        support::settle();
        assert_eq!(
            number(ABOUT_VIEW, "contentY"),
            reached,
            "the view went back to the card after the reader scrolled to the end"
        );
    }

    /// The base combinations are under every filter (folded), so a search answer for them
    /// leaves the Shortcuts page on the main shortcuts.
    fn a_search_answer_for_the_base_combinations_keeps_the_main_shortcuts() {
        let open = open();
        let page = open.page_of(SectionId::Shortcuts);
        let index = i32::try_from(page).unwrap();
        assert!(
            open.root
                .invoke_text("selectSection", "shortcuts.modifier-group", index)
        );
        support::settle();
        assert!(
            support::until(|| open.root.type_of("shortcuts-group-primary").is_some()),
            "the Shortcuts page never loaded"
        );
        assert_eq!(open.text("shortcuts-group-primary", "checked"), "true");
    }
}
