// SPDX-License-Identifier: GPL-3.0-or-later
//! The redesigned preference pages (Areas and windows, Rules with its editor, Layouts with the
//! "Where to use" table, Shortcuts under the All filter with the base combinations, About and
//! diagnostics with the hidden controls) loaded for real by the QML
//! engine, offscreen, and walked item by item at the window's fixed width in the longest locales:
//! no text is cut apart from application names whose labels explicitly elide, no view scrolls
//! sideways, and every visible control has a name a screen reader reads.
//!
//! What this does not prove: widths under the fonts of a live Plasma session (the offscreen
//! platform measures with the host's fallback fonts), and what Orca reads on a real desktop.

use crate::support;
use crate::support::fixtures::{KEY_ESCAPE, OpenWindow, Probe, diagnostic_summary};
use std::rc::Rc;
use tessera_core::layout::LayoutId;
use tessera_settings::FloatingBundle;
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::{
    DiagnosticSummary, OpenWindowRow, OpenWindows, PreferencesChange, WindowPlacement,
    WorkspaceAssignmentRow, WorkspaceLayoutRow,
};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::view_model::UiModel;

/// The window in `locale` over a session that fills every new page: two areas with a window
/// on the first, an exception and two area rules, and a hidden control.
fn window(locale: &'static str) -> OpenWindow {
    window_on(locale, &[])
}

/// [`window`] with `outputs` as the connected monitors.
fn window_on(locale: &'static str, outputs: &[&str]) -> OpenWindow {
    let mut model = UiModel::for_locale(locale).preferences;
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.outputs = outputs.iter().map(|name| (*name).to_owned()).collect();
    model.workspace_layout_rows = (0..2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Workspace {}", workspace + 1),
            layout: tessera_core::layout::LayoutId::Tall,
        })
        .collect();
    model.floating.applications = vec![FloatingBundle {
        bundle_id: "org.mozilla.firefox".to_owned(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }];
    model.workspace_assignment_rows = [("org.gnome.Terminal", 0), ("org.gnome.Calculator", 1)]
        .into_iter()
        .map(|(app, workspace)| WorkspaceAssignmentRow {
            id: app.to_owned(),
            window_titles: Vec::new(),
            workspace,
            enabled: true,
        })
        .collect();
    model.debug.diagnostic_summary = Some(DiagnosticSummary {
        outputs: vec!["Virtual-0".to_owned()],
        ..diagnostic_summary(&model, 1)
    });
    // Capabilities the About page lists as hidden (a control that is no capability has no row).
    for (id, reason) in [
        (
            tessera_ui::preferences::edit::ControlId::LayoutHudSpace.id(),
            "not on this system",
        ),
        ("rules.click-picker", "no picker here"),
    ] {
        model
            .general
            .unavailable
            .insert(id.to_owned(), reason.to_owned());
    }
    let windows = OpenWindows::Listed(vec![OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class("org.mozilla.firefox"),
        app_name: None,
        size: None,
        app: "org.mozilla.firefox".to_owned(),
        instance: String::new(),
        title: Some("Docs".to_owned()),
        placement: Some(WindowPlacement {
            output: None,
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(11), 0)
        }),
        workspace: Some(0),
    }]);
    OpenWindow::builder()
        .locale(locale)
        .model(model)
        .windows(windows)
        .open()
}

/// Clicks `object` when the window has it; whether it had.
fn click(open: &OpenWindow, object: &str) -> bool {
    let clicked = open.root.emit(object, "clicked");
    support::settle();
    clicked
}

/// Shows each new page in turn, with what opens on it (the rules editor, the All filter,
/// the log group of About), and calls `check` with what is on screen.
fn each_new_page(open: &OpenWindow, check: impl Fn(&str)) {
    for section in [
        SectionId::Session,
        SectionId::Rules,
        SectionId::Layouts,
        SectionId::Shortcuts,
        SectionId::About,
    ] {
        let page = open
            .state
            .pages()
            .iter()
            .position(|page| page.section == section)
            .unwrap_or_else(|| panic!("no {section:?} page"));
        assert!(
            open.root
                .invoke_text("selectSection", "", i32::try_from(page).unwrap())
        );
        support::settle();
        check(&format!("{section:?}"));
        match section {
            SectionId::Rules => {
                // The rules page is its panel: nothing opens it.
                check("the rules panel");
                assert!(click(open, "rules-new"), "the rules panel has no New rule");
                check("the rule editor");
            }
            SectionId::Shortcuts => {
                assert!(click(open, "shortcuts-group-all"));
                check("Shortcuts under All");
            }
            SectionId::About => {
                assert!(click(open, "diag-log"), "About has no log group");
                check("About with its log group open");
            }
            _ => {}
        }
    }
}

crate::support::qt_tests! {
    /// Areas and windows, Rules, Layouts, Shortcuts (All), About and diagnostics at
    /// the window's fixed width, in German and Russian: no text is cut except an application
    /// name whose label explicitly elides; no sideways scroll, and long text does not widen it.
    fn the_new_pages_fit_the_fixed_width_in_the_longest_locale() {
        for locale in ["de", "ru"] {
            let open = window(locale);
            let width = || open.root.text_of("preferences", "width");
            let fixed = width().expect("the window has a width");
            each_new_page(&open, |page| {
                let cut = open.root.cut_items().expect("the root is a window");
                // Application names may be arbitrary identifiers. Their labels explicitly
                // elide those values to keep the row within the fixed width.
                let unexpected: Vec<_> = cut
                    .iter()
                    .filter(|item| !item.contains("in areas-window-app-"))
                    .collect();
                assert!(
                    unexpected.is_empty(),
                    "{locale}, {page}, at {fixed} px:\n{}",
                    unexpected.iter().map(|item| item.as_str()).collect::<Vec<_>>().join("\n")
                );
                assert_eq!(width().as_deref(), Some(fixed.as_str()), "{locale}, {page}");
            });
        }

        // The compact page uses distinct inline and top insets, and wraps long titles.
        for locale in ["de", "ru"] {
            let open = window(locale);
            assert!(open.root.set_text("preferences", "compactWidth", "2000"));
            support::settle();
            let at = |property: &str| open.root.text_of("page-header", property);
            let number = |property: &str| -> f64 { at(property).unwrap().parse().unwrap() };
            let inset: f64 = open
                .root
                .text_of("preferences", "pageInset")
                .unwrap()
                .parse()
                .unwrap();
            // The compact relayout of a window under load can come after the fixed settle.
            support::until(|| (number("x") - inset).abs() < 0.5);
            let column: f64 = open
                .root
                .text_of("page-column", "width")
                .unwrap()
                .parse()
                .unwrap();
            // The prototype's compact page uses 16 px above the header and the compact inset at its sides.
            let (left, right) = (number("x"), column - number("x") - number("width"));
            assert!(
                (left - inset).abs() < 0.5 && (right - inset).abs() < 0.5,
                "{locale}: left margin {left}, right margin {right}, the tree gives {inset}"
            );
            assert!(
                (number("y") - 16.0).abs() < 0.5,
                "{locale}: top margin {}, expected 16 px",
                number("y")
            );
            each_new_page(&open, |page| {
                assert_eq!(
                    open.root.text_of("page-title", "truncated").as_deref(),
                    Some("false"),
                    "{locale}, {page}: the compact title is cut"
                );
            });
        }
    }

    /// At the fixed width the window is not compact and every panel keeps wide
    /// form: an area's window, its Move to and its rule button on one line, a rule's buttons
    /// beside its sentence.
    fn the_new_pages_keep_the_wide_form_at_the_fixed_width() {
        let open = window("de");
        assert_eq!(
            open.root.text_of("preferences", "compact").as_deref(),
            Some("false")
        );
        let seen = std::cell::RefCell::new(Vec::new());
        each_new_page(&open, |page| {
            let rules = ["exceptions", "areas"].iter().find_map(|group| {
                (0..4).find_map(|position| {
                    open.root
                        .text_of(&format!("rules-{group}-grid-{position}"), "columns")
                })
            });
            for (form, columns, wide) in [
                ("areas", open.root.text_of("areas-row-11", "columns"), "3"),
                ("rules", rules, "2"),
            ] {
                if let Some(columns) = columns {
                    assert_eq!(columns, wide, "{page}: the {form} form is stacked");
                    seen.borrow_mut().push(form);
                }
            }
        });
        let seen = seen.into_inner();
        for form in ["areas", "rules"] {
            assert!(
                seen.contains(&form),
                "no page showed the {form} form: {seen:?}"
            );
        }
    }

    /// The Layouts page draws its "Where to use" card itself (heading, memory switch, table) and
    /// the main-pane controls, so the rows of the page leave that group, its switch, the area
    /// rows and the two main-pane controls out.
    fn the_layouts_page_shows_where_to_use_once() {
        let open = window("en");
        let where_title = open.state.text("ui-layouts-where-title");
        let doubled: Vec<String> = open
            .state
            .rows_of(open.page_of(SectionId::Layouts))
            .iter()
            .map(|row| row.data())
            .filter(|data| {
                (data.kind == NodeKind::Group && data.title == where_title)
                    || data.anchor.as_deref().is_some_and(|anchor| {
                        anchor == ControlId::PerWorkspaceLayouts.id()
                            || anchor == ControlId::MainPaneCount.id()
                            || anchor == ControlId::MainPaneRatio.id()
                            || tessera_ui::view_model::is_workspace_row(anchor)
                    })
            })
            .map(|data| format!("{:?} {} {:?}", data.kind, data.title, data.anchor))
            .collect();
        assert!(
            doubled.is_empty(),
            "the page rows repeat the Where to use card:\n{}",
            doubled.join("\n")
        );
    }

    /// With two monitors the one-layout-per-monitor switch (`session.arrangement`) is drawn once,
    /// by the Where to use card under its heading; the page's own rows leave it out so it is
    /// not orphaned. With one monitor the card does not offer it.
    fn the_arrangement_switch_sits_once_in_the_where_to_use_card() {
        let show_layouts = |open: &OpenWindow| {
            let page = open
                .state
                .pages()
                .iter()
                .position(|page| page.section == SectionId::Layouts)
                .expect("a Layouts page");
            assert!(
                open.root
                    .invoke_text("selectSection", "", i32::try_from(page).unwrap())
            );
            support::settle();
            let rows = open
                .state
                .rows_of(page)
                .iter()
                .filter(|row| row.data().anchor.as_deref() == Some(ControlId::Arrangement.id()))
                .count();
            assert_eq!(rows, 0, "the page rows repeat the Arrangement switch");
        };
        let two = window_on("en", &["DP-1", "HDMI-1"]);
        show_layouts(&two);
        let switch = "layouts-switch-session.arrangement";
        assert_eq!(two.root.text_of(switch, "visible").as_deref(), Some("true"));
        // The label is a text beside the switch, as row.
        assert_eq!(
            two.root.text_of("layouts-switch-session.arrangement-label", "text"),
            Some(format!("{}:", two.state.text("ui-label-independent-per-output")))
        );
        let one = window_on("en", &["DP-1"]);
        show_layouts(&one);
        assert_eq!(
            one.root.text_of(switch, "visible"),
            None,
            "the tree has no switch for one monitor, so nothing is drawn"
        );
    }

    /// Every visible control of the new pages (area cards, Move to, rule rows and their order
    /// buttons, the editor, the cycle, the Where to use table, the base combination and tool
    /// boxes, the hidden controls of About) has a name a screen reader reads.
    fn every_new_control_has_a_name() {
        let open = window("en");
        each_new_page(&open, |page| {
            let unnamed = open.root.unnamed_controls().expect("the root is a window");
            assert!(
                unnamed.is_empty(),
                "{page} has unnamed controls:\n{}",
                unnamed.join("\n")
            );
        });
    }

    /// The window header owns the organization switch, so the Application page opens on its
    /// first group and the search still offers the header switch.
    fn the_application_page_has_no_organize_row() {
        let open = window("en");
        let page = open.show(SectionId::Application);
        assert!(open.state.row_of(page, "application.tiling").is_none());
        let rows = &open.state.rows_of(page);
        assert_eq!(rows[0].data().kind, NodeKind::Group);
        tessera_ui_test_support::conformance::assert_tiling_search_hits_header(
            |query| {
                open.app()
                    .search(query)
                    .into_iter()
                    .map(|hit| hit.anchor)
                    .collect()
            },
            &open.state.localizer(),
        );
    }

    /// Refresh reads the current session again and confirms it beside the session facts.
    fn the_session_refresh_reads_the_snapshot() {
        let reads = Rc::new(std::cell::Cell::new(0));
        let snapshots = Rc::clone(&reads);
        // The card of the session holds the facts of a snapshot: without one the page draws none.
        let open = OpenWindow::builder()
            .edit(|model| model.debug.diagnostic_summary = Some(diagnostic_summary(model, 1)))
            .live(move |_| snapshots.set(snapshots.get() + 1))
            .locale("en")
            .open();
        open.show(SectionId::About);
        assert_eq!(
            open.root.text_of("diag-refresh", "text"),
            Some(open.state.text("ui-debug-refresh"))
        );
        assert_eq!(open.text("about-status", "visible"), "false");
        let before = reads.get();
        assert!(click(&open, "diag-refresh"));
        assert!(
            reads.get() > before,
            "refresh must read the current snapshot"
        );
        assert_eq!(open.text("about-status", "visible"), "true");
        assert_eq!(
            open.text("about-status", "text"),
            open.state.text("ui-debug-refreshed")
        );
        assert!(
            open.root
                .text_of("diag-session-heading-rule", "width")
                .is_some_and(|width| width.parse::<f64>().unwrap() > 0.0)
        );
        let y = |object| open.text(object, "y").parse::<f64>().unwrap();
        assert!(y("diag-session-heading") < y("diag-session"));
    }

    /// The windows row is the snapshot's count alone, in any locale.
    fn the_windows_row_is_the_bare_count() {
        for locale in ["pt-BR", "ja"] {
            let open = window(locale);
            open.show(SectionId::About);
            assert_eq!(open.text("diag-windows", "visible"), "true");
            assert_eq!(open.text("diag-windows", "text"), "1", "{locale}");
        }
    }

    /// The Session card of About and diagnostics: labels do not overlap their values and share
    /// one x column.
    fn the_session_card_keeps_its_labels_apart_in_one_column() {
        let open = window("pt-BR");
        open.show(SectionId::About);
        let mut columns = Vec::new();
        for (label, value) in [
            ("diag-layout-label", "diag-layout"),
            ("diag-monitors-label", "diag-monitors"),
            ("diag-windows-label", "diag-windows"),
        ] {
            if open.text(value, "visible") != "true" {
                continue;
            }
            let (name, shown) = (open.text(label, "text"), open.text(value, "text"));
            assert!(
                open.number(label, "x") + open.number(label, "width") <= open.number(value, "x"),
                "{label} overlaps its value"
            );
            assert!(
                !shown.contains(&name),
                "{value} repeats its label {name:?}: {shown:?}"
            );
            if value == "diag-windows" {
                assert!(
                    shown.chars().all(|c| c.is_ascii_digit()),
                    "the windows value is the count alone: {shown:?}"
                );
            }
            let x = open.number(label, "x");
            columns.push(x);
        }
        let y = |object| open.corner(object)[1];
        assert!(
            y("diag-refresh")
                >= y("diag-session-heading") + open.number("diag-session-heading", "height"),
            "Refresh shares the Session title's line"
        );
        assert!(columns.len() >= 2, "the Session card shows too few rows");
        assert!(
            columns
                .windows(2)
                .all(|pair| (pair[0] - pair[1]).abs() < 0.5),
            "the Session labels do not share a column: {columns:?}"
        );
        assert!(
            columns[0] < 40.0,
            "the Session labels are not at the card's left edge: {columns:?}"
        );
    }

    /// Scrolled to its end, About and diagnostics shows its last card (Help, ending in the
    /// License row) whole, with room under it.
    fn the_license_row_is_reachable_at_the_end_of_about() {
        let open = window("pt-BR");
        open.show(SectionId::About);
        let view = "about-view";
        let height = open.number(view, "height");
        let content = open.number(view, "contentHeight");
        assert!(content > height, "About does not scroll in this window");
        assert!(
            open.root
                .set_text(view, "contentY", &(content - height).to_string())
        );
        support::settle();
        let top = open.number(view, "contentY");
        assert!(
            (top + height - content).abs() < 1.0,
            "the view cannot reach the end: contentY {top}, content {content}, view {height}"
        );
        let help = open.number("diag-help-card", "y") + open.number("diag-help-card", "height");
        assert!(
            help + 4.0 <= content,
            "the License row ends at {help} of {content} px: no room under it"
        );
        assert_eq!(open.text("about-license-toggle", "visible"), "true");
    }

    /// In an 800 px window (what the offscreen work area allows; the default 1120 px window needs
    /// a screen of its own, see `x11::capped_window`) the main-pane controls of Layouts stay
    /// inside their card, which stays inside the panel.
    fn the_main_pane_controls_stay_inside_their_card_at_800_px() {
        let open = window("pt-BR");
        assert!(open.root.set_text("preferences", "fixedWidth", "800"));
        open.show(SectionId::Layouts);
        let width = open.text("preferences", "width");
        assert_eq!(width, "800", "the window is {width} px wide, not 800");
        support::assert_card_inside_panel(&open.root, "window 800 px");
    }

    /// The Areas page of the window lists the windows by area, offers the one-step Move to for
    /// the selection and sends the layout chosen on a card as the change of that area.
    fn the_areas_page_lists_windows_by_area_and_moves_the_selection() {
        let listed = |window, area, floating, app: &str, workspace| OpenWindowRow {
            identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
            app_name: None,
            size: None,
            app: app.to_owned(),
            instance: String::new(),
            title: None,
            placement: Some(WindowPlacement {
                output: None,
                state: if floating { tessera_ui::preferences::PlacementState::Floating } else { tessera_ui::preferences::PlacementState::Tiled },
                ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
            }),
            workspace: Some(workspace),
        };
        // The combo's entry `i` is element `i` of the cycle, then the area's own layout.
        let chosen = UiModel::for_locale("en").preferences.layouts.cycle()[1];
        let open = OpenWindow::builder()
            .edit(|model| {
                model.workspace_layout_rows = (0..2)
                    .map(|workspace| WorkspaceLayoutRow {
                        workspace,
                        name: format!("Workspace {}", workspace + 1),
                        layout: LayoutId::Tall,
                    })
                    .collect();
            })
            .windows(OpenWindows::Listed(vec![
                listed(11, 0, false, "Firefox", 0),
                listed(12, 1, true, "Terminal", 1),
            ]))
            .open();
        open.choose(SectionId::Session);

        assert_eq!(open.text("panel", "objectName"), "panel");
        for present in ["areas-search", "areas-card-0", "areas-card-1", "areas-window-11"] {
            assert!(open.root.type_of(present).is_some(), "{present}");
        }
        assert!(
            open.root.type_of("areas-window-12").is_none(),
            "the list is the chosen card's"
        );
        open.click("areas-card-1", "the board has no second area");
        assert!(open.root.type_of("areas-window-12").is_some());
        assert_eq!(open.text("areas-selection-bar", "visible"), "false");
        assert!(open.root.emit("areas-window-12", "toggled"));
        support::settle();
        assert_eq!(open.text("areas-selection-bar", "visible"), "true");
        assert!(open.root.emit_int("areas-bar-move", "activated", 0));
        support::settle();
        assert!(
            open.sent().iter().any(|change| matches!(
                change,
                PreferencesChange::MoveWindowToArea { window, .. } if window.raw() == 12
            )),
            "Move sends one MoveWindowToArea for the selected window: {:?}",
            open.sent()
        );
        assert_eq!(open.text("areas-undo", "visible"), "true");

        // The layout of the area in use is chosen from the same page and reaches the session
        // as the change of that area.
        open.sent.borrow_mut().clear();
        assert!(open.root.activate("areas-card-layout-1", 1));
        support::settle();
        assert!(
            open.sent().iter().any(|change| matches!(
                change,
                PreferencesChange::SetWorkspaceLayout { layout, .. } if *layout == chosen
            )),
            "choosing a layout sends SetWorkspaceLayout: {:?}",
            open.sent()
        );
    }

    /// Escape in the Areas search: the page drops the text and the field shows it empty while
    /// the window stays; with nothing left to drop the next Escape closes the window.
    fn escape_in_the_areas_search_empties_it_then_closes_the_window() {
        let open = OpenWindow::open();
        open.choose(SectionId::Session);
        assert!(open.root.set_text("areas-search", "text", "zzz"));
        support::settle();
        assert!(open.root.press_key("areas-search", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("areas-search", "text").is_empty()),
            "Escape kept the search text"
        );
        assert_eq!(
            open.text("preferences", "visible"),
            "true",
            "Escape closed the window with a search open"
        );

        assert!(open.root.press_key("areas-search", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("preferences", "visible") == "false"),
            "with no search left Escape did not close the window"
        );
    }
}
