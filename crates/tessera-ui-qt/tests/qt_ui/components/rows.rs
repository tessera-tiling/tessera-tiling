// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{
    KEY_BACKTAB, KEY_DOWN, KEY_ESCAPE, OpenWindow, Probe, QmlProbe, SHIFT,
};
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesChange;

crate::support::qt_tests! {
    fn a_form_note_fills_its_track_while_other_controls_keep_their_width() {
        let qml = QmlProbe::write_file("FormTracks.qml", r#"
import QtQuick
import app.tesseratiling.tessera
Window {
    objectName: "form-tracks"
    width: 430; height: 300; visible: true
    readonly property bool noteFills: ShellActions.formTrackFill(true)
    readonly property bool controlFills: ShellActions.formTrackFill(false)
}"#);
        let open = OpenWindow::builder().locale("en").open_at(&qml.url);
        assert_eq!(open.text("form-tracks", "noteFills"), "true");
        assert_eq!(open.text("form-tracks", "controlFills"), "false");
    }

    /// The core sizes a switch compact; the page draws the switch of the row at that native
    /// size, and a row the core does not size so draws the regular one.
    fn a_switch_the_core_sizes_compact_is_drawn_compact() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let row = "settings-row-tiling.outer-margins";
        assert_eq!(open.text(row, "compact"), "true");
        let size = open.number(row, "compactHeight");
        assert!(size > 0.0, "the compact size is a native measure");
        assert_eq!(open.number(&format!("{row}-switch"), "height"), size);
    }

    /// A switch row of a KDE form has no least height (`.list.form>.row { min-height: 0 }`):
    /// one line of text and its padding, 39.5625 px in the design, within the 15% of the gate.
    /// The row has a short help: a long one takes a second line in a font wider than Plasma's.
    fn a_switch_row_of_one_line_is_as_high_as_its_line() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.notification_style = tessera_settings::NotificationStyle::Hud
            })
            .open();
        let _ = open.root.set_text("preferences", "width", "1120");
        open.show(SectionId::Application);
        support::settle();
        let height = open.number(&open.row("application.window-count-hud"), "height");
        assert!(
            (height - 39.5625).abs() <= 39.5625 * 0.15,
            "the row is {height} px high"
        );
    }

    fn every_mouse_switch_draws_its_diagram_with_the_catalog_sentence() {
        let open = OpenWindow::open();
        open.show(SectionId::Mouse);
        for (anchor, sentence) in [
            ("general.pointer-warp", "ui-diagram-mouse-follows-focus"),
            (
                "general.focus-follows-mouse",
                "ui-diagram-focus-follows-mouse",
            ),
            ("mouse.swaps-windows", "ui-diagram-mouse-swaps-windows"),
            ("mouse.resizes-windows", "ui-diagram-mouse-resizes-windows"),
        ] {
            let diagram = format!("{}-diagram", open.row(anchor));
            assert_eq!(
                open.text(&diagram, "width"),
                tessera_ui::preferences::diagram::DiagramGeometry::ROW_COLUMN_WIDTH.to_string(),
                "{anchor}"
            );
            let expected = open.state.text(sentence);
            assert_ne!(
                expected, sentence,
                "{anchor}: the sentence is in the catalog"
            );
            assert_eq!(
                open.root.accessible_name(&diagram).as_deref(),
                Some(expected.as_str()),
                "{anchor}: the diagram is named by the catalog sentence"
            );
            // The image is the neutral diagram, not the old QML stroke approximation.
            let model: serde_json::Value = serde_json::from_str(&open.text(&diagram, "shapes"))
                .expect("the picture is JSON");
            let image = format!("{diagram}-artwork");
            assert!(support::until(|| open.text(&image, "ready") == "true"), "{anchor}: Qt must render the neutral artwork");
            assert!(open.number(&image, "width") > 0.0, "{anchor}: image has visible extent");
            assert!(model["artwork"].is_object(), "{anchor}: the diagram uses shared artwork");
        }
        // A switch of another page carries no picture.
        open.show(SectionId::Spacing);
        let plain = format!("{}-diagram", open.row("tiling.outer-margins"));
        assert_eq!(open.text(&plain, "width"), "0");
    }

    /// The compact window has no room for the Mouse drawings: they go, with their space, and
    /// come back in the wide window.
    fn the_mouse_drawings_are_hidden_in_the_compact_window() {
        let open = OpenWindow::open();
        open.show(SectionId::Mouse);
        let diagram = format!("{}-diagram", open.row("mouse.swaps-windows"));
        assert_eq!(
            open.text(&diagram, "width"),
            tessera_ui::preferences::diagram::DiagramGeometry::ROW_COLUMN_WIDTH.to_string()
        );
        // The threshold comes from Rust; a wider one puts the window in the compact form.
        assert!(open.root.set_text("preferences", "compactWidth", "2000"));
        support::settle();
        assert_eq!(open.text("preferences", "compact"), "true");
        assert_eq!(open.text(&diagram, "width"), "0");
        assert_eq!(open.text(&diagram, "height"), "0");
        // With `TESSERA_QML_SCREENSHOT_DIR` set, the compact page is kept as a picture.
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("mouse-compact.png");
            assert!(open.root.grab_png(&path), "the window renders to {path:?}");
        }
        assert!(open.root.set_text("preferences", "compactWidth", "0"));
        support::settle();
        assert_eq!(
            open.text(&diagram, "width"),
            tessera_ui::preferences::diagram::DiagramGeometry::ROW_COLUMN_WIDTH.to_string()
        );
    }

    /// The drop-down stops at its longest option in the wide window and takes the whole
    /// control column in the compact one.
    fn a_choice_fills_the_row_in_the_compact_window() {
        // The row exists only where the host offers a look to choose (`auto` and two providers).
        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.ui_styles = vec![
                    tessera_ui::view_model::UiStyleChoice::AUTO,
                    tessera_ui::view_model::UiStyleChoice {
                        style: tessera_settings::UiStyle::new("gtk"),
                        label_id: tessera_i18n::ids::UI_UI_STYLE_GTK,
                    },
                    tessera_ui::view_model::UiStyleChoice {
                        style: tessera_settings::UiStyle::new("adwaita"),
                        label_id: tessera_i18n::ids::UI_UI_STYLE_ADWAITA,
                    },
                ];
            })
            .open();
        open.show(SectionId::Application);
        let box_name = format!("{}-box", open.row("application.ui-style"));
        let width = |open: &OpenWindow| -> f64 { open.text(&box_name, "width").parse().unwrap() };
        let wide = width(&open);
        assert!(open.root.set_text("preferences", "compactWidth", "2000"));
        support::settle();
        assert_eq!(open.text("preferences", "compact"), "true");
        let compact = width(&open);
        assert!(
            compact > wide + 1.0,
            "the box is {compact}px in the compact window and {wide}px in the wide one"
        );
    }

    fn the_autostart_switch_is_on_by_default_and_turns_off() {
        let open = OpenWindow::open();
        open.show(SectionId::Application);
        let name = open.row("application.autostart");
        assert_eq!(open.text(&name, "checked"), "true");
        assert!(open.root.set_text(&name, "checked", "false"));
        assert!(open.root.emit(&name, "toggled"));
        support::settle();
        assert_eq!(open.sent(), [PreferencesChange::SetAutostart(false)]);
    }

    fn a_switch_edit_reaches_the_change_channel() {
        let open = OpenWindow::open();
        open.show(SectionId::Mouse);
        let row = open.row("general.focus-follows-mouse");
        let name = row.clone();
        let target = open.text(&name, "checked") != "true";
        assert!(open.root.set_text(&name, "checked", &target.to_string()));
        assert!(open.root.emit(&name, "toggled"));
        support::settle();
        assert_eq!(
            open.sent(),
            [PreferencesChange::SetFocusFollowsMouse(target)]
        );
    }

    /// The Mouse page draws the picture GTK draws beside each option: the rows the shared
    /// factory builds name the diagram of their option, the delegate paints every stroke of it
    /// under the sentence the catalog gives (what a screen reader speaks), and no other row
    /// of the page carries one.
    fn the_mouse_page_shows_the_diagram_of_each_option_as_gtk_does() {
        let open = OpenWindow::open();
        let page = open.show(SectionId::Mouse);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let tree = open.state.tree(page).expect("the page has a tree");
        let rows = open.state.rows_of(page);
        let mut drawn = 0;
        // The pictures the shared page declares: each one carries its strokes and the sentence
        // that says what it shows.
        for node in tree.nodes().filter(|node| node.diagram.is_some()) {
            let diagram = node.diagram.as_ref().expect("the node has a picture");
            let said = node
                .text
                .as_ref()
                .expect("the picture says what it shows")
                .resolve(&localizer);
            let row = rows
                .iter()
                .find(|row| row.node.child("diagram") == node.id)
                .expect("the picture hangs under a row of the page");
            let anchor = row.anchor.clone().expect("the row has an anchor");
            let name = open.row(&anchor);
            let picture = format!("{name}-diagram");
            assert_eq!(
                open.text(&picture, "description"),
                said,
                "{anchor}: the picture is not named by the catalog sentence"
            );
            assert!(support::until(|| support::diagram::matches_shapes(open.root, &picture, diagram, &open.app().drawn())),
                "{anchor}: the diagram's windows and gap must match the neutral artwork");
            assert_eq!(
                open.root.accessible_name(&picture).as_deref(),
                Some(said.as_str()),
                "{anchor}: the picture has no accessible name"
            );
            drawn += 1;
        }
        assert_eq!(drawn, 4);
        // With `TESSERA_QML_SCREENSHOT_DIR` set the page is kept as a picture to look at.
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("mouse.png");
            assert!(open.root.grab_png(&path), "the window renders to {path:?}");
        }
        for (index, row) in open.state.rows_of(page).iter().enumerate() {
            let diagram = format!("{}-diagram", open.item(page, index));
            if !row.has_diagram && open.root.type_of(&diagram).is_some() {
                assert!(
                    open.text(&diagram, "shapes")
                        .is_empty(),
                    "row {index} draws a diagram its option has none of"
                );
            }
        }
    }

    fn a_refused_number_edit_shows_its_reason_under_the_control() {
        let refusing = std::rc::Rc::new(std::cell::Cell::new(true));
        let refuses = std::rc::Rc::clone(&refusing);
        let open = OpenWindow::builder()
            .judge(move |_, _| {
                if !refuses.get() {
                    return Ok(());
                }
                Err(tessera_ui::ChangeFailure::Rejected(
                    "refused by the session".to_owned(),
                ))
            })
            .open();
        open.show(SectionId::Spacing);
        let row = open.row("tiling.padding");
        let name = row.clone();
        let field = format!("{name}-field");
        let height = || open.item_bounds(&name)[3];
        let spoken = || {
            let names = open.root.accessible_names(&name).unwrap_or_default();
            names.contains("refused by the session")
        };
        let resting = height();
        assert!(!spoken(), "a row at rest has nothing to say");

        assert!(open.root.set_text(&field, "value", "25"));
        assert!(open.root.emit(&field, "valueModified"));
        let message = format!("{name}-message");
        assert!(
            support::until(|| open.root.text_of(&message, "animating").as_deref() == Some("true")),
            "the reason appears with its animation"
        );
        support::settle();
        // The tree carries the refusal under the row, and the row draws it under its control.
        assert!(
            open.text(&name, "statusMessage")
                .contains("refused by the session"),
            "the row says why: {:?}",
            open.text(&name, "statusMessage")
        );
        assert!(spoken(), "a screen reader reaches the reason");
        assert!(height() > resting, "the row makes room for the reason");

        refusing.set(false);
        assert!(open.root.set_text(&field, "value", "20"));
        assert!(open.root.emit(&field, "valueModified"));
        support::settle();
        assert_eq!(open.text(&name, "statusMessage"), "");
        assert!(!spoken(), "the reason leaves the accessibility tree");
        assert!(
            (height() - resting).abs() < 0.5,
            "the row is as tall as before: {} and {resting}",
            height()
        );
    }

    /// The window margin is a slider and a field on the same row; either one ends the edit with
    /// the change the session gets for that key.
    fn margin_has_a_slider_and_a_field_that_write_the_same_key() {
        use tessera_ui::uniform_margins;
        let open = OpenWindow::builder()
            .edit(|model| model.general.window_margins = true)
            .open();
        open.show(SectionId::Spacing);
        let row = open.row("spacing.margin-size");
        let (slider, field) = (format!("{row}-slider"), format!("{row}-field"));
        assert!(open.root.type_of(&slider).is_some(), "the row has a slider");
        assert!(open.root.type_of(&field).is_some(), "the row has a field");

        assert!(open.root.set_text(&slider, "value", "12"));
        assert!(open.root.emit(&slider, "moved"));
        support::settle();
        assert!(open.root.set_text(&field, "value", "20"));
        assert!(open.root.emit(&field, "valueModified"));
        support::settle();
        assert_eq!(
            open.sent(),
            vec![
                PreferencesChange::SetMargins(uniform_margins(true, 12)),
                PreferencesChange::SetMargins(uniform_margins(true, 20)),
            ]
        );
    }

    /// How long a notice stays is a number row of the Application page; it sends
    /// `SetHudDuration`.
    fn the_duration_row_sends_set_hud_duration() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.notification_style = tessera_settings::NotificationStyle::Hud
            })
            .open();
        open.show(SectionId::Application);
        let row = open.row("application.hud-duration");
        let field = format!("{row}-field");
        assert!(open.root.set_text(&field, "value", "2500"));
        assert!(open.root.emit(&field, "valueModified"));
        support::settle();
        assert_eq!(open.sent(), vec![PreferencesChange::SetHudDuration(2500)]);
    }

    /// The test button sends the change that shows a notice on the channel in use.
    fn test_notice_sends_the_test_change() {
        let open = OpenWindow::open();
        open.show(SectionId::Application);
        let row = open.row("application.test-notification");
        assert!(open.root.emit(&row, "clicked"));
        support::settle();
        assert_eq!(open.sent(), vec![PreferencesChange::TestNotification]);
    }

    /// Changing the look says it applies from the next start and offers the restart, which
    /// sends `Relaunch`.
    fn changing_the_look_says_next_start_and_offers_relaunch() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let second = tessera_settings::UiStyle::new("gtk");
        let offered = second.clone();
        let open = OpenWindow::builder()
            .edit(move |model| {
                // The looks a Linux build with two providers offers; the composition root
                // fills them.
                model.general.ui_styles = vec![
                    tessera_ui::view_model::UiStyleChoice::AUTO,
                    tessera_ui::view_model::UiStyleChoice {
                        style: offered,
                        label_id: tessera_i18n::ids::UI_UI_STYLE_GTK,
                    },
                    tessera_ui::view_model::UiStyleChoice {
                        style: tessera_settings::UiStyle::new("adwaita"),
                        label_id: tessera_i18n::ids::UI_UI_STYLE_ADWAITA,
                    },
                ];
            })
            .open();
        open.show(SectionId::Application);
        assert_eq!(open.text("style-restart", "visible"), "false");
        let row = open.row("application.ui-style");
        assert!(open.root.emit_int(&row, "activated", 1));
        support::settle();
        assert_eq!(open.sent(), vec![PreferencesChange::SetUiStyle(second)]);
        assert_eq!(open.text("style-restart", "visible"), "true");
        assert_eq!(
            open.text("style-restart-text", "text"),
            localizer.text("ui-style-next-start")
        );
        assert_eq!(
            open.text("style-relaunch", "text"),
            localizer.text("ui-button-relaunch-now")
        );
        assert!(open.root.emit("style-relaunch", "clicked"));
        support::settle();
        assert_eq!(open.sent().last(), Some(&PreferencesChange::Relaunch));
    }

    /// The spacing page paints the neutral picture for the current margins.
    fn the_appearance_page_draws_the_spacing_preview_of_the_layout_in_use() {
        use tessera_ui::preferences::Margins;
        use tessera_ui::preferences::pages::previews::{spacing_of, spacing_preview};
        use tessera_ui::preview::artwork::Playback;
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::view_model::UiModel;

        let mut model = UiModel::for_locale("en").preferences;
        model.general.screen_padding = Margins { top: 12, right: 12, bottom: 12, left: 12 };
        model.general.window_margins = true;
        model.general.window_margin_size = 8;
        let spacing = spacing_of(&model);
        let open = OpenWindow::builder().model(model).open();
        open.show(SectionId::About);
        assert_eq!(open.root.type_of("appearance-spacing-preview"), None);
        open.show(SectionId::Spacing);
        let image = "appearance-spacing-artwork";
        assert!(open.root.set_text(image, "reducedMotion", "true"));
        assert!(support::until(|| open.root.text_of(image, "ready").as_deref() == Some("true")));
        let width = open.number(image, "width").round() as u32;
        let height = open.number(image, "height").round() as u32;
        let dark = open.text(image, "dark") == "true";
        let drawn = &open.app().drawn();
        let node = spacing_preview(&NodeId::root(Surface::Preferences), spacing, drawn);
        let frame = node.preview.unwrap();
        let (cap, tall) = tessera_ui::preview::extent(&frame, drawn);
        let expected = frame.artwork(drawn, dark, false, cap, tall, Playback::Still)
            .unwrap().raster(width, height).unwrap();
        for (x, y) in [(0.25, 0.25), (0.5, 0.25), (0.75, 0.25), (0.25, 0.75), (0.5, 0.75), (0.75, 0.75)] {
            let px = (x * f64::from(width)) as usize;
            let py = (y * f64::from(height)) as usize;
            let rgba = &expected.rgba[(py * expected.width + px) * 4..][..4];
            let alpha = u16::from(rgba[3]);
            let want = [rgba[3], (u16::from(rgba[0]) * alpha / 255) as u8, (u16::from(rgba[1]) * alpha / 255) as u8, (u16::from(rgba[2]) * alpha / 255) as u8];
            let got = open.root.item_pixel(image, px as f64, py as f64).expect("spacing artwork paints");
            assert!((0..4).all(|i| got[i].abs_diff(want[i]) <= 12), "({px}, {py}): {got:?} != {want:?}");
        }
    }

    /// An adapter that cannot hide title bars leaves the section out (no note); with it, the
    /// group lists why some tiled windows keep their decorations, as the GTK tab does.
    fn the_decorations_group_shows_its_refusal_notes() {
        use tessera_ui::preferences::DecorationsSupport;

        let open = OpenWindow::open();
        let page = open.show(SectionId::Spacing);
        assert!(
            open.state
                .row_of(page, "spacing.window-decorations-unsupported")
                .is_none()
        );

        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.decorations_support = DecorationsSupport::Supported {
                    refusals: vec!["Dialogs keep their decorations.".to_owned()],
                };
            })
            .open();
        let page = open.show(SectionId::Spacing);
        // A note of a settings page is a label of its own, named by the note.
        let refused = "settings-note-spacing.window-decorations-refused.0";
        assert_eq!(
            open.text(refused, "text"),
            "Dialogs keep their decorations."
        );
        assert!(
            open.state
                .row_of(page, "spacing.window-decorations-unsupported")
                .is_none()
        );
    }

    /// The pop-up of a choice whose options explain themselves has the help of the option it
    /// shows as a native label under the box; the label follows `help` and goes with it.
    fn a_popup_shows_the_help_of_its_option_under_the_box() {
        let probe = QmlProbe::write_file(
            "ChoiceHelp.qml",
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {\n width: 700\n height: 300\n visible: true\n \
             property bool compact: false\n ChoiceRow {\n objectName: \"probe\"\n width: 640\n \
             label: \"Mode\"\n model: [\"One\", \"Two\", \"Three\", \"Four\"]\n \
             help: \"What one does.\"\n }\n}\n",
        );
        let open = OpenWindow::builder().open_at(&probe.url);
        assert_eq!(open.text("probe-help", "text"), "What one does.");
        assert_eq!(open.text("probe-help", "visible"), "true");
        let (box_bottom, help_top) = (
            open.number("probe-box", "y") + open.number("probe-box", "height"),
            open.number("probe-help", "y"),
        );
        assert!(help_top >= box_bottom, "the help ({help_top}) is under the box ({box_bottom})");

        assert!(open.root.set_text("probe", "help", "What two does."));
        support::settle();
        assert_eq!(open.text("probe-help", "text"), "What two does.");

        assert!(open.root.set_text("probe", "help", ""));
        support::settle();
        assert_eq!(open.text("probe-help", "visible"), "false");
    }

    /// Red when a reader hears what a closed box is for and not which option it holds.
    fn a_closed_box_says_its_chosen_option_to_a_reader() {
        let probe = QmlProbe::write_file(
            "ChoiceRead.qml",
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {\n width: 700\n height: 300\n visible: true\n \
             property bool compact: false\n ChoiceRow {\n objectName: \"probe\"\n width: 640\n \
             label: \"Mode\"\n model: [\"One\", \"Two\", \"Three\"]\n selected: 0\n \
             help: \"What it does.\"\n }\n}\n",
        );
        let open = OpenWindow::builder().open_at(&probe.url);
        for (selected, said) in [
            ("0", "One What it does."),
            ("2", "Three What it does."),
            ("-1", "What it does."),
        ] {
            assert!(open.root.set_text("probe", "selected", selected));
            support::settle();
            assert_eq!(open.root.accessible_name("probe-box").as_deref(), Some("Mode"));
            assert_eq!(open.root.accessible_description("probe-box").as_deref(), Some(said));
        }
    }

    /// Red when one key makes a reader hear the new option, the old one and the new one again.
    fn a_closed_box_says_each_new_option_once() {
        let probe = QmlProbe::write_file(
            "ChoiceOnce.qml",
            r#"import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: window
    objectName: "wrapper"
    width: 700; height: 300; visible: true
    property bool translated: false
    property int chosen: 0
    property string said: ""
    ChoiceBox {
        objectName: "probe"
        model: window.translated ? ["Um", "Dois"] : ["One", "Two"]
        selected: window.chosen
        onActivated: index => window.chosen = index
        Accessible.onDescriptionChanged: window.said += Accessible.description + ";"
    }
}"#,
        );
        let open = OpenWindow::builder().open_at(&probe.url);
        assert_eq!(open.root.accessible_description("probe").as_deref(), Some("One"));

        assert!(open.root.set_text("wrapper", "said", ""));
        assert!(open.root.press_key("probe", KEY_DOWN, 0, ""));
        support::settle();
        assert_eq!(open.text("wrapper", "chosen"), "1");
        assert_eq!(open.text("wrapper", "said"), "Two;");

        assert!(open.root.set_text("wrapper", "said", ""));
        assert!(open.root.set_text("wrapper", "translated", "true"));
        support::settle();
        assert_eq!(open.text("wrapper", "said"), "Dois;");
    }

    /// A colour that follows the system has a disabled entry and a swatch in the system accent.
    fn a_colour_that_follows_the_system_draws_the_system_accent() {
        let open = OpenWindow::open();
        open.show(SectionId::Application);
        let field = "settings-row-application.accent-color-field";
        assert_eq!(open.text(field, "visible"), "true");
        assert_eq!(open.text(field, "enabled"), "false");
        assert_eq!(open.text("color-swatch-fill", "color.a"), "1");
        assert_eq!(
            open.text("color-swatch-fill", "color"),
            open.text("color-swatch", "palette.highlight")
        );
    }

    fn a_custom_accent_appears_in_the_colour_entry() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.accent_follow = false;
                model.general.accent_color = "#336699".into();
            })
            .open();
        open.show(SectionId::Application);
        let field = "settings-row-application.accent-color-field";
        assert_eq!(open.text(field, "visible"), "true");
        assert_eq!(open.text(field, "enabled"), "true");
        assert_eq!(open.text(field, "text"), "#336699");
        assert_eq!(open.text("color-swatch-fill", "color"), "#336699");
    }

    fn a_number_out_of_range_says_why_in_the_focused_field() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let row = open.row("tiling.padding");
        let field = format!("{row}-field");
        assert!(open.root.emit(&field, "forceActiveFocus"));
        assert!(open.root.set_text(&format!("{field}-text"), "text", "99999"));
        assert!(open.root.emit(&format!("{field}-text"), "editingFinished"));
        support::settle();
        let reason = open.text(&row, "statusMessage");
        assert!(!reason.is_empty(), "the number was refused");
        let said = open.root.accessible_description(&field).unwrap_or_default();
        assert!(said.contains(&reason), "{said:?} does not say {reason:?}");
    }

    fn the_distance_from_one_side_says_its_unit() {
        let open = OpenWindow::builder()
            .edit(|model| model.general.screen_padding.top += 4)
            .open();
        open.show(SectionId::Spacing);
        let field = "settings-row-spacing.padding-top-field";
        let unit = open.state.text("ui-unit-pixels");
        let said = [
            open.root.accessible_name(field).unwrap_or_default(),
            open.root.accessible_description(field).unwrap_or_default(),
        ];
        assert!(said.iter().any(|text| text.contains(&unit)), "{said:?} does not say {unit:?}");
    }

    fn a_refused_colour_says_why_and_escape_brings_the_saved_one_back() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.accent_follow = false;
                model.general.accent_color = "#336699".into();
            })
            .open();
        open.show(SectionId::Application);
        let row = "settings-row-application.accent-color";
        let field = format!("{row}-field");
        assert!(open.root.emit(&field, "forceActiveFocus"));
        assert!(open.root.set_text(&field, "text", "abc"));
        assert!(open.root.emit(&field, "editingFinished"));
        support::settle();
        assert_eq!(open.text("color-swatch-fill", "color"), open.text("color-swatch", "palette.highlight"));
        assert_eq!(open.sent(), [], "a text that is no colour is not sent");
        let reason = open.text(row, "statusMessage");
        assert!(!reason.is_empty(), "nothing on the screen says why");
        let said = open.root.accessible_description(&field).unwrap_or_default();
        assert!(said.contains(&reason), "{said:?} does not say {reason:?}");
        assert!(open.root.press_key(&field, KEY_ESCAPE, 0, ""));
        support::settle();
        assert_eq!(open.text(&field, "text"), "#336699");
        assert_eq!(open.text(row, "statusMessage"), "");
    }

    fn shift_tab_leaves_a_text_field() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.accent_follow = false;
                model.general.accent_color = "#336699".into();
            })
            .open();
        open.show(SectionId::Application);
        let field = "settings-row-application.accent-color-field";
        assert!(open.root.emit(field, "forceActiveFocus"));
        assert!(support::until(|| open.text(field, "activeFocus") == "true"));
        open.root.press_key("", KEY_BACKTAB, SHIFT, "");
        support::settle();
        assert_eq!(open.text(field, "activeFocus"), "false", "the row gives the focus back to its field");
    }

}
