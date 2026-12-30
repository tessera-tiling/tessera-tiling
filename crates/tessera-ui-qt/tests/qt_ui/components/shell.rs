// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window (`qml/PreferencesWindow.qml` and the delegates it places) loaded for
//! real by the QML engine, offscreen: the qrc URL resolves, every row of every section gets
//! the delegate of its kind, an edit of a delegate reaches the change channel, a refusal shows
//! under the control, and the shortcut rows keep their layout (the recorder itself is
//! `qml_shortcut_recorder.rs`). The rules page
//! (`qml/RulesPagePanel.qml`) is loaded on its own: it lists the rules of the state, offers an
//! undo only while a removal can be undone, and edits through its two-step editor. The layout
//! gallery (`qml/LayoutGalleryPanel.qml`) and the About and diagnostics page (`qml/AboutPanel.qml`)
//! are loaded the same way over a snapshot the test changes: thumbnails reach `Image.Ready`,
//! a refresh redraws them, copy puts the report on the clipboard, the recovery buttons run
//! their actions; the window itself is rendered to PNG (`TESSERA_QML_SCREENSHOT_DIR`).

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::shell::section_badges;
use tessera_ui::preferences::sections::describe_command_shortcuts;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::{DrawnValues, ToastColors};
use tessera_ui::toolkit::profile::Profile as ToolkitProfile;
use tessera_ui::{ChangeFailure, PreferencesChange, SectionId};
use tessera_ui_qt::palette;
use tessera_ui_test_support::conformance::{BadgeDrawn, assert_badge_is_core};

/// The QML type a row of kind `kind` and anchor `anchor` is drawn with.
fn delegate_of(kind: NodeKind, qml: &str, anchor: &str) -> Option<String> {
    match kind {
        NodeKind::Page | NodeKind::Banner | NodeKind::Table => None,
        // The small-window limit is drawn by the switch before it; its own row draws nothing.
        NodeKind::Entry
            if anchor == tessera_ui::preferences::edit::ControlId::RuleSmallThreshold.id() =>
        {
            None
        }
        _ => Some(qml.to_owned()),
    }
}

/// With `TESSERA_QML_SCREENSHOT_DIR` set, the window with its notice on screen is kept as a
/// picture, in the wide form (`<name>.png`) and in the compact one (`<name>-compact.png`).
fn keep_pictures(open: &OpenWindow, name: &str) {
    let Some(dir) = support::fixtures::kept_screenshot_dir() else {
        return;
    };
    // The failure band fades in inside the Kirigami control: the picture is taken after it ends.
    tessera_ui_qt::platform::shim::process_events(std::time::Duration::from_millis(600));
    let path = dir.join(format!("{name}.png"));
    assert!(open.root.grab_png(&path), "the window renders to {path:?}");
    // The threshold comes from Rust; a wider one puts the window in the compact form.
    assert!(open.root.set_text("preferences", "compactWidth", "2000"));
    support::settle();
    let path = dir.join(format!("{name}-compact.png"));
    assert!(open.root.grab_png(&path), "the window renders to {path:?}");
    assert!(open.root.set_text("preferences", "compactWidth", "0"));
}

/// The colours of the toast in the scheme the window draws: the toast takes the colours of the
/// scheme it is drawn in (`Toast.qml`), so an assertion of a fill follows the window and not
/// one scheme.
/// Whether the window draws in the dark scheme.
fn dark_window(open: &OpenWindow) -> bool {
    open.text("preferences", "dark") == "true"
}

fn toast_colors(open: &OpenWindow) -> ToastColors {
    if dark_window(open) {
        DrawnValues::DEFAULT.dark.toast
    } else {
        DrawnValues::DEFAULT.light.toast
    }
}

/// The badge is the core's `.nav-badge`: a borderless pill filled with the core's
/// error red, padded as the core says, at the end of its row.
fn assert_badge_is_the_core_pill(open: &OpenWindow, index: usize) {
    let values = open.app().drawn().nav_badge;
    let (badge, fill) = (
        format!("section-{index}-badge"),
        format!("section-{index}-badge-fill"),
    );
    assert_eq!(open.number(&fill, "radius"), f64::from(values.pill.radius));
    assert_eq!(
        open.number(&fill, "border.width"),
        f64::from(values.pill.border_width)
    );
    assert_eq!(
        open.number(&badge, "leftPadding"),
        f64::from(values.pill.padding_inline)
    );
    assert_eq!(
        open.number(&badge, "rightPadding"),
        f64::from(values.pill.padding_inline)
    );
    assert_eq!(
        open.number(&badge, "topPadding"),
        f64::from(values.pill.padding_block)
    );
    assert_eq!(
        open.number(&badge, "bottomPadding"),
        f64::from(values.pill.padding_block)
    );
    let ink = open.text(&badge, "color");
    let (ground, text) = values.colors(
        tessera_ui::toolkit::component::Level::Failure,
        dark_window(open),
    );
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
    assert_eq!(ink, hex(text));
    assert_eq!(open.text(&fill, "color"), hex(ground));
    assert_ne!(
        ink,
        open.text(&format!("section-{index}-row"), "border.color"),
        "the badge is drawn in the error ink, not the accent"
    );
    let dark = dark_window(open);
    let outline = format!("section-{index}-badge-outline");
    // The role the drawn colour is: the row's own text colour, or none of the core's.
    let role = if open.text(&outline, "border.color")
        == open.text(&format!("section-{index}-title"), "color")
    {
        open.app().drawn().badge_outline_ink(false)
    } else {
        tessera_ui::toolkit::names::Color::Danger
    };
    let rgb = |text: &str| {
        let hex = &text[text.len() - 6..];
        std::array::from_fn(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("a colour"))
    };
    let description = open
        .root
        .accessible_description(&format!("section-{index}"))
        .unwrap_or_default();
    let spoken = section_badges(&open.held.borrow())[&SectionId::Shortcuts]
        .spoken
        .resolve(&tessera_i18n::Localizer::with_locale("en"));
    assert_badge_is_core(
        &open.app().drawn(),
        dark,
        &spoken,
        &BadgeDrawn {
            fill: rgb(&open.text(&fill, "color")),
            ink: rgb(&open.text(&badge, "color")),
            outline: Some((open.number(&outline, "border.width") as u32, role)),
            spoken: description
                .rsplit(", ")
                .next()
                .unwrap_or_default()
                .to_owned(),
            emphasized: false,
        },
    );
    let end = open.number(&badge, "x") + open.number(&badge, "width");
    let row = open.number(&format!("section-{index}-content"), "width");
    assert!(
        (end - row).abs() < 1.0,
        "the badge ends at {end}, the row at {row}"
    );
}

fn broken_file() -> OpenWindow {
    let open = OpenWindow::builder()
        .edit(|model| {
            model.configuration_fault = Some(tessera_ui::preferences::ConfigurationFault {
                title: "Line 14".to_owned(),
                code: Some("14  window-margin-size: 8px".to_owned()),
                reason: "Use a whole number.".to_owned(),
            });
        })
        .open();
    open.show(SectionId::Mouse);
    open
}

fn above(open: &OpenWindow, first: &str, second: &str) {
    let [_, top, _, height] = open.root.item_rect(first).unwrap();
    let [_, next, _, _] = open.root.item_rect(second).unwrap();
    assert!(
        height > 0.0 && top + height <= next + 1.0,
        "{first} must precede {second}"
    );
}

crate::support::qt_tests! {
    fn preferences_window_loads_without_qml_errors() {
        crate::qml_diagnostics::without_qml_diagnostics(&[("QQmlApplicationEngine", "failed"), ("qrc:/", "Error")], || {
            let open = OpenWindow::builder().open();
            assert_eq!(open.text("preferences", "visible"), "true");
        });
    }

    fn the_broken_file_follows_the_title_before_the_description() {
        let open = broken_file();
        above(&open, "page-header", "feedback");
        above(&open, "feedback", "page-description");
        assert!(support::until(|| open.text("feedback-mark", "source").starts_with("image://tessera-symbol/")));
        assert!(open.number("feedback-mark", "width") > 0.0);
    }

    fn only_open_is_primary_for_a_broken_file() {
        let open = broken_file();
        assert_eq!(open.text("feedback-retry", "primary"), "true");
        assert_eq!(open.text("feedback-second", "primary"), "false");
        above(&open, "feedback-line-5", "feedback-retry");
    }

    fn the_boxed_file_line_precedes_the_reason() {
        let open = broken_file();
        assert_eq!(open.text("feedback-line-4", "text"), "Use a whole number.");
        above(&open, "feedback-line-2", "feedback-code");
        above(&open, "feedback-code", "feedback-line-4");
        assert_eq!(open.text("feedback-code-box", "visible"), "true");
        assert!(open.number("feedback-code", "padding") > 0.0);
    }

    fn the_broken_file_is_announced_once_in_reading_order() {
        use tessera_ui_qt::platform::shim::{self, Politeness};
        shim::record_announcements(true);
        let open = broken_file();
        let heard = shim::take_announcements();
        shim::record_announcements(false);
        let words = ["line-0", "line-1", "line-2", "code", "line-4", "line-5"]
            .map(|part| open.text(&format!("feedback-{part}"), "text"))
            .join(" ");
        assert_eq!(open.root.accessible_name("feedback").as_deref(), Some(words.as_str()));
        let alerts: Vec<_> = heard.into_iter().filter(|(_, text)| text.contains("Line 14")).collect();
        assert_eq!(alerts, vec![(Politeness::Assertive, words)]);
    }

    fn the_window_loads_from_its_qrc_url_with_the_catalog_title() {
        let open = OpenWindow::open();
        let title = open.text("preferences", "title");
        assert!(
            title.contains(&open.state.text("ui-nav-brand")),
            "the window title is the page's name then the application: {title}"
        );
        assert!(!title.contains("ui-"), "the title is a catalog id: {title}");
        assert_eq!(open.text("preferences", "visible"), "true");
    }

    fn every_row_of_every_section_gets_the_delegate_of_its_kind() {
        let open = OpenWindow::open();
        let mut checked = 0;
        for (page_index, page) in open.state.pages().iter().enumerate() {
            open.show(page.section);
            // The Rules and Shortcuts pages are their panels, drawn from their trees (the
            // peer factory test realizes every node kind of them): no generic row is drawn.
            if let SectionId::Rules | SectionId::Shortcuts = page.section {
                assert_eq!(
                    open.panel().as_deref(),
                    Some(crate::support::fixtures::component(
                        tessera_ui::preferences::navigation::SectionPanel::of(page.section)
                    )),
                    "page {page_index} ({:?}) is not its panel",
                    page.section
                );
                continue;
            }
            let (tree, rows) = open.app().shown_page_rows();
            for (row_index, row) in rows.iter().enumerate() {
                let anchor = row.anchor.clone().unwrap_or_default();
                // The four sides are drawn only while the margins edit one distance per side;
                // the page starts with one distance for the four.
                if !tessera_ui::preferences::edit::sides_row_shown(&anchor, false) {
                    continue;
                }
                // Smart outer spacing and the built-in display row sit in the closed fold.
                if page.section == tessera_ui::SectionId::Spacing
                    && [
                        tessera_ui::preferences::edit::ControlId::SmartGaps.id(),
                        tessera_ui::preferences::edit::ControlId::DisablePadding.id(),
                    ]
                    .contains(&anchor.as_str())
                {
                    continue;
                }
                let Some(expected) = delegate_of(
                    row.kind,
                    <tessera_ui_qt::profile::QtProfile as ToolkitProfile>::role(row.kind).qml,
                    &anchor,
                ) else {
                    continue;
                };
                let name = if tessera_ui::preferences::pages::settings_state::sections()
                    .contains(&page.section)
                {
                    let key = |kind| row.node.key(kind).unwrap_or_default();
                    match (row.kind, &row.control) {
                        (NodeKind::Group, _) => format!("settings-group-{}", key("group")),
                        (_, None) if row.node.key("note").is_some() => {
                            format!("settings-note-{}", key("note"))
                        }
                        (_, None) => format!("settings-row-{}", key("row")),
                        _ => format!("settings-row-{}", key("row")),
                    }
                } else {
                    format!("row-{row_index}")
                };
                assert!(
                    support::until(|| open.root.type_of(&name).is_some()),
                    "page {page_index} ({:?}) row {row_index} ({anchor}, node {:?}, control {:?}, kind {:?}) has no delegate {name}",
                    page.section,
                    row.node,
                    row.control,
                    row.kind
                );
                // A note of a page the tree draws is a plain label, not a delegate of its own.
                if name.starts_with("settings-note-") {
                    checked += 1;
                    continue;
                }
                // command shown, not edited: field read-only.
                // "Test notice" sits in the footer of the notification style RadioRow as a Flow.
                // A modifier strip row (`keys` + link) is drawn by SettingsCell's modifierPart Item.
                let has_keys = tree
                    .as_ref()
                    .and_then(|tree| tree.get(&row.node))
                    .is_some_and(|node| {
                        node.children.iter().any(|child| child.id == node.id.child("keys"))
                    });
                let expected = if name.starts_with("settings-row-")
                    && row.kind == NodeKind::Entry
                    && !row.enabled
                {
                    "FieldRow".to_owned()
                } else if name.starts_with("settings-row-") && has_keys {
                    "ModifierRow".to_owned()
                } else if name == "settings-row-application.test-notification" {
                    "QQuickFlow".to_owned()
                } else {
                    expected
                };
                assert_eq!(
                    open.root.type_of(&name).as_deref(),
                    Some(expected.as_str()),
                    "page {page_index} ({:?}) row {row_index} ({anchor}) is drawn with another delegate",
                    page.section
                );
                checked += 1;
            }
        }
        assert!(checked > 20, "only {checked} rows were checked");
    }

    /// The window has no footer, as (the autosave notice is gone), and no
    /// "Close" button (the window closes from its title bar and with Escape).
    fn the_window_has_no_footer() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        assert!(
            open.root.type_of("autosave-notice").is_none(),
            "the window draws the autosave notice"
        );
        // The header (the window's only bar) has no "Close" button.
        let localizer = tessera_i18n::Localizer::with_locale("en");
        assert_eq!(
            open.root
                .count_buttons("header", &localizer.text("ui-button-close")),
            0,
            "the header shows a close button"
        );
    }

    /// The core row keeps distinct lines under one alert and retry below the detail.
    fn the_save_failure_alert_has_retry_below_the_detail() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let title = localizer.text("ui-feedback-not-saved");
        let failure = title.clone();
        let open = OpenWindow::builder()
            .judge(move |_, _| {
                Err(ChangeFailure::NotSaved {
                    message: failure.clone(),
                    detail: "disk full".to_owned(),
                })
            })
            .open();
        open.show(SectionId::Mouse);
        assert_eq!(open.text("feedback", "visible"), "false");
        let row = open.row("general.focus-follows-mouse");
        let name = row.clone();
        let target = open.text(&name, "checked") != "true";
        assert!(open.root.set_text(&name, "checked", &target.to_string()));
        assert!(open.root.emit(&name, "toggled"));
        support::settle();

        assert_eq!(open.text("feedback", "visible"), "true");
        above(&open, "page-description", "feedback");
        let hint = localizer.text("ui-feedback-not-saved-detail-hint");
        let text = format!("{title}\n{hint}");
        assert_eq!(
            open.root.type_of("feedback").as_deref(),
            Some("FailureBand")
        );
        assert_eq!(open.text("feedback-line-0", "text"), title);
        assert_eq!(open.text("feedback-line-1", "text"), hint);
        assert_ne!(open.text("feedback-line-0", "color"), open.text("feedback-line-1", "color"));
        let [_, top, _, height] = open.root.item_rect("feedback-line-1").unwrap();
        let [_, retry, _, _] = open.root.item_rect("feedback-retry").unwrap();
        assert!(retry >= top + height - 1.0);
        assert_eq!(open.text("feedback", "text"), text);
        assert_eq!(
            open.root.accessible_name("feedback").as_deref(),
            Some(text.as_str())
        );
        // `QAccessible::AlertMessage`.
        assert_eq!(open.root.accessible_role("feedback"), Some(0x8));
        // The write failure floats once, in red, as well.
        assert_eq!(open.text("toast", "visible"), "true");
        assert_eq!(open.text("toast", "error"), "true");
        assert_eq!(
            open.text("toast-background", "color"),
            palette::css(toast_colors(&open).error_background, dark_window(&open)),
            "the fill of a failure is the one the core declares"
        );
        assert_eq!(
            open.text("toast-message", "text"),
            localizer.text("ui-feedback-not-saved-toast")
        );
        keep_pictures(&open, "toast-failure");
        assert!(
            open.root
                .type_of("feedback-retry")
                .is_some_and(|kind| kind.contains("Button")),
            "the retry is not a button: {:?}",
            open.root.type_of("feedback-retry")
        );
        assert_eq!(
            open.text("feedback-retry", "text"),
            localizer.text("ui-feedback-retry")
        );

        let before = open.sent.borrow().len();
        assert!(open.root.emit("feedback-retry", "clicked"));
        support::settle();
        assert_eq!(open.sent.borrow().len(), before + 1, "retry sent no edit");
    }

    /// Tessera stopped, the file is broken and a save failed: each failure has its own band and
    /// its own buttons, and only the retry of the save waits for the correction.
    fn each_failure_has_a_band_with_its_own_buttons() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let open = OpenWindow::builder()
            .edit(|model| model.stopped = true)
            .judge(|change, _| match change {
                PreferencesChange::SetFocusFollowsMouse(_) => Err(ChangeFailure::NotSaved {
                    message: "not saved".to_owned(),
                    detail: "disk full".to_owned(),
                }),
                _ => Ok(()),
            })
            .open();
        open.show(SectionId::Mouse);
        let row = open.row("general.focus-follows-mouse");
        let target = open.text(&row, "checked") != "true";
        assert!(open.root.set_text(&row, "checked", &target.to_string()));
        assert!(open.root.emit(&row, "toggled"));
        support::settle();

        let stopped = localizer.text("error-window-stopped");
        assert!(open.text("feedback", "text").starts_with(&stopped));
        assert!(open.text("feedback-1", "text").starts_with("not saved"));
        assert_eq!(open.text("feedback-1", "visible"), "true");
        assert_eq!(open.text("feedback-1-retry", "enabled"), "true");
        assert_eq!(open.text("feedback-2", "visible"), "false");
        open.sent.borrow_mut().clear();
        assert!(open.root.emit("feedback-retry", "clicked"));
        support::settle();
        assert!(open.root.emit("feedback-1-retry", "clicked"));
        support::settle();
        assert_eq!(
            open.sent(),
            [
                PreferencesChange::Relaunch,
                PreferencesChange::SetFocusFollowsMouse(target)
            ]
        );
    }

    /// The band of a broken file quotes the line in a font of fixed width and has the button that
    /// opens the file and the one that reads it again.
    fn the_band_of_a_broken_file_quotes_the_line_and_has_two_buttons() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let code = "14  window-margin-size: 8px";
        let open = broken_file();
        assert!(open.text("feedback", "text").starts_with("Line 14"));
        assert_eq!(open.text("feedback-code", "text"), code);
        assert_eq!(open.text("feedback-code", "visible"), "true");
        let buttons = [
            ("feedback-retry", "ui-config-open", PreferencesChange::OpenConfigFile),
            (
                "feedback-second",
                "ui-feedback-retry",
                PreferencesChange::RetryConfiguration,
            ),
        ];
        for (name, label, change) in buttons {
            assert_eq!(open.text(name, "text"), localizer.text(label));
            open.sent.borrow_mut().clear();
            assert!(open.root.emit(name, "clicked"));
            support::settle();
            assert_eq!(open.sent(), [change]);
        }
    }

    /// The toast draws the colours the core's style gives, in the scheme the window draws: the
    /// window is built with the probe's values, which differ from the default in both schemes,
    /// so a colour fixed in `Toast.qml` cannot equal them.
    fn the_toast_colors_come_from_the_style() {
        let (probe, default) = (tessera_ui_test_support::test_support::DRAWN_PROBE, DrawnValues::DEFAULT);
        let open = OpenWindow::builder()
            .drawn(probe)
            .judge(|_, _| {
                Err(ChangeFailure::NotSaved {
                    message: "failed".to_owned(),
                    detail: "disk full".to_owned(),
                })
            })
            .open();
        open.show(SectionId::Mouse);
        let name = open.row("general.focus-follows-mouse");
        let target = open.text(&name, "checked") != "true";
        assert!(open.root.set_text(&name, "checked", &target.to_string()));
        assert!(open.root.emit(&name, "toggled"));
        support::settle();

        assert_eq!(open.text("toast", "error"), "true");
        let (style, was) = if open.text("preferences", "dark") == "true" {
            (probe.dark.toast, default.dark.toast)
        } else {
            (probe.light.toast, default.light.toast)
        };
        assert_ne!(style.error_background, was.error_background);
        assert_ne!(style.text, was.text);
        assert_eq!(
            open.text("toast-background", "color"),
            palette::css(style.error_background, dark_window(&open))
        );
        assert_eq!(open.text("toast-message", "color"), palette::css(style.text, dark_window(&open)));
    }

    /// An accepted edit floats the confirmed notice over the window, and shows no failure band.
    fn a_saved_change_shows_the_saved_toast() {
        let open = OpenWindow::open();
        open.show(SectionId::Mouse);
        assert_eq!(
            open.text("toast", "visible"),
            "false",
            "nothing was saved yet"
        );
        let row = open.row("general.focus-follows-mouse");
        let name = row.clone();
        let target = open.text(&name, "checked") != "true";
        assert!(open.root.set_text(&name, "checked", &target.to_string()));
        assert!(open.root.emit(&name, "toggled"));
        support::settle();

        assert!(
            support::until(|| open.text("toast", "visible") == "true"),
            "the saved edit never floated its notice"
        );
        assert_eq!(
            open.text("toast-message", "text"),
            open.app().controller().notices().toast().unwrap().text.unwrap().resolve(&open.app().localizer())
        );
        assert_eq!(open.text("toast", "error"), "false");
        assert_eq!(
            open.text("toast-background", "color"),
            palette::css(toast_colors(&open).background, dark_window(&open)),
            "the fill of the toast is the one the core declares"
        );
        assert_eq!(
            open.text("toast-message", "color"),
            palette::css(toast_colors(&open).text, dark_window(&open)),
            "the ink of the toast is the one the core declares"
        );
        assert_eq!(open.text("feedback", "visible"), "false");
        keep_pictures(&open, "toast-saved");
    }

    /// A page without a rich panel has nothing between its header and its list: the list takes
    /// the height the header leaves, down to the foot of the page. The header of the Shortcuts
    /// page ends with its own filter. A layout that hands a share of that height to an empty row
    /// of buttons pushes the rows down and out of view.
    fn the_page_list_fills_the_height_under_the_page_header() {
        let open = OpenWindow::open();
        for section in [
            SectionId::Spacing,
            SectionId::Shortcuts,
            SectionId::Mouse,
        ] {
            open.show(section);
            // The Shortcuts filter is the list's own header: every page's list starts under the
            // description.
            let header =
                open.number("page-description", "y") + open.number("page-description", "height");
            // The list sits in the page box, which sits in the column.
            let top = open.number("page-box", "y") + open.number("page", "y");
            let bottom = top + open.number("page", "height");
            let column_end = open.number("page-column", "height");
            assert!(
                top - header <= 8.0,
                "{section:?}: the list starts {} px under the description (header ends at {header}, list at {top})",
                top - header
            );
            // The spacing preview is the list's header (it scrolls with the rows), so the list
            // still ends at the foot of the page.
            let list_end = bottom;
            // The page's own inset (`Spacing::Page`) is all that is left under the list.
            let inset = open.number("preferences", "pageInset");
            assert!(
                (column_end - list_end - inset).abs() <= 8.0,
                "{section:?}: the list ends {} px above the foot of the page",
                column_end - list_end
            );
        }
    }

    /// A page the window scrolls (the rules) is drawn inside its own box: the rows that scroll
    /// past its top are cut there, under the header, and never drawn over the title or the
    /// description.
    fn a_scrolled_page_is_cut_under_the_page_header() {
        let open = OpenWindow::open();
        open.show(SectionId::Rules);
        assert_eq!(
            open.text("panel", "clip"),
            "true",
            "the rows scrolled past the top are drawn over the header"
        );
    }

    /// The Shortcuts row of the sidebar carries the count of conflicts; the other rows carry none.
    fn the_shortcuts_row_carries_the_conflict_count() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let model = OpenWindow::open().state.areas_snapshot().0;
        let command = describe_command_shortcuts(&localizer, &model)[0].command.to_string();
        let open = OpenWindow::builder()
            .edit(move |model| {
                model.shortcuts.collisions.push(tessera_ui::ShortcutCollisionRow {
                    command: command.clone(),
                    accelerator: "<Super>space".to_owned(),
                    owner: "org.example.Owner".to_owned(),
                })
            })
            .open();
        for (index, section) in SectionId::all().iter().copied().enumerate() {
            let badge = format!("section-{index}-badge");
            let shown = section == SectionId::Shortcuts;
            let values = open.app().drawn().nav_badge;
            assert_eq!(open.text(&badge, "visible"), shown.to_string(), "{section:?}");
            if shown {
                assert_eq!(open.text(&badge, "text"), "! 1");
                let outline = format!("section-{index}-badge-outline");
                assert_eq!(
                    open.number(&outline, "border.width"),
                    f64::from(values.outline(tessera_ui::toolkit::component::Level::Failure).unwrap())
                );
                assert_badge_is_the_core_pill(&open, index);
            }
        }
    }

    /// The sidebar counts the collisions the core shows, not the commands that have a conflict:
    /// two collisions on one command are two on the badge, as the core's `section_badges` says.
    fn the_shortcuts_badge_counts_what_the_core_counts() {
        fn collide(model: &mut PreferencesModel, command: &str) {
            for (accelerator, owner) in [("<Super>a", "org.example.A"), ("<Super>b", "org.example.B")] {
                model.shortcuts.collisions.push(tessera_ui::ShortcutCollisionRow {
                    command: command.to_owned(),
                    accelerator: accelerator.to_owned(),
                    owner: owner.to_owned(),
                });
            }
        }
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model = OpenWindow::open().state.areas_snapshot().0;
        let command = describe_command_shortcuts(&localizer, &model)[0].command.to_string();
        collide(&mut model, &command);
        let core = section_badges(&model)[&SectionId::Shortcuts].text.resolve(&localizer);
        assert_eq!(core, "! 2", "the core counts both collisions");
        let open = OpenWindow::builder()
            .edit(move |model| collide(model, &command))
            .open();
        let index = SectionId::all()
            .iter().copied()
            .position(|section| section == SectionId::Shortcuts)
            .unwrap();
        assert_eq!(open.text(&format!("section-{index}-badge"), "text"), core);
    }

    /// Every section of the sidebar is drawn with its icon, as does: the icon is
    /// visible, Qt found it (a name it cannot resolve leaves an invalid, blank icon) and it has
    /// a size, so the title is indented the same on every row.
    fn every_sidebar_section_draws_its_icon() {
        let open = OpenWindow::open();
        let sections = open.state.pages().len();
        assert!(sections >= 8, "only {sections} sections");
        let mut pictures = std::collections::BTreeSet::new();
        for index in 0..sections {
            let icon = format!("section-{index}-icon");
            assert_eq!(open.text(&icon, "visible"), "true", "{icon} is hidden");
            open.painted_symbol(&icon);
            assert!(
                pictures.insert(open.symbol(&icon, "source").1.rgba),
                "{icon} repeats another section's picture"
            );
            assert!(
                open.number(&icon, "width") > 0.0 && open.number(&icon, "height") > 0.0,
                "{icon} has no size"
            );
            let x = open.number(&icon, "x");
            let first = open.number("section-0-icon", "x");
            assert!(
                (x - first).abs() < 0.5,
                "{icon} is not aligned with the first"
            );
        }
    }

    /// The selected section uses the native highlighted delegate; other rows stay unselected.
    fn the_open_section_uses_the_native_highlight_and_the_rest_is_bare() {
        let open = OpenWindow::open();
        let accent = open.text("sidebar", "accent");
        assert!(accent.starts_with('#'), "the accent is {accent:?}");
        for section in [
            SectionId::Spacing,
            SectionId::Shortcuts,
            SectionId::Mouse,
        ] {
            let active = open.show(section);
            for index in 0..open.state.pages().len() {
                let name = format!("section-{index}");
                let drawn = index == active;
                assert_eq!(
                    open.text(&name, "highlighted"),
                    drawn.to_string(),
                    "{section:?}: {name}"
                );
                assert!(
                    open.root.type_of(&format!("{name}-bar")).is_none(),
                    "{name} draws a bar"
                );
                // Text and icon never take the accent colour.
                assert_ne!(
                    open.text(&format!("{name}-title"), "color"),
                    accent,
                    "{name}-title is drawn in the accent colour"
                );
                assert!(
                    !open
                        .inks(&format!("{name}-icon"))
                        .contains(&accent.to_ascii_lowercase()[accent.len() - 6..]),
                    "{name}-icon is drawn in the accent colour"
                );
            }
        }
    }

    /// The Spacing page is a Plasma form: no row of it sits in a card. The Mouse page, whose
    /// switches carry a picture, draws the rows between two headings in one card, `Spacing::Related`
    /// apart (the tree's gap), and no row has a card of its own. A heading is outside the card.
    fn only_the_mouse_page_puts_the_rows_of_a_group_in_one_card() {
        let open = OpenWindow::open();
        // The rows of `page` that carry a switch, in runs between two headings or buttons.
        let runs = |page: usize| -> Vec<Vec<String>> {
            let mut runs: Vec<Vec<String>> = vec![Vec::new()];
            for row in &open.state.rows_of(page) {
                match (row.kind, row.anchor.clone()) {
                    (NodeKind::Group | NodeKind::Button, _) => runs.push(Vec::new()),
                    (_, Some(anchor))
                        if open.root.type_of(&format!("settings-row-{anchor}")).is_some() =>
                    {
                        runs.last_mut().expect("a run").push(anchor);
                    }
                    _ => {}
                }
            }
            runs.retain(|run| !run.is_empty());
            runs
        };

        let appearance = open.show(SectionId::Spacing);
        for anchor in runs(appearance).concat() {
            let card = format!("settings-row-{anchor}-card");
            assert!(
                open.root.type_of(&card).is_none() || open.text(&card, "visible") == "false",
                "the Appearance row {anchor} is drawn in a card"
            );
        }
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("shell-appearance.png");
            assert!(open.root.grab_png(&path), "the window renders to {path:?}");
        }

        let page = open.show(SectionId::Mouse);
        // The tree draws the rows of a group in the card of the group, a hairline apart:
        // no row has a card of its own.
        assert!(open.root.invoke("collectFrames"));
        let translation: serde_json::Value =
            serde_json::from_str(&open.text("preferences", "translation")).unwrap();
        let related = translation["measureHairline"].as_f64().unwrap();
        let mut cards = 0;
        for run in runs(page) {
            for (at, anchor) in run.iter().enumerate() {
                let card = format!("settings-row-{anchor}-card");
                assert_eq!(open.text(&card, "visible"), "false", "row {anchor}");
                if at > 0 {
                    let (name, above) = (
                        format!("settings-item-{anchor}"),
                        format!("settings-item-{}", run[at - 1]),
                    );
                    let gap = open.number(&name, "y")
                        - open.number(&above, "y")
                        - open.number(&above, "height");
                    assert!(
                        (gap - related).abs() < 0.5,
                        "rows {} and {anchor} of one card are {gap} px apart, the tree gives {related}",
                        run[at - 1]
                    );
                }
                cards += 1;
            }
        }
        assert!(cards >= 4, "{cards} rows of the Mouse page are in a card");
    }

    /// With no footer under it, the list stays inside the page column and does not run out of
    /// the window.
    fn the_list_stays_inside_the_page_column() {
        let open = OpenWindow::open();
        for section in [
            SectionId::Application,
            SectionId::Spacing,
            SectionId::Shortcuts,
            SectionId::Mouse,
        ] {
            open.show(section);
            let bottom = open.number("page", "y") + open.number("page", "height");
            let end = open.number("page-column", "height");
            assert!(
                bottom <= end + 0.5,
                "{section:?}: the list ends {} px under the page",
                bottom - end
            );
        }
    }

    /// A row the page disables (the margin size while the margins are off) is dimmed by its
    /// own text, not by a grey band: its label is drawn in another colour than the label of an
    /// enabled row, and no card or background stands behind it.
    fn a_disabled_row_dims_its_own_label_and_draws_no_band() {
        let open = OpenWindow::open();
        let page = open.show(SectionId::Spacing);
        let rows = open.state.rows_of(page);
        let (mut enabled_color, mut disabled) = (None, Vec::new());
        for (index, row) in rows.iter().enumerate() {
            let name = open.item(page, index);
            let label = format!("{name}-label");
            if row.kind == NodeKind::Group || open.root.type_of(&label).is_none() {
                continue;
            }
            let color = open.text(&label, "color");
            if row.enabled {
                enabled_color.get_or_insert(color);
            } else {
                assert_eq!(open.text(&name, "enabled"), "false");
                let card = format!("{name}-card");
                assert!(
                    open.root.type_of(&card).is_none() || open.text(&card, "visible") == "false",
                    "the disabled row {index} has a card"
                );
                disabled.push((index, color));
            }
        }
        let enabled_color = enabled_color.expect("the Spacing page has an enabled row");
        assert!(
            !disabled.is_empty(),
            "the Spacing page has no disabled row"
        );
        for (index, color) in disabled {
            assert_ne!(
                color, enabled_color,
                "the label of the disabled row {index} is not dimmed"
            );
        }
    }

    /// A command the page shows but does not edit is set in the fixed-width font.
    fn a_command_row_draws_its_command_in_the_fixed_width_font() {
        let open = OpenWindow::open();
        let page = open.show(SectionId::Spacing);
        let mut checked = 0;
        for (index, row) in open.state.rows_of(page).iter().enumerate() {
            if row.kind != NodeKind::Entry || row.enabled {
                continue;
            }
            let name = open.item(page, index);
            let command = format!("{name}-command");
            if open.root.type_of(&command).is_none() {
                continue;
            }
            assert_eq!(
                super::fixed_font::family_of(&open.text(&command, "font")),
                super::fixed_font::fixed_width_family(),
                "the command of {name} is not set in the fixed-width font"
            );
            checked += 1;
        }
        assert!(checked > 0, "the Spacing page draws no command row");
    }
}
