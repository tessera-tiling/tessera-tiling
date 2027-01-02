// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{BACK, OPEN_PANEL, OpenWindow, PANEL, Probe, art_keys, component};
use std::cell::RefCell;
use std::rc::Rc;
use tessera_settings::NotificationStyle;
use tessera_ui::SectionId;
use tessera_ui::preferences::navigation::SectionPanel;
use tessera_ui::preferences::{AboutField, PreferencesChange};
use tessera_ui::view_model::UiModel;

use super::navigation_common::{builder, open};

/// A window over `model` whose applied changes are collected in the returned list.
fn open_recording(
    model: tessera_ui::preferences::PreferencesModel,
) -> (OpenWindow, Rc<RefCell<Vec<PreferencesChange>>>) {
    let open = OpenWindow::builder().model(model).open();
    let applied = Rc::clone(&open.sent);
    (open, applied)
}

/// A window whose cycle holds the first two layouts and whose default is the second.
fn layouts_window() -> OpenWindow {
    builder()
        .edit(|model| {
            model.per_workspace_layouts = false;
            let ids: Vec<_> = model.layouts.available().iter().map(|e| e.id).collect();
            model.selected_layout = ids[1];
            model.layouts.active_cycle = vec![ids[0], ids[1]];
        })
        .open()
}

crate::support::qt_tests! {
    /// The header names the application and shows whether the session organizes windows, as a
    /// switch and as text; flipping it sends the change the core declares for the switch.
    fn the_header_shows_and_flips_the_organization() {
        for enabled in [false, true] {
            let mut model = UiModel::for_locale("en").preferences;
            model.tiling_enabled = enabled;
            let open = OpenWindow::builder().model(model).open();
            let changes = Rc::clone(&open.sent);

            assert_eq!(
                open.root.text_of("header-title", "text"),
                None,
                "the page's name is in the window title, not repeated in the header"
            );
            assert_eq!(open.text("header.tiling", "checked"), enabled.to_string());
            let state_id = if enabled {
                "ui-header-tiling-on"
            } else {
                "ui-header-tiling-off"
            };
            assert_eq!(
                open.text("header.tiling-state", "text"),
                open.state.text(state_id)
            );
            assert_eq!(
                open.root.accessible_name("header.tiling").as_deref(),
                Some(open.state.text("ui-header-tiling-switch").as_str())
            );

            assert!(open.root.set_text("header.tiling", "checked", &(!enabled).to_string()));
            assert!(open.root.emit("header.tiling", "toggled"));
            support::settle();
            assert_eq!(
                *changes.borrow(),
                vec![tessera_ui::preferences::PreferencesChange::SetTilingEnabled(!enabled)],
                "the switch asks the session for the opposite state"
            );
        }
    }

    /// The header's switch packs where the core's header node declares: the live spacers and
    /// the switch follow its `layout.trail`, and the native window title keeps naming the page.
    fn the_header_switch_obeys_core_trail() {
        let open = open();
        let trail = tessera_ui_qt::preferences::shell::header_trail(&open.app().model());
        let row = open.number("header.row", "width");
        let lead = open.number("header.lead-spacer", "width");
        let tail = open.number("header.tail-spacer", "width");
        let switch_end = open.number("header.tiling", "x") + open.number("header.tiling", "width");
        if trail {
            assert!(lead > 0.0, "the trailing switch leaves the lead to the spacer");
            assert_eq!(tail, 0.0, "nothing follows the trailing switch");
            assert!(
                (switch_end - row).abs() < 1.0,
                "the switch packs at the end of the header line: end {switch_end}, row {row}"
            );
        } else {
            assert_eq!(lead, 0.0, "nothing precedes the leading line");
            assert!(tail > 0.0, "the leading line leaves the end to the spacer");
            assert!(
                open.number("header.tiling-state", "x").abs() < 1.0,
                "the line packs at the start of the header"
            );
        }
        assert!(
            !open.text("preferences", "title").is_empty(),
            "the native window title keeps naming the page"
        );
    }

    /// The window title names the page that is open, then the application
    /// "Áreas e janelas — Tessera" does.
    fn the_window_title_names_the_open_page() {
        let open = open();
        for section in [SectionId::Layouts, SectionId::Spacing] {
            open.choose(section);
            let page = &open.state.pages()[open.page_of(section)];
            assert_eq!(
                open.text("preferences", "title"),
                open.state
                    .text_for_page("ui-preferences-window-title", &page.title),
                "{section:?}"
            );
        }
    }

    /// The header carries the organization switch alone: the tray's actions live in the tray
    /// itself, not in a "Bandeja" button.
    fn the_header_has_no_tray_button() {
        let open = open();
        assert!(open.root.type_of("header.tray").is_none());
        assert!(open.root.type_of("header.tray-menu").is_none());
        assert_eq!(open.text("header.tiling", "visible"), "true");
    }

    /// "Test notice" is a real button whose press runs the existing action.
    fn the_test_notice_is_a_button_that_runs_the_action() {
        let (open, applied) = open_recording(UiModel::for_locale("en").preferences);
        open.choose(SectionId::Application);
        let row = open.row("application.test-notification");
        open.click(
            &format!("{row}.button"),
            "the test notice is a button, not plain text",
        );
        assert_eq!(*applied.borrow(), vec![PreferencesChange::TestNotification]);
    }

    /// The three HUD switches work while notices go to the overlay and are absent otherwise;
    /// the language help is the one catalog line, not the precedence essay.
    fn the_hud_switches_follow_the_notice_style_and_the_language_help_is_short() {
        for style in [NotificationStyle::Hud, NotificationStyle::System] {
            let mut model = UiModel::for_locale("en").preferences;
            model.general.notification_style = style;
            let (open, _) = open_recording(model);
            open.choose(SectionId::Application);
            let page = open.page_of(SectionId::Application);
            for anchor in [
                "application.layout-hud",
                "application.layout-hud-space",
                "application.window-count-hud",
            ] {
                if style == NotificationStyle::System {
                    assert!(
                        open.state.row_of(page, anchor).is_none(),
                        "{anchor} is hidden under {style:?}"
                    );
                    continue;
                }
                assert_eq!(
                    open.text(&open.row(anchor), "enabled"),
                    "true",
                    "{anchor} under {style:?}"
                );
            }
            assert_eq!(
                open.text(&open.row("application.language"), "description"),
                open.state.text("ui-tooltip-language")
            );
        }
    }

    fn the_layouts_page_draws_its_rows_in_its_panel_in_one_scroll() {
        let open = open();
        open.choose(SectionId::Layouts);
        assert_eq!(open.panel().as_deref(), Some(component(SectionPanel::Layouts)));
        assert_ne!(
            open.root.text_of(OPEN_PANEL, "visible").as_deref(),
            Some("true")
        );
        assert_ne!(open.root.text_of(BACK, "visible").as_deref(), Some("true"));
        // The rows are the panel's, after its cards: not a list of their own above it.
        assert_eq!(open.text("page", "visible"), "false");
        assert_eq!(open.text("page", "count"), "0");
        let rows: usize = open.text("layouts-rows", "count").parse().unwrap();
        let gallery: f64 = open.text("panel-host", "height").parse().unwrap();
        assert!(rows > 0 && gallery > 100.0, "rows {rows}, gallery {gallery}");
    }

    /// The folder of the reader's layouts is a form row: its title, "Open folder" beside it and
    /// the sentence that says what the folder holds.
    fn the_layouts_folder_is_a_form_row_with_an_open_folder_button() {
        let open = layouts_window();
        let localizer = tessera_i18n::Localizer::with_locale("en");
        open.choose(SectionId::Layouts);
        assert_eq!(open.text("layouts-custom-heading", "visible"), "true");
        assert_eq!(open.text("layouts-custom-folder", "visible"), "true");
        assert_eq!(open.text("layouts-custom-folder", "formRow"), "true");
        assert_eq!(
            open.text("layouts-custom-folder", "label"),
            localizer.text("ui-layouts-folder-label")
        );
        assert_eq!(
            open.text("layouts-custom-folder", "description"),
            localizer.text("ui-layouts-folder-hint")
        );
        assert_eq!(
            open.text("layouts-custom-folder", "text"),
            localizer.text("ui-button-open-custom-layouts-folder")
        );
    }

    /// A layout that is in use nowhere here is offered by a primary button that names the area;
    /// the layout in use has none, and the button puts the layout in use.
    fn the_use_button_offers_a_layout_that_is_not_in_use() {
        let open = layouts_window();
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let ids: Vec<_> = open
            .state
            .layouts()
            .entries()
            .iter()
            .map(|e| e.id)
            .collect();
        open.choose(SectionId::Layouts);
        let (first, second) = (ids[0].key(), ids[1].key());
        assert_eq!(
            open.text(&format!("layout-card-{second}"), "checked"),
            "true",
            "the layout in use is the one shown"
        );
        assert_eq!(
            open.text("layout-use", "visible"),
            "false",
            "the layout in use has no button"
        );

        open.click(&format!("layout-card-{first}"), "the cycle lists its first layout");
        let use_button = "layout-use";
        assert!(support::until(|| open.text(use_button, "visible") == "true"));
        assert_eq!(open.text(use_button, "primary"), "true");
        assert_eq!(
            open.text(use_button, "text"),
            tessera_ui::preferences::layout_use_in_text(
                &localizer,
                &localizer.text("ui-layouts-all-areas")
            )
        );
        open.click(use_button, "the button that uses the layout");
        assert_eq!(
            open.sent(),
            [PreferencesChange::SelectLayout(ids[0])]
        );
    }

    /// With one layout for each monitor the table has a header with the name of each column.
    fn the_where_table_header_has_a_name_for_each_column() {
        let open = builder()
            .edit(|model| {
                model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
                model.arrangement =
                    tessera_ui::preferences::ArrangementChoice::IndependentPerOutput;
            })
            .open();
        open.choose(SectionId::Layouts);
        assert_eq!(open.text("layouts-where-head", "visible"), "true");
        for name in ["DP-1", "HDMI-1"] {
            let column = format!("layouts-where-column-{name}");
            assert_eq!(open.text(&column, "visible"), "true");
            assert!(open.text(&column, "text").contains(name), "{column}");
        }
    }

    /// "Add layout" opens a sheet of the layouts outside the cycle; choosing one adds it.
    fn the_add_choice_adds_a_layout_outside_the_cycle() {
        let open = layouts_window();
        let third = open.state.layouts().entries()[2].id.key();
        open.choose(SectionId::Layouts);
        open.click("layouts-add", "the button that opens the add-layout sheet");
        assert!(support::until(|| open.text("layouts-sheet", "visible") == "true"));
        let outside = open.state.layouts().entries().len() - 2;
        // The cards sit in one grid per family, each under its heading.
        let families: usize = open.text("layouts-sheet-families", "count").parse().unwrap();
        assert!(families > 0, "the sheet has no family");
        let mut cards = 0;
        for family in 0..families {
            assert!(
                !open.text(&format!("layouts-sheet-family-{family}"), "text").is_empty(),
                "family {family} has no heading"
            );
            let count = open.text(&format!("layouts-sheet-cards-{family}"), "count");
            cards += count.parse::<usize>().unwrap();
        }
        assert_eq!(cards, outside);
        open.click(
            &format!("layouts-sheet-card-{third}"),
            "a layout outside the cycle",
        );
        support::settle();
        assert!(
            !open.sent().is_empty(),
            "the layout joined the cycle"
        );
    }

    fn the_add_sheet_keeps_its_close_button_above_the_scrolling_catalog() {
        let open = layouts_window();
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        assert!(open.root.set_text("preferences", "minHeight", "400"));
        assert!(open.root.set_text("preferences", "height", "400"));
        support::settle();
        open.choose(SectionId::Layouts);
        open.click("layouts-add", "the button that opens the add-layout sheet");
        assert!(support::until(|| open.text("layouts-sheet", "visible") == "true"));
        let close = "preferences/window/sheet:add-to-cycle/close";
        assert_eq!(open.text(close, "visible"), "true");
        let key = open.symbol(close, "icon.source").0;
        let data = serde_json::from_str(&open.text("layouts-controller", "data")).expect("the page data");
        assert!(art_keys(&data, "id", close).contains(&key), "the close control draws its node's symbol");
        assert!(
            open.number(close, "y") + open.number(close, "height")
                <= open.number("sheet-header", "height"),
            "the close button stays inside the header"
        );
        let content_height = open.number("sheet-scroll", "contentHeight");
        let viewport_height = open.number("sheet-scroll", "height");
        assert!(
            content_height > viewport_height,
            "catalog height {content_height} must exceed viewport {viewport_height}"
        );
        open.click(close, "the sheet close button");
        assert!(support::until(|| open.text("layouts-sheet", "visible") == "false"));
    }

    fn the_about_page_draws_its_rows_in_the_folded_log_group_without_a_back_button() {
        let open = open();
        open.choose(SectionId::About);
        assert_eq!(open.text("page-title", "visible"), "true");
        assert_eq!(open.text(PANEL, "visible"), "true");
        assert_ne!(open.root.text_of(BACK, "visible").as_deref(), Some("true"));
        // The rows are the log group of the help, after the report and the recovery: not a
        // list above the identity of the page, and not drawn twice.
        assert_eq!(open.text("page", "visible"), "false");
        assert_eq!(open.text("page", "count"), "0");
        assert_eq!(open.text("diag-log", "collapsed"), "true");
        assert_eq!(open.text("diag-log-rows", "visible"), "false");
        let rows = &open.state.rows_of(open.page_of(SectionId::About));
        assert_eq!(open.text("diag-log-rows", "count"), rows.len().to_string());
        open.click("diag-log", "the log group has no header to open it");
        support::settle();
        assert_eq!(open.text("diag-log-rows", "visible"), "true");
        // The rows are in the card of the help: the switch takes the card row (bold title, its
        // help, the control at the end) and draws no card of its own inside the card.
        let switch = rows
            .iter()
            .position(|row| {
                matches!(
                    row.data().kind,
                    tessera_ui::toolkit::component::NodeKind::Switch
                )
            })
            .unwrap_or_else(|| {
                panic!(
                    "the log group has its switch: {:?}",
                    rows.iter()
                        .map(|row| (row.data().kind, row.data().title, row.data().anchor))
                        .collect::<Vec<_>>()
                )
            });
        assert_eq!(open.text(&format!("row-{switch}"), "card"), "true");
        assert_eq!(open.text(&format!("row-{switch}-card"), "visible"), "false");
    }

    fn a_window_without_a_window_manager_opens_on_the_install_and_disables_the_mouse_controls() {
        let mut model = UiModel::for_locale("en").preferences;
        model.debug.integration = Some(tessera_ui::IntegrationHandle::new(
            tessera_ui_test_support::test_support::FakeIntegration::new(tessera_ui::IntegrationState::Absent),
        ));
        model.debug.backend = Some(tessera_ui::preferences::BackendFacts {
            id: "gnome_wayland".to_owned(),
            experimental: true,
            capabilities: vec![("window-enumerate".to_owned(), "unavailable")],
        });
        model.active_tab = tessera_ui::preferences::PreferenceTab::About;
        let open = OpenWindow::builder().model(model).open();

        let debug = open.page_of(SectionId::About);
        assert_eq!(open.state.initial_section(), debug);
        assert_eq!(
            open.panel().as_deref(),
            Some("AboutPanel"),
            "the window did not open on the diagnostics panel"
        );
        assert_eq!(
            open.text("about-integration-install", "enabled"),
            "true",
            "the install is not offered in the window"
        );
        assert_eq!(open.text("about-integration", "visible"), "true");

        let mouse = open.page_of(SectionId::Mouse);
        let rows = &open.state.rows_of(mouse);
        assert!(!rows.is_empty());
        for row in rows.iter().filter(|row| {
            !matches!(
                row.data().kind,
                tessera_ui::toolkit::component::NodeKind::Group
                    | tessera_ui::toolkit::component::NodeKind::Note
                    | tessera_ui::toolkit::component::NodeKind::Info
            )
        }) {
            assert!(
                !row.data().enabled,
                "{:?} is enabled by mistake",
                row.data().anchor
            );
        }
    }

    /// The About page presents its own content rather than descriptor controls.
    fn the_about_page_shows_the_version_the_system_the_actions_and_the_license() {
        let open = open();
        open.choose(SectionId::About);
        assert_eq!(
            open.panel().as_deref(),
            Some("AboutPanel"),
            "the About section shows no page of its own: it is empty"
        );
        assert_eq!(open.text("page-title", "visible"), "true");
        let version = open.text("about-version", "text");
        assert!(
            version.contains(env!("CARGO_PKG_VERSION")),
            "the About page does not state the version: {version:?}"
        );
        for (fact, value) in [
            ("about-interface", "qt"),
            ("about-session", "X11"),
            ("about-window-manager", "xfwm4"),
            ("about-language", "English"),
        ] {
            assert_eq!(
                open.text(fact, "text"),
                value,
                "{fact} does not state what the session reported"
            );
        }
        // The license is its summary and a button to the whole text on the site; the page no
        // longer carries the legal text itself.
        // The summary is in the license fold, which has no body while it is closed.
        open.click("about-license-toggle", "the About page has no license fold");
        assert_eq!(
            open.text("about-license-summary", "text"),
            open.state.text("ui-about-license-summary")
        );
        assert_eq!(
            open.root.text_of("about-license-text", "text"),
            None,
            "the full license text is on the site, not on the page"
        );
        // With `TESSERA_QML_SCREENSHOT_DIR` set the page is kept as a picture to look at.
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("about.png");
            assert!(open.root.grab_png(&path), "the window renders to {path:?}");
        }
        // The action: copy the version and environment.
        let private_kwin = std::env::var("QT_QPA_PLATFORM").is_ok_and(|platform| platform == "wayland")
            && std::env::var("TESSERA_TEST_ENV").is_ok_and(|env| env.starts_with("kwin-wayland:"));
        if private_kwin && !support::input::inject_serial_for(open.root) {
            support::unrun::Unrun::Profile(
                "ydotool does not send a key on this session, so the Wayland clipboard gets no input serial".into(),
            )
            .skip("About page clipboard copy");
            return;
        }
        open.click("about-copy", "the About page has no copy button");
        assert!(
            support::until(|| {
                tessera_ui_qt::platform::shim::clipboard_text().contains(env!("CARGO_PKG_VERSION"))
            }),
            "copying put no version on the clipboard"
        );
        // The status follows the clipboard's answer, which comes a compositor round trip after
        // the text is on the clipboard.
        assert!(
            support::until(|| open.text("about-status", "visible") == "true"),
            "the copy shows no status"
        );
    }

    /// The identity is one card: the mark, the name, the version and license on one line, the
    /// environment as four chips, and the copy button at the right of the same card.
    fn the_identity_card_holds_the_name_the_version_the_environment_chips_and_the_copy_button() {
        let open = open();
        open.choose(SectionId::About);
        let about = open.state.about();
        assert_eq!(
            open.text("about-brand", "text"),
            open.state.text("ui-nav-brand")
        );
        let version_line = about.version_line();
        assert!(
            version_line.contains(env!("CARGO_PKG_VERSION")),
            "{version_line}"
        );
        assert_eq!(open.text("about-version", "text"), version_line);
        for field in AboutField::ALL {
            let chip = format!("about-{}", field.key());
            assert_eq!(
                open.text(&chip, "text"),
                about.fact(field),
                "{chip}"
            );
            assert_eq!(open.text(&chip, "visible"), "true", "{chip} is a chip");
            assert_eq!(open.text(&chip, "color"), open.text("search", "placeholderTextColor"), "{chip} uses secondary ink");
        }
        // The old rows of the two cards are gone, and with them the long description.
        for gone in ["about-license", "about-description"] {
            assert!(
                open.root.type_of(gone).is_none(),
                "{gone}: the identity is one card"
            );
        }
        assert!(
            open.corner("about-copy")[0] > open.corner("about-brand")[0],
            "the copy button is at the right of the card, not under the text"
        );
        assert!(open.text("about-copy", "icon.source").starts_with("image://tessera-symbol/"));
        let scale = open.root.item_scale("about-mark");
        let width = (open.number("about-mark", "width") * scale).round() as u32;
        let height = (open.number("about-mark", "height") * scale).round() as u32;
        assert!(width > 0 && height > 0, "the identity mark has no size");
        assert!(support::until(|| open.root.item_rgba("about-mark", width, height)
            .is_some_and(|pixels| pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0))),
            "the identity mark draws no pixels");
        // The confirmation stands under the card.
        assert_eq!(open.text("about-status", "visible"), "false");
        open.click("about-copy", "the identity card has no copy button");
        // The clipboard answers after its round trip; the line follows it.
        assert!(support::until(|| open.text("about-status", "visible") == "true"));
        // The core appends the status line last, so it stands under the card and everything else
        // the page declares.
        let app = open.app();
        let controller = app.controller();
        let tree = controller.page().expect("About is shown").tree();
        let last = tree.root().children.last().expect("the page has children");
        assert_eq!(last.id.name(), Some("status"), "the status line ends the page");
    }

    /// The license fold says in the reader's language what the license allows and offers a
    /// button to the whole text on the site; the full text is not drawn on the page.
    fn the_license_fold_has_the_summary_and_a_button_to_the_full_text() {
        let open = open();
        open.choose(SectionId::About);
        assert_eq!(open.text("about-license-summary", "visible"), "false");
        open.click("about-license-toggle", "the license fold cannot be opened");
        assert_eq!(
            open.text("about-license-summary", "text"),
            open.state.text("ui-about-license-summary")
        );
        assert_eq!(
            open.text("about-license-view", "text"),
            open.state.text("ui-button-about-view-license")
        );
        assert_eq!(
            open.root.type_of("about-license-text"),
            None,
            "the full text is a button away, not on the page"
        );
        assert_eq!(open.text("about-license-refusal", "visible"), "false");
    }

    /// One card holds the four help folds, in order, each with its summary beside the title;
    /// the report's fold is not titled twice, and a reader still hears its privacy note.
    fn the_help_group_is_one_card_of_four_folds_with_their_summaries() {
        let open = open();
        open.choose(SectionId::About);
        assert_eq!(
            open.text("diag-help-title", "title"),
            open.state.text("ui-section-about-help")
        );
        let n = |object: &str, property: &str| open.text(object, property).parse::<f64>().unwrap();
        let order = [
            "about-identity",
            "diag-hidden-title",
            "diag-hidden",
            "diag-help-title",
            "diag-help-card",
        ];
        // Group headings and cards have different parents. Compare in the window.
        let top = |name| open.item_bounds(name)[1];
        for pair in order.windows(2) {
            assert!(
                support::until(|| top(pair[0]) < top(pair[1])),
                "{} comes before {}",
                pair[0],
                pair[1]
            );
        }
        let notes = [
            ("diag-details", open.state.text("ui-about-fold-report-note")),
            (
                "diag-recovery",
                open.state.text("ui-about-fold-recovery-note"),
            ),
            ("diag-log", open.state.text("ui-about-fold-log-note")),
            ("about-license-toggle", open.state.about().license_note()),
        ];
        let card_height = n("diag-help-card", "height");
        let mut above = -1.0;
        for (fold, note) in notes {
            let summary = format!("{fold}-summary");
            assert_eq!(open.text(&summary, "visible"), "true", "{fold}");
            assert_eq!(open.text(&summary, "text"), note, "{fold}");
            let y = top(fold) - top("diag-help-card");
            assert!(
                y > above && y < card_height,
                "{fold} (y {y}) is not inside the one card, after the fold above it"
            );
            above = y;
        }
        for gone in [
            "diag-report-card",
            "diag-recovery-card",
            "diag-log-card",
            "about-license-card",
        ] {
            assert_eq!(
                open.root.type_of(gone),
                None,
                "{gone}: the folds share a card"
            );
        }
        assert_eq!(
            open.text("diag-details", "spokenNote"),
            open.state.text("ui-debug-privacy-warning")
        );
        assert_eq!(open.text("diag-details", "statusMessage"), "");
        // The cards of the page run its width from the left edge, as the title does.
        let [left, _, page, _] = open.item_bounds("about-body");
        for card in ["about-identity", "diag-hidden", "diag-help-card"] {
            assert!(
                support::until(|| (n(card, "width") - page).abs() < 1.0),
                "{card} is {} wide on a page of {page}",
                n(card, "width")
            );
            assert!(
                (open.item_bounds(card)[0] - left).abs() < 1.0,
                "{card} starts at x {}",
                open.item_bounds(card)[0]
            );
        }
    }
}
