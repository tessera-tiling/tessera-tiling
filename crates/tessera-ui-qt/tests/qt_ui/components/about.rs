// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{Probe, QmlProbe, art_keys};
use tessera_ui::preferences::{DiagnosticRow, PreferencesModel};
use tessera_ui::view_model::UiModel;
use tessera_ui::{SectionId, ShortcutAction, ShortcutCollisionRow};
use tessera_ui_qt::platform::{bridge, shim};

use super::common::{ABOUT_URL, ACCESSIBLE_HEADING, Panel, a_summary, open_panel};

#[derive(Default)]
struct RecordingOpener(std::sync::Mutex<Vec<tessera_ui::OpenRequest>>);

impl tessera_ui::Opener for RecordingOpener {
    fn open(&self, request: tessera_ui::OpenRequest) -> Result<(), tessera_ui::OpenError> {
        self.0.lock().expect("opener lock").push(request);
        Ok(())
    }
}

/// The lines of the warnings card of the tree the page draws, in the order the core gives them.
fn banner_lines(panel: &Panel) -> Vec<String> {
    let data: serde_json::Value =
        serde_json::from_str(&panel.text("about-controller", "data")).expect("the page data");
    fn warnings(node: &serde_json::Value) -> Option<&serde_json::Value> {
        if node["id"]
            .as_str()
            .is_some_and(|id| id.ends_with("/group:warnings"))
        {
            return Some(node);
        }
        node["children"].as_array()?.iter().find_map(warnings)
    }
    let group = warnings(&data["tree"]).expect("the page declares its warnings");
    let card = group["children"]
        .as_array()
        .expect("the warnings group has children")
        .iter()
        .find(|child| child["name"] == "card")
        .expect("the warnings group has a card");
    card["children"]
        .as_array()
        .expect("the warnings card has rows")
        .iter()
        .map(|row| {
            let title = row["text"].as_str().unwrap_or_default();
            let note = row["children"]
                .as_array()
                .and_then(|children| children.iter().find(|child| child["name"] == "description"))
                .and_then(|note| note["value"].as_str().or_else(|| note["text"].as_str()))
                .filter(|note| !note.is_empty());
            match note {
                Some(note) if !title.is_empty() => format!("{title} — {note}"),
                Some(note) => note.to_owned(),
                None => title.to_owned(),
            }
        })
        .collect()
}

/// The About page in a window of 900 × 480: short enough that the page scrolls, wide
/// enough for the two-column session card.
/// `.row .ctl` of the prototype: the way to Shortcuts is the control of the conflicts row, right
/// of its title and note and on their line, not a button under the card's rows.
fn assert_button_beside_conflicts(panel: &Panel, at: &str) {
    let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
    assert!(
        panel.visible("diag-open-shortcuts"),
        "{at}: the button shows"
    );
    assert!(
        n("diag-open-shortcuts", "x")
            >= n("diag-conflicts-copy", "x") + n("diag-conflicts-copy", "width"),
        "{at}: the button is right of the conflicts title"
    );
    assert!(
        n("diag-open-shortcuts", "y")
            < n("diag-conflicts-copy", "y") + n("diag-conflicts-copy", "height"),
        "{at}: the button is on the conflicts row, not under it"
    );
}

/// The About page over `model`, in the window that places its parts.
pub(super) fn open_about(model: PreferencesModel) -> (QmlProbe, Panel) {
    let probe = QmlProbe::write_file(
        "AboutScroll.qml",
        "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
         QQC2.ApplicationWindow {\n objectName: \"wrapper\"\n width: 900\n height: 480\n \
         visible: true\n property bool compact: false\n AboutPanel { id: shown; anchors.fill: parent }\n \
         PanelLayout { panel: shown; compact: false }\n}\n",
    );
    let panel = open_panel(&probe.url, model);
    (probe, panel)
}

fn open_about_in_window() -> (QmlProbe, Panel) {
    let (probe, panel) = open_about(UiModel::for_locale("en").preferences);
    panel.change(|model| model.debug.diagnostic_summary = Some(a_summary(model, 3, Vec::new())));
    panel.refresh();
    (probe, panel)
}

crate::support::qt_tests! {
    fn portal_contrast_changes_reach_the_open_window() {
        if std::env::var_os("TESSERA_TEST_PORTAL_TRANSITIONS").is_none() {
            support::unrun::Unrun::Profile("requires isolated KDE portal session".into())
                .skip("portal_contrast_changes_reach_the_open_window");
            return;
        }
        const SCHEMA: &str = "org.gnome.desktop.a11y.interface";
        const KEY: &str = "high-contrast";
        let get = std::process::Command::new("gsettings").args(["get", SCHEMA, KEY]).output().expect("read contrast");
        assert!(get.status.success());
        struct Restore(String);
        impl Drop for Restore {
            fn drop(&mut self) {
                let _ = std::process::Command::new("gsettings").args(["set", SCHEMA, KEY, &self.0]).status();
            }
        }
        let _restore = Restore(String::from_utf8(get.stdout).expect("contrast value").trim().to_owned());
        let probe = QmlProbe::write_file("StateTextContrast.qml", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/StateTextContrast.qml")));
        let open = crate::support::fixtures::OpenWindow::builder().open_at(&probe.url);
        for value in ["false", "true", "false"] {
            assert!(std::process::Command::new("gsettings").args(["set", SCHEMA, KEY, value]).status().expect("set contrast").success());
            assert!(support::until(|| open.text("state-text-window", "moreContrast") == value), "portal contrast did not become {value}");
        }
    }

    fn failure_text_reads_on_its_drawn_ground_in_both_schemes() {
        use crate::support::fixtures::{OpenWindow, PinnedScheme};
        use crate::support::colour::read_contrast;
        let fixture = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/StateTextContrast.qml"));
        for dark in [false, true] {
            let _scheme = PinnedScheme::new(dark);
            let probe = QmlProbe::write_file("StateTextContrast.qml", fixture);
            crate::qml_diagnostics::without_window_diagnostics(&[("HelpFolds.qml:", "TypeError:")], || {
                let open = OpenWindow::builder().open_at(&probe.url);
                if std::env::var_os("TESSERA_REQUIRE_HIGH_CONTRAST").is_some() {
                    assert!(support::until(|| open.text("state-text-window", "moreContrast") == "true"), "Qt did not observe high contrast");
                }
                for (label, ground, property) in [
                    ("about-status", "state-text-window", "pageGround"),
                    ("diag-problem-contrast", "diag-warnings-card", "fill"),
                    ("settings-row-contrast-reason", "state-text-window", "pageGround"),
                    ("tree-failure", "state-text-window", "pageGround"),
                ] {
                    assert!(support::until(|| open.root.text_of(label, "visible").as_deref() == Some("true")), "{label} is not drawn; dark={dark}");
                    let ink = open.text(label, "color");
                    let fill = open.text(ground, property);
                    let ratio = read_contrast(&ink, &fill, [if dark { 30.0 } else { 252.0 }; 3]);
                    eprintln!("Qt state caption {label} dark={dark}: {ratio:.2}:1");
                    assert!(ratio >= 4.5, "{label}: {ink} on {fill} is {ratio:.2}:1; dark={dark}");
                }
            });
        }
    }

    fn the_update_notice_opens_release_notes() {
        use crate::support::fixtures::OpenWindow;
        use std::rc::Rc;
        let mut model = UiModel::for_locale("en").preferences;
        model.general.updates.available = Some("1.1".into());
        let opener = Rc::new(RecordingOpener::default());
        let mut session = OpenWindow::builder().model(model).locale("en").session();
        session.services.opener = opener.clone();
        let state = session.state();
        session.register(&state);
        let root = support::load(ABOUT_URL).expect("About panel loads");
        support::settle();
        assert!(support::until(|| root.text_of("about-banner-new-version-action", "visible").as_deref() == Some("true")));
        assert!(root.emit("about-banner-new-version-action", "clicked"));
        support::settle();
        assert_eq!(opener.0.lock().unwrap().as_slice(), &[tessera_ui::OpenRequest {
            target: tessera_ui::OpenTarget::Url(tessera_ui::preferences::Updates::release_url("1.1").unwrap()),
        }]);
    }

    fn an_available_update_appears_above_the_identity() {
        let mut model = UiModel::for_locale("en").preferences;
        model.general.updates.available = Some("1.1".into());
        let (_probe, panel) = open_about(model);
        assert!(support::until(|| panel.visible("about-banner-new-version")));
        assert!(panel.text("about-banner-new-version", "text").contains("1.1"));
        assert!(panel.visible("about-banner-new-version-action"));
        let banner = panel.root.item_rect("about-banner-new-version").expect("banner");
        let identity = panel.root.item_rect("about-identity").expect("identity");
        assert!(banner[1] + banner[3] <= identity[1]);
    }

    fn the_about_mark_is_the_real_tessera_icon_not_the_layouts_stand_in() {
        let panel = open_panel(ABOUT_URL, UiModel::for_locale("en").preferences);
        let key = panel.painted_symbol("about-mark");
        let data = serde_json::from_str(&panel.text("about-controller", "data")).expect("the page data");
        assert!(
            art_keys(&data, "symbol", "ownapplication").contains(&key),
            "the About mark draws the application's own symbol"
        );
        assert!(panel.visible("about-mark"));
    }

    /// Copy draws the symbol of its node.
    fn the_copy_button_draws_the_symbol_of_its_node() {
        let panel = open_panel(ABOUT_URL, UiModel::for_locale("en").preferences);
        let key = panel.symbol("about-copy", "icon.source").0;
        let data = serde_json::from_str(&panel.text("about-controller", "data")).expect("the page data");
        let node = panel.text("about-copy", "nodeId");
        assert!(art_keys(&data, "id", &node).contains(&key));
    }

    fn the_diagnostics_page_says_what_the_session_reports() {
        let model = UiModel::for_locale("en").preferences;
        let panel = open_panel(ABOUT_URL, model.clone());
        let english = |id: &str| panel.state.text(id);

        // The page scrolls: the ScrollView sizes its content from its one child, which holds
        // every card including the integration panel. With a second child it had no height.
        let page = panel.text("about-page", "contentHeight");
        assert!(
            page.parse::<f64>().is_ok_and(|height| height > 0.0),
            "the diagnostics page has no content height: {page}"
        );

        // No snapshot yet: the page says so, shows the session card with all three rows saying
        // unknown, and declares no warnings banner.
        assert_eq!(
            panel.text("diag-snapshot", "text"),
            panel.state.about().diagnostics_state()
        );
        assert!(panel.visible("diag-session"));
        assert!(panel.visible("diag-layout"));
        assert!(panel.visible("diag-monitors"));
        assert!(panel.visible("diag-windows"));
        assert_eq!(panel.text("diag-layout", "text"), english("ui-about-unknown"));
        assert_eq!(panel.text("diag-monitors", "text"), english("ui-about-unknown"));
        assert_eq!(panel.text("diag-windows", "text"), english("ui-about-unknown"));
        assert!(!panel.exists("diag-warnings-box"), "nothing to warn about yet");

        // A snapshot with no problem: the page says the check found none.
        panel
            .change(|model| model.debug.diagnostic_summary = Some(a_summary(model, 3, Vec::new())));
        panel.refresh();
        assert_eq!(
            panel.text("diag-snapshot", "text"),
            panel.state.about().diagnostics_state()
        );
        assert!(panel.visible("diag-session"));
        assert_eq!(panel.text("diag-windows", "text"), "3");
        assert_eq!(
            panel.text("diag-warnings", "text"),
            english("ui-debug-no-warnings")
        );
        assert!(!panel.exists("diag-open-shortcuts"));

        // A configuration warning, a shortcut conflict and a failed write: the core's banner
        // lists the problems first, then the conflicts under their count, then the failure, and
        // the way to Shortcuts under them.
        panel.change(|model| {
            model.debug.diagnostic_summary = Some(a_summary(
                model,
                7,
                vec![DiagnosticRow {
                    message_id: tessera_i18n::ids::UI_ABOUT_WARNING_SAVE_FAILED,
                    args: vec![("detail", "bad selector".to_owned())],
                }],
            ));
            model.shortcuts.collisions.push(ShortcutCollisionRow {
                command: ShortcutAction::CycleLayoutForward.action_id().into(),
                accelerator: "<Super>space".to_owned(),
                owner: "org.example.Owner".to_owned(),
            });
            model.debug.last_write_failure = Some("disk full".to_owned());
        });
        panel.refresh();
        let lines = banner_lines(&panel);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[0].contains("bad selector"), "{lines:?}");
        assert!(
            lines[1].contains(
                &panel
                    .state
                    .diagnostics()
                    .conflicts_title()
                    .expect("one conflict")
            ),
            "{lines:?}"
        );
        assert!(
            lines[1].contains(&english("hud-problem-held")),
            "{lines:?}"
        );
        assert!(lines[2].contains("disk full"), "{lines:?}");
        assert_eq!(panel.text("diag-warnings", "text"), lines.join("\n"));
        assert_eq!(panel.text("diag-windows", "text"), "7");
        // The brand is a heading a reader can jump to, as in GTK.
        assert_eq!(
            panel.root.accessible_role("about-brand"),
            Some(ACCESSIBLE_HEADING),
            "about-brand is a heading"
        );
        assert!(panel.visible("diag-open-shortcuts"));
        assert_eq!(
            panel.text("diag-open-shortcuts", "text"),
            english("ui-button-debug-open-shortcuts")
        );
        assert_button_beside_conflicts(&panel, "the page alone");
        // The session group names the layout in use and the monitors.
        assert!(panel.visible("diag-layout"));
        assert_eq!(
            panel.text("diag-layout", "description"),
            panel
                .state
                .diagnostics()
                .layout_text()
                .expect("a snapshot names the layout")
        );
        assert_eq!(
            panel.text("diag-monitors", "description"),
            english("ui-about-unknown"),
            "a snapshot with no monitor says unknown"
        );
        // The page has a refresh button; pressing it reads the session again and says so.
        assert!(panel.visible("diag-refresh"));
        assert!(!panel.visible("about-status"));
        panel.click("diag-refresh");
        assert!(support::until(|| panel.visible("about-status")));
        // The way to Shortcuts opens the Shortcuts page: the window controller shows it, not
        // About, so it is the last press of the panel.
        panel.click("diag-open-shortcuts");
        assert_eq!(
            bridge::app().expect("the window has its controller").controller().shown(),
            SectionId::Shortcuts
        );
    }

    /// The About page with a conflict in a window of each width, kept as evidence when
    /// `TESSERA_QML_SCREENSHOT_DIR` is set: the warnings, the button in the conflicts row.
    fn the_conflicts_row_has_its_button_at_both_widths() {
        let spec = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES;
        for width in [430, spec.compact_width() + 1] {
            let compact = spec.is_compact(width);
            let probe = QmlProbe::write_file(
                "AboutWide.qml",
                &format!(
                    "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
                 QQC2.ApplicationWindow {{\n objectName: \"wrapper\"\n width: {width}\n height: 900\n \
                 visible: true\n property bool compact: {compact}\n AboutPanel {{ id: shown; anchors.fill: parent }}\n \
                 PanelLayout {{ panel: shown; compact: {compact} }}\n}}\n"
                ),
            );
            let panel = open_panel(&probe.url, UiModel::for_locale("en").preferences);
            panel.change(|model| {
                model.shortcuts.collisions.push(ShortcutCollisionRow {
                    command: ShortcutAction::CycleLayoutForward.action_id().into(),
                    accelerator: "<Super>space".to_owned(),
                    owner: "org.example.Owner".to_owned(),
                });
            });
            panel.refresh();
            if let Some(dir) = support::fixtures::kept_screenshot_dir() {
                let path = dir.join(format!("about-{width}.png"));
                assert!(panel.root.grab_png(&path), "the window renders to {path:?}");
            }
            assert_button_beside_conflicts(&panel, &format!("{width} px"));
        }
    }

    /// The Session card: every label at the card's left edge, in one column, with room
    /// between it and its value, which fills the rest and ends at the card's right edge.
    fn the_about_session_card_keeps_its_labels_left_and_apart_from_values() {
        let (_probe, panel) = open_about_in_window();
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        let mut rows = 0;
        for (label, value) in [
            ("diag-layout-label", "diag-layout"),
            ("diag-monitors-label", "diag-monitors"),
            ("diag-windows-label", "diag-windows"),
        ] {
            if !panel.visible(value) {
                continue;
            }
            rows += 1;
            assert_eq!(n(label, "x"), 0.0, "{label} sits at the card's left edge");
            let gap = n(value, "x") - (n(label, "x") + n(label, "width"));
            assert!(gap >= 4.0, "{label} touches {value}: gap {gap} px");
            assert!(
                (n(value, "x") + n(value, "width") - n(&value.replace("diag-", "diag-row-"), "width")).abs() < 0.5,
                "{value} ends at the card's right edge"
            );
        }
        assert!(rows >= 2, "the Session card shows too few rows");
    }

    /// The identity card takes the core's padding of its own look (`DrawnValues::identity`),
    /// not the one of a form row, and draws the name at `Text::Brand` against the body.
    fn the_identity_card_follows_the_core_padding_and_type() {
        let (_probe, panel) = open_about_in_window();
        let font = |object: &str| -> (f64, u32) {
            let font = panel.text(object, "font");
            let fields: Vec<&str> = font.split(',').collect();
            (fields[1].parse().unwrap(), fields[4].parse().unwrap())
        };
        let identity = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.identity;
        assert_eq!(
            panel.text("about-identity", "padInline").parse::<f64>().unwrap(),
            f64::from(identity.padding_inline)
        );
        assert_eq!(
            panel.text("about-identity", "padBlock").parse::<f64>().unwrap(),
            f64::from(identity.padding_block)
        );
        let (brand, weight) = font("about-brand");
        let (version, _) = font("about-version");
        let brand_em = f64::from(tessera_ui::toolkit::names::Text::Brand.em_permille()) / 1000.0;
        assert!((brand / version - brand_em).abs() < 0.01, "brand {brand} pt, body {version} pt");
        assert_eq!(
            weight,
            u32::from(tessera_ui::toolkit::layout::Weight::Heading.css()),
            "the name is drawn at the weight of its node"
        );
        let (chip, _) = font("about-interface");
        assert!(chip < version, "a chip is smaller than the body: {chip} pt");
    }

    /// `.row { min-height: 50px }`: each row of the Session card is at least the core's least row.
    fn the_session_rows_are_at_least_the_least_row_high() {
        let (_probe, panel) = open_about_in_window();
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        let least = n("diag-session", "leastRow");
        for row in ["diag-row-layout", "diag-row-monitors", "diag-row-windows"] {
            // The row's own margins stand inside the least row.
            let high = n(row, "height") + 2.0 * n(row, "padBlock");
            assert!(high >= least - 1.0, "{row} is {high} px high, least row {least} px");
        }
    }

    /// The refresh button has its own line under the section title, above the card.
    fn the_about_refresh_button_is_on_its_own_line_under_the_session_title() {
        let (_probe, panel) = open_about_in_window();
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        assert!(
            panel.root.corner("diag-refresh")[1]
                >= panel.root.corner("diag-session-heading")[1] + n("diag-session-heading", "height"),
            "the button is under the title, not on its line"
        );
        assert!(
            panel.root.corner("diag-refresh")[1] + n("diag-refresh", "height") <= panel.root.corner("diag-session")[1],
            "the button is above the card"
        );
    }

    /// The refresh button sits where its group's `align` puts it: the end of its line, flush
    /// with the right edge of the card under it.
    fn the_refresh_button_stands_at_the_end_the_core_declares() {
        let (_probe, panel) = open_about_in_window();
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        let (button, card) = (
            n("diag-refresh", "x") + n("diag-refresh", "width"),
            n("diag-session", "x") + n("diag-session", "width"),
        );
        assert!((button - card).abs() < 1.0, "button ends at {button}, the card at {card}");
        assert!(n("diag-refresh", "x") > 0.0, "the button does not fill the line");
    }

    /// The copy button is centered on the identity row as the card declares, and keeps its own
    /// width at the right of the head.
    fn the_copy_button_is_centered_on_the_identity_row() {
        let (_probe, panel) = open_about_in_window();
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        let [left, top] = panel.root.corner("about-identity-grid");
        let [x, y] = panel.root.corner("about-copy");
        let middle = y - top + n("about-copy", "height") / 2.0;
        assert!(
            (middle - n("about-identity-grid", "height") / 2.0).abs() < 1.0,
            "the button is centered across the row, at {middle}"
        );
        let end = x - left + n("about-copy", "width");
        assert!((end - n("about-identity-grid", "width")).abs() < 1.0, "the button ends the row");
    }

    /// The integration buttons end their line as the group declares, at the card's right edge.
    fn the_integration_buttons_end_at_the_card_edge() {
        let (_probe, panel) = open_about_in_window();
        panel.change(|model| {
            model.debug.integration = Some(tessera_ui::IntegrationHandle::new(
                tessera_ui_test_support::test_support::FakeIntegration::new(tessera_ui::IntegrationState::Absent),
            ));
        });
        panel.refresh();
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        let end = n("about-integration-actions", "x") + n("about-integration-actions", "width");
        let card = n("about-integration-card", "x") + n("about-integration-card", "width");
        assert!((end - card).abs() < 1.0, "buttons end at {end}, the card at {card}");
        assert!(n("about-integration-actions", "x") > 0.0, "the buttons do not fill the line");
    }

    /// Scrolled to its end, the page shows its last card whole, with room under it.
    fn the_about_license_row_is_whole_at_the_end_of_the_page() {
        let (_probe, panel) = open_about_in_window();
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        let (height, content) = (n("about-view", "height"), n("about-view", "contentHeight"));
        assert!(content > height, "About does not scroll in this window");
        assert!(
            panel
                .root
                .set_text("about-view", "contentY", &(content - height).to_string())
        );
        support::settle();
        let top = n("about-view", "contentY");
        assert!(
            (top + height - content).abs() < 1.0,
            "the view cannot reach the end"
        );
        let card = n("diag-help-card", "y") + n("diag-help-card", "height");
        assert!(
            card + 4.0 <= content,
            "no room under the license row: {card} of {content}"
        );
    }

    fn diagnostics_lists_what_the_system_does_not_offer() {
        let mut model = UiModel::for_locale("en").preferences;
        model
            .general
            .unavailable
            .insert("workspaces.assignments".into(), "Cannot move".into());
        model
            .general
            .unavailable
            .insert("rules.click-picker".into(), "No picker".into());
        let (_probe, panel) = open_about(model);
        let group = panel.state.diagnostics().hidden_controls_group();
        assert_eq!(group.rows.len(), 2);
        assert_eq!(panel.text("diag-hidden-title", "title"), group.title);
        // The title is a heading of the page, outside the card, and the hint follows it; the
        // command of the hint is in monospace.
        assert_eq!(
            panel.root.type_of("diag-hidden-title").as_deref(),
            Some("GroupHeading")
        );
        assert_eq!(
            panel.root.accessible_role("diag-hidden-title"),
            Some(ACCESSIBLE_HEADING)
        );
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        let session = panel.root.corner("diag-session")[1] + n("diag-session", "height");
        assert!(
            panel.root.corner("diag-hidden-title")[1] >= session - 0.5
                && panel.root.corner("diag-hidden-hint")[1]
                    >= panel.root.corner("diag-hidden-title")[1] + n("diag-hidden-title", "height") - 0.5
                && panel.root.corner("diag-hidden")[1]
                    >= panel.root.corner("diag-hidden-hint")[1] + n("diag-hidden-hint", "height") - 0.5,
            "the title and the hint stand between the session and the card, not in it"
        );
        assert_eq!(
            panel.text("diag-hidden-hint", "text"),
            group
                .hint
                .replace("tessera --debug-info", "<code>tessera --debug-info</code>")
        );
        assert_eq!(panel.text("diag-hidden-hint", "textFormat"), "RichText");
        assert!(!panel.visible("diag-hidden-none"));
        for (position, row) in group.rows.iter().enumerate() {
            let name = format!("diag-hidden-{position}");
            assert!(panel.visible(&name), "{name} is listed");
            assert_eq!(panel.text(&name, "text"), row.title);
            assert_eq!(panel.text(&name, "description"), row.reason);
        }
        assert!(!panel.exists("diag-hidden-2"));

        // With nothing missing the group says so and lists no row.
        panel.change(|model| model.general.unavailable.clear());
        panel.refresh();
        assert!(panel.visible("diag-hidden-none"));
        assert_eq!(
            panel.text("diag-hidden-none", "text"),
            panel.state.text("ui-about-hidden-none")
        );
        assert!(!panel.exists("diag-hidden-0"));
    }

    fn the_report_is_closed_until_asked_for_and_copy_puts_exactly_the_report_on_the_clipboard() {
        // In a real window so the client owns a surface and `Ui.host` exists: the clipboard
        // offer then carries a real input serial instead of serial 0, which KWin refuses.
        let (_probe, panel) = open_about_in_window();
        let report = panel.state.diagnostics().report();
        assert!(report.len() > 100, "{report}");

        assert_eq!(panel.text("diag-details", "collapsed"), "true");
        let title = panel.state.text("ui-section-debug-details");
        assert_eq!(
            panel.root.accessible_name("diag-details").as_deref(),
            Some(title.as_str()),
            "the header button is named after its section"
        );
        assert_eq!(
            panel.root.accessible_expanded("diag-details"),
            Some(false),
            "the header says closed: probe code {} (-1 no child, -2 no interface, -3 no state)",
            panel.root.accessible_expanded_code("diag-details")
        );
        assert_eq!(
            panel.root.accessible_name("diag-report").as_deref(),
            Some(title.as_str()),
            "the report text area has a name a reader can announce"
        );
        assert!(!panel.visible("diag-report"), "the report starts closed");
        // The privacy note is no longer drawn beside the closed fold (the report's card has no
        // header to carry it); a reader still hears it as the fold's description.
        assert_eq!(
            panel.text("diag-details", "spokenNote"),
            panel.state.text("ui-debug-privacy-warning"),
            "a reader hears the privacy warning before the report is opened"
        );
        assert_eq!(panel.text("diag-details", "statusMessage"), "");
        panel.click("diag-details");
        assert_eq!(panel.text("diag-details", "collapsed"), "false");
        assert_eq!(
            panel.root.accessible_expanded("diag-details"),
            Some(true),
            "a reader hears the open section as open"
        );
        assert!(panel.visible("diag-report"));
        assert_eq!(panel.text("diag-report", "text"), report);

        // The open report follows a refresh: what is on screen is what copy would put.
        panel
            .change(|model| model.debug.diagnostic_summary = Some(a_summary(model, 5, Vec::new())));
        let refreshed = panel.state.diagnostics().report();
        assert_ne!(refreshed, report, "the edit changes the report");
        panel.refresh();
        assert_eq!(
            panel.text("diag-report", "text"),
            refreshed,
            "the open report shows the refreshed session, not the one it opened with"
        );
        let report = refreshed;

        panel.click("diag-details");
        assert_eq!(panel.text("diag-details", "collapsed"), "true");
        assert_eq!(
            panel.root.accessible_expanded("diag-details"),
            Some(false),
            "a reader hears the closed section as closed"
        );

        // The copy button is under the report, inside the fold: closed, it is gone.
        assert!(
            !panel.visible("diag-copy"),
            "the closed fold shows its button"
        );
        assert!(!panel.visible("about-status"));
        panel.click("diag-details");
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        assert!(panel.visible("diag-copy"), "the open fold has its button");
        assert!(
            panel.root.corner("diag-copy")[1] >= panel.root.corner("diag-report")[1] + n("diag-report", "height") - 0.5,
            "the button is under the report"
        );
        assert_eq!(
            panel.text("diag-copy", "text"),
            panel.state.text("ui-button-copy-debug-info")
        );
        assert_eq!(
            panel.root.accessible_name("diag-copy").as_deref(),
            Some(panel.state.text("ui-button-copy-debug-info").as_str())
        );
        assert!(!panel.visible("about-status"));
        let private_kwin = std::env::var("QT_QPA_PLATFORM").is_ok_and(|platform| platform == "wayland")
            && std::env::var("TESSERA_TEST_ENV")
                .is_ok_and(|env| env.starts_with("kwin-wayland:"));
        if private_kwin && !support::input::inject_serial_for(panel.root) {
            support::unrun::Unrun::Profile(
                "ydotool does not send a key on this session, so the Wayland clipboard gets no input serial".into(),
            )
            .skip("About report clipboard copy");
            return;
        }
        shim::clipboard_set("not the report");
        panel.click("diag-copy");
        assert_eq!(
            shim::clipboard_text(),
            report,
            "copy puts the report, and only the report, on the clipboard"
        );
        assert!(support::until(|| panel.visible("about-status")));
        // The core says how the copy ended: confirmed when this process still owns the offer,
        // the clipboard's refusal otherwise (an offscreen platform never owns it).
        let owned = shim::clipboard_owned();
        let ended = if owned {
            panel.state.text("ui-debug-copy-confirmed")
        } else {
            panel.state.text(tessera_ui::ClipboardFailure::NotKept.message_id().as_ref())
        };
        assert_eq!(panel.text("about-status", "text"), ended);
    }

    fn the_recovery_buttons_run_their_actions() {
        let panel = open_panel(ABOUT_URL, UiModel::for_locale("en").preferences);
        // Recovery is a help group: folded until the reader opens it, and a closed fold has no
        // body at all.
        assert_eq!(panel.text("diag-recovery", "collapsed"), "true");
        assert!(!panel.visible("diag-relaunch"));
        panel.click("diag-recovery");
        assert_eq!(
            panel.text("diag-relaunch", "text"),
            panel.state.text("ui-tray-relaunch")
        );
        assert!(panel.changes.borrow().is_empty());
        assert!(panel.visible("diag-relaunch"));
        assert!(panel.visible("diag-reset-layouts"));

        // Relaunch and quit are the tray's changes, sent through the session's change port.
        panel.click("diag-relaunch");
        assert_eq!(
            *panel.changes.borrow(),
            [tessera_ui::preferences::PreferencesChange::Relaunch]
        );

        assert_eq!(
            panel.text("diag-quit", "text"),
            panel.state.text("ui-tray-quit")
        );
        panel.click("diag-quit");
        assert_eq!(
            *panel.changes.borrow(),
            [
                tessera_ui::preferences::PreferencesChange::Relaunch,
                tessera_ui::preferences::PreferencesChange::Quit
            ]
        );
    }

    /// The recovery fold says in a paragraph what restoring does, and the two commands sit
    /// side by side under it.
    fn the_recovery_fold_explains_and_lays_its_buttons_side_by_side() {
        let panel = open_panel(ABOUT_URL, UiModel::for_locale("en").preferences);
        assert!(!panel.visible("diag-recovery-explains"));
        panel.click("diag-recovery");
        assert_eq!(
            panel.text("diag-recovery-explains", "text"),
            panel.state.text("ui-debug-recovery-hint")
        );
        assert_eq!(
            panel.text("diag-reset-layouts", "text"),
            panel.state.text("ui-button-reset-layouts")
        );
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        assert!(
            n("diag-relaunch", "x") > n("diag-reset-layouts", "x"),
            "the buttons share a line"
        );
        assert!(
            (n("diag-relaunch", "y") - n("diag-reset-layouts", "y")).abs() < 1.0,
            "the buttons share a line"
        );
        assert!(
            n("diag-quit", "x") > n("diag-relaunch", "x")
                && (n("diag-quit", "y") - n("diag-reset-layouts", "y")).abs() < 1.0,
            "the quit button joins the line"
        );
        assert!(n("diag-reset-layouts", "y") >= 0.0);
    }
}
