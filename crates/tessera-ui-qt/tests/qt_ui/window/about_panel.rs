// SPDX-License-Identifier: GPL-3.0-or-later
//! The About and diagnostics page (`qml/AboutPanel.qml`), loaded for real by the QML engine,
//! offscreen. The page is the tree `tessera_ui` declares for it (`pages::about`), drawn: the
//! tests read the tree the `AboutController` hands to QML and the controls that carry it, in
//! the compact window (430 px) where the card stacks its rows.

use crate::support;
use crate::support::fixtures::{
    OpenWindow, PinnedScheme, Probe, QmlProbe, State, diagnostic_summary, logged_on_stderr,
    wait_until_still,
};
use std::cell::RefCell;
use std::rc::Rc;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui_qt::platform::bridge;
use tessera_ui_qt::platform::shim::Root;

const WINDOWS: usize = 3;

struct Panel {
    root: Root,
    snapshot: Rc<RefCell<PreferencesModel>>,
    state: Rc<State>,
    _probe: QmlProbe,
}

impl Probe for Panel {
    fn root(&self) -> &Root {
        &self.root
    }
}

/// The page in a 430 × 480 window: narrow enough to stack the rows, short enough to scroll.
fn open_compact() -> Panel {
    open_compact_with(|_| {})
}

/// [`open_compact`] over a snapshot `edit` changes after the facts every page test shares.
fn open_compact_with(edit: impl FnOnce(&mut PreferencesModel) + 'static) -> Panel {
    open_sized(430, edit)
}

/// The page in a window `width` wide; compact below the width a card row needs.
fn open_sized(width: u32, edit: impl FnOnce(&mut PreferencesModel) + 'static) -> Panel {
    let compact = width < 700;
    let probe = QmlProbe::write_file(
        "AboutCompact.qml",
        &format!(
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport org.kde.kirigami as Kirigami\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {{\n objectName: \"wrapper\"\n width: {width}\n height: 480\n \
             visible: true\n property bool dark: Kirigami.Theme.backgroundColor.hslLightness < 0.5\n \
             property bool compact: {compact}\n AboutPanel {{ id: shown; anchors.fill: parent }}\n \
             PanelLayout {{ panel: shown; compact: {compact} }}\n \
             property string blocks: \"\"\n \
             function readBlocks() {{\n const found = [];\n const walk = item => {{\n \
             if (item.groupId !== undefined)\n for (let i = 0; i < item.parts.count; ++i) found.push(item.parts.get(i).key);\n \
             for (const child of item.children) walk(child);\n }};\n \
             walk(shown);\n blocks = found.join(\" \");\n return true;\n }}\n}}\n"
        ),
    );
    let window = OpenWindow::builder()
        .edit(|model| {
            model.debug.diagnostic_summary = Some(diagnostic_summary(model, WINDOWS));
            model.about.ui_provider = "qt".to_owned();
            model.about.session =
                tessera_ui::preferences::SessionKind::desktop(None, Some("wayland"));
            model.about.language = "English".to_owned();
            edit(model);
        })
        .open_at(&probe.url);
    let (root, snapshot, state) = (window.root, window.held, window.state);
    bridge::announce(bridge::Announcement::Refresh);
    wait_until_still(root);
    Panel {
        root,
        snapshot,
        state,
        _probe: probe,
    }
}

impl Panel {
    /// The tree the page draws, as the controller hands it to QML.
    fn data(&self) -> serde_json::Value {
        serde_json::from_str(&self.text("about-controller", "data")).expect("the page data")
    }

    /// The node of the page tree whose id ends with `suffix`.
    fn node(&self, suffix: &str) -> serde_json::Value {
        fn walk(node: &serde_json::Value, suffix: &str) -> Option<serde_json::Value> {
            if node["id"].as_str().is_some_and(|id| id.ends_with(suffix)) {
                return Some(node.clone());
            }
            node["children"]
                .as_array()?
                .iter()
                .find_map(|child| walk(child, suffix))
        }
        walk(&self.data()["tree"], suffix).unwrap_or_else(|| panic!("the tree has no {suffix}"))
    }

    /// The keys of the blocks the page draws, in their order.
    fn blocks(&self) -> String {
        assert!(self.root.invoke("readBlocks"));
        self.text("wrapper", "blocks")
    }

    /// What the node ending `suffix` says: its text, in the window's language.
    fn said(&self, suffix: &str) -> String {
        self.node(suffix)["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
}

crate::support::qt_tests! {
    /// The stacked identity card puts the copy button at the start of its own line, as the
    /// actions group of the core declares.
    fn the_stacked_copy_button_starts_its_line() {
        let panel = open_compact();
        assert_eq!(panel.number("about-copy", "x"), 0.0, "the button is at the left edge");
        assert!(
            panel.number("about-copy", "width") < panel.number("about-identity-grid", "width"),
            "the button keeps its own width"
        );
    }

    /// The folds of the help stand in their card without a QML warning: a delegate that reads
    /// its card before it has one logs `Cannot read property 'visibleChildren' of null`.
    fn the_page_opens_without_a_qml_warning() {
        let (panel, logged) = logged_on_stderr(open_compact);
        let _ = panel.text("diag-details", "label");
        assert!(!logged.contains("visibleChildren"), "the page logged: {logged}");
    }

    /// The visible help descriptions retain normal-text WCAG AA contrast in both window schemes,
    /// measured against the fill the FormCard draws behind them (not a nested control's).
    fn the_help_descriptions_read_at_aa_contrast_in_both_schemes() {

        let panel = open_compact();
        for fold in ["diag-details", "diag-recovery", "about-license-toggle"] {
            assert!(panel.root().emit(fold, "clicked"), "no {fold} fold");
            support::settle();
        }
        for (scheme, dark) in [("light", false), ("dark", true)] {
            let _theme = PinnedScheme::new(dark);
            assert_eq!(
                panel.text("about-page", "dark"),
                dark.to_string(),
                "{scheme}: the page follows the theme"
            );
            for label in ["diag-recovery-explains", "about-license-summary"] {
                assert_eq!(panel.text(label, "visible"), "true", "{scheme}: {label} is visible");
                let (text, ground) = (
                    panel.text(label, "color"),
                    panel.text("diag-help-card", "fill"),
                );
                let ratio = crate::support::colour::read_contrast(&text, &ground, [if dark { 30.0 } else { 252.0 }; 3]);
                assert!(
                    ratio >= crate::support::colour::MUTED_TEXT_RATIO,
                    "{scheme}: {label} {text} over the help card fill {ground} is {ratio:.2}:1, under {}:1",
                    crate::support::colour::MUTED_TEXT_RATIO
                );
            }
        }
    }

    /// The page is the tree of the core: the brand, the version line, the copy button, the
    /// Session group with its refresh button and its snapshot, and the facts the snapshot
    /// holds are the nodes `pages::about` declares, with the texts the core gives them.
    fn the_page_is_the_tree_the_core_declares() {
        let panel = open_compact();
        let tree = panel.data()["tree"].clone();
        assert!(
            tree["id"].as_str().is_some_and(|id| id.ends_with("/page:about")),
            "the page is the About page of the core: {tree}"
        );
        let about = panel.state.about();
        let english = |id: &str| panel.state.text(id);

        // The identity card: the name, the version and the license on one line, the copy button.
        assert_eq!(panel.said("card:identity/head/text/title"), english("ui-nav-brand"));
        assert_eq!(panel.text("about-brand", "text"), english("ui-nav-brand"));
        assert_eq!(panel.said("card:identity/head/text/line:0"), about.version_line());
        assert_eq!(panel.text("about-version", "text"), about.version_line());
        assert_eq!(
            panel.said("card:identity/actions/copy"),
            english("ui-button-about-copy")
        );
        assert_eq!(panel.text("about-copy", "text"), english("ui-button-about-copy"));
        let literal = english("ui-button-about-copy").replace('&', "&&");
        let dump = panel.root.tree_dump().expect("the identity card");
        assert!(dump.lines().any(|line| {
            let mut fields = line.split('\t');
            fields.nth(1).is_some_and(|kind| kind.contains("MnemonicLabel"))
                && fields.nth(5) == Some(literal.as_str())
        }), "the native mnemonic label must paint a literal ampersand");

        // The environment: a fact the session reported is its own text, one it did not says so.
        for (fact, shown) in [
            ("interface", "qt"),
            ("session", "Wayland"),
            ("window-manager", english("ui-about-unknown").as_str()),
            ("language", "English"),
        ] {
            let value = panel.node(&format!("chip:{fact}"));
            assert_eq!(
                value["value"].as_str().unwrap_or(value["text"].as_str().unwrap_or_default()),
                shown,
                "{fact}"
            );
            assert_eq!(panel.text(&format!("about-{fact}"), "text"), shown, "about-{fact}");
        }

        // The Session group: refresh, the state of the snapshot and the facts it holds.
        assert_eq!(panel.said("group:session/actions/refresh"), english("ui-debug-refresh"));
        assert_eq!(panel.text("diag-refresh", "text"), english("ui-debug-refresh"));
        assert_eq!(panel.said("group:session/snapshot"), about.diagnostics_state());
        assert_eq!(panel.text("diag-snapshot", "text"), about.diagnostics_state());
        for row in ["layout", "monitors", "windows"] {
            assert_eq!(
                panel.node(&format!("group:session/card/row:{row}"))["kind"],
                "ListRow",
                "{row} is a row of the group"
            );
        }
        // The core node carries the sentence, while the row shows the bare count beside its label.
        let windows_value = panel.said("group:session/card/row:windows/value");
        assert!(
            windows_value.contains(&WINDOWS.to_string()),
            "expected window count in {windows_value:?}"
        );
        assert_eq!(panel.text("diag-windows", "text"), WINDOWS.to_string());
        assert_eq!(
            panel.text("diag-windows-label", "text"),
            english("ui-debug-session-row-windows")
        );
        assert!(panel.snapshot.borrow().debug.diagnostic_summary.is_some());

        // A snapshot with nothing wrong says so, in the core's banner.
        assert_eq!(
            panel.said("group:warnings/card/row:none"),
            english("ui-debug-no-warnings")
        );
        assert_eq!(panel.text("diag-warnings", "text"), english("ui-debug-no-warnings"));

        // The help group: the recovery buttons side by side, the report, the license. A closed
        // fold has no body, so the reader opens each one first.
        for fold in ["diag-recovery", "diag-details", "about-license-toggle"] {
            assert!(panel.root().emit(fold, "clicked"), "no {fold} fold");
            support::settle();
        }
        for (suffix, object, id) in [
            (
                "help/card/recovery/body/buttons/reset-layouts",
                "diag-reset-layouts",
                "ui-button-reset-layouts",
            ),
            (
                "help/card/recovery/body/buttons/relaunch",
                "diag-relaunch",
                "ui-tray-relaunch",
            ),
            ("help/card/recovery/body/buttons/quit", "diag-quit", "ui-tray-quit"),
            (
                "help/card/report/body/actions/copy-report",
                "diag-copy",
                "ui-button-copy-debug-info",
            ),
            (
                "help/card/license/body/actions/view-license",
                "about-license-view",
                "ui-button-about-view-license",
            ),
        ] {
            assert_eq!(panel.said(suffix), english(id), "{suffix}");
            assert_eq!(panel.text(object, "text"), english(id), "{object}");
        }
        assert_eq!(
            panel.said("help/card/recovery/body/hint"),
            english("ui-debug-recovery-hint")
        );
    }

    /// The identity card takes its radius, border and padding from the drawn values of the
    /// realization (the `card` of `tessera-ui`), not from values of its own.
    fn the_identity_card_takes_its_shape_from_the_drawn_values() {
        let panel = open_compact();
        let card = panel.data()["drawn"]["card"].clone();
        let number = |object: &str, property: &str| panel.number(object, property);
        assert_eq!(number("about-identity-card", "radius"), card["radius"].as_f64().unwrap());
        assert_eq!(
            number("about-identity-card", "borderWidth"),
            card["borderWidth"].as_f64().unwrap()
        );
        assert!(
            number("about-identity", "height") >= 2.0 * card["paddingBlock"].as_f64().unwrap(),
            "the card holds its rows inside the padding the core gives it"
        );
    }

    /// The session health strip stands between the identity card and the Session group, four
    /// cards that share two columns where the window holds no more than 130 px a card (the
    /// real page is padded, so its 430 px window leaves the strip about 380).
    fn the_health_strip_draws_four_cards_under_the_identity() {
        let panel = open_sized(380, |_| {});
        let y = |object: &str| panel.corner(object)[1];
        let keys = ["compositor", "shortcuts", "reconciliation", "autostart"];
        let cards: Vec<String> = keys.iter().map(|key| format!("diag-health-{key}")).collect();
        assert!(
            y(&cards[0]) >= y("diag-health-heading") + panel.number("diag-health-heading", "height"),
            "the strip is under its title"
        );
        assert!(
            y(&cards[3]) + panel.number(&cards[3], "height") <= y("diag-session-heading"),
            "the strip is above the Session group"
        );
        assert_eq!(y(&cards[0]), y(&cards[1]), "two cards share the first line");
        assert!(y(&cards[2]) > y(&cards[0]), "the third card starts the second line");
        assert_eq!(y(&cards[2]), y(&cards[3]), "two cards share the second line");
    }

    /// A group's card stands right under its title (the title's own band is the gap, the page's
    /// spacing is only between groups), as the prototype's `h3 { margin: 0 0 8px }`.
    fn the_cards_stand_right_under_their_titles() {
        let panel = open_sized(1120, |_| {});
        let bottom = |object: &str| panel.corner(object)[1] + panel.number(object, "height");
        // A card of the strip keeps the margin the core draws a card with.
        let margin = f64::from(tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Kde).card.margin);
        for (title, below, margin) in [("diag-health-heading", "diag-health-compositor", margin), ("diag-help-title", "diag-help-card", 0.0)] {
            let gap = panel.corner(below)[1] - bottom(title);
            // The core places on whole pixels, so the band of the title can be a part of one taller.
            assert!((gap - margin).abs() < 1.0, "{below} is {gap} px under {title}");
        }
        let band = panel.number("diag-health-heading", "height") - 19.56;
        assert!((band - 8.0).abs() < 1.0, "the title leaves 8 px under its line, not {band}");
    }

    /// In the wide window the four cards stand in one line: a long title wraps inside its card
    /// instead of costing the strip a column.
    fn the_health_strip_keeps_four_cards_on_one_line_when_wide() {
        let panel = open_sized(1120, |_| {});
        let y = |key: &str| panel.number(&format!("diag-health-{key}"), "y");
        for key in ["shortcuts", "reconciliation", "autostart"] {
            assert_eq!(y("compositor"), y(key), "{key} shares the first line");
        }
    }

    /// Every card of the strip draws its glyph, the granted check included: a name Qt cannot
    /// resolve in the icon theme leaves an invalid, blank icon beside a coloured title.
    fn every_health_card_draws_its_icon() {
        let panel = open_compact_with(|model| {
            model.shortcuts.registration = tessera_ui::ShortcutRegistration::Registered;
            model.shortcuts.collisions.clear();
            model.application.autostart = tessera_ui::AutostartState::Enabled;
        });
        for key in ["compositor", "shortcuts", "reconciliation", "autostart"] {
            let icon = format!("diag-health-{key}-icon");
            assert_eq!(panel.text(&icon, "valid"), "true", "Qt cannot draw {icon}");
            assert!(
                panel.number(&icon, "width") > 0.0 && panel.number(&icon, "height") > 0.0,
                "{icon} has no size"
            );
        }
    }

    /// The refresh button has its own line under the title and above the card.
    fn the_refresh_button_is_under_the_title_and_above_the_card() {
        let panel = open_compact();
        assert!(
            panel.corner("diag-refresh")[1]
                >= panel.corner("diag-session-heading")[1]
                    + panel.number("diag-session-heading", "height"),
            "the button is on the title's line"
        );
        assert!(
            panel.corner("diag-refresh")[1] + panel.number("diag-refresh", "height")
                <= panel.corner("diag-session")[1],
            "the button is not above the card"
        );
    }

    /// Scrolled to its end, the page shows the license row whole, with room under it.
    fn the_license_row_is_whole_at_the_end_of_the_page() {
        let panel = open_compact();
        let (height, content) = (
            panel.number("about-view", "height"),
            panel.number("about-view", "contentHeight"),
        );
        assert!(content > height, "About does not scroll in this window");
        assert!(
            panel
                .root
                .set_text("about-view", "contentY", &(content - height).to_string())
        );
        support::settle();
        let card = panel.number("diag-help-card", "y") + panel.number("diag-help-card", "height");
        assert!(
            card + 4.0 <= content,
            "no room under the license row: {card} of {content}"
        );
    }

    /// Where no window manager is reached, the integration the session offers is the first
    /// group under the identity card, above the Session group, as the core puts it.
    fn without_a_window_manager_the_integration_comes_before_the_session() {
        let panel = open_compact_with(|model| {
            offer(model);
            model.debug.backend = Some(unreached());
        });
        assert!(panel.data()["tree"]["children"][3]["id"]
            .as_str()
            .is_some_and(|id| id.ends_with("/integration")));
        assert_eq!(panel.text("about-integration", "visible"), "true");
        assert!(panel.number("about-integration", "height") > 0.0);
        assert!(
            panel.corner("about-integration")[1] + panel.number("about-integration", "height")
                <= panel.corner("diag-session-heading")[1],
            "the integration is not above the Session group"
        );
        assert_eq!(
            panel.text("about-integration-title", "text"),
            panel.said("integration/card/title")
        );
        assert_eq!(
            panel.text("about-integration-install", "text"),
            panel.said("integration/action:install")
        );
    }

    /// The window manager goes and comes back while the page is open: the integration group moves
    /// over the Session group and under it again, and no block is drawn twice.
    fn the_integration_moves_when_the_window_manager_comes_or_goes() {
        let reached = open_compact_with(offer).blocks();
        let without = open_compact_with(|model| {
            offer(model);
            model.debug.backend = Some(unreached());
        })
        .blocks();
        assert_ne!(reached, without, "the group has two places");

        let panel = open_compact_with(offer);
        for (backend, expected) in [(Some(unreached()), &without), (None, &reached)] {
            panel.snapshot.borrow_mut().debug.backend = backend;
            bridge::announce(bridge::Announcement::Refresh);
            support::settle();
            assert_eq!(&panel.blocks(), expected);
        }
    }

    /// The integration group is a heading over a ruled card drawn as the Session card is: the
    /// title stands outside the card, and the card takes the same edges and row padding.
    fn the_integration_card_is_drawn_like_the_session_card() {
        let panel = open_compact_with(offer);
        let card = panel.data()["drawn"]["card"].clone();
        let pad = card["paddingBlock"].as_f64().unwrap();
        let n = |object: &str, property: &str| panel.number(object, property);
        let (x, width) = (n("about-integration-card", "x"), n("about-integration-card", "width"));
        assert!((x - n("diag-session", "x")).abs() <= 1.0, "card edge: {x}");
        assert!((width - n("diag-session", "width")).abs() <= 1.0, "card width: {width}");
        assert!(
            n("about-integration-heading", "y") + n("about-integration-heading", "height")
                <= n("about-integration-card", "y"),
            "the title stands outside the card"
        );
        // Two rows, each padded above and below, with a rule between them.
        assert!(n("about-integration-card", "height") >= 4.0 * pad, "rows carry no padding");
    }

    /// Where a window manager is reached, the integration follows the Session group.
    fn with_a_window_manager_the_integration_follows_the_session() {
        let panel = open_compact_with(offer);
        assert_eq!(panel.text("about-integration", "visible"), "true");
        assert!(
            panel.corner("about-integration")[1]
                >= panel.corner("diag-snapshot")[1] + panel.number("diag-snapshot", "height"),
            "the integration is not under the Session group"
        );
    }

    /// A session that offers no integration shows no integration group.
    fn without_an_offer_there_is_no_integration_group() {
        let panel = open_compact();
        assert!(
            panel.data()["tree"]["children"]
                .as_array()
                .is_some_and(|parts| parts.iter().all(|part| part["name"] != "integration")),
            "the tree declares no integration"
        );
        // The page is realized before the group is looked for; the tree has none, so none is drawn.
        panel.text("diag-session-heading", "visible");
        assert!(
            panel.root().text_of("about-integration", "visible").is_none(),
            "the page draws an integration group the tree does not declare"
        );
    }

    /// A press on the install asks the consent question and changes nothing; a no closes it
    /// with nothing done; a yes runs the change, and the group says how it ended.
    fn the_install_asks_first_and_runs_only_on_a_yes() {
        let fake =
            tessera_ui_test_support::test_support::FakeIntegration::new(tessera_ui::IntegrationState::Absent);
        let provider = std::sync::Arc::clone(&fake);
        let panel = open_compact_with(move |model| {
            model.debug.integration = Some(tessera_ui::IntegrationHandle::new(provider));
        });
        let applied = || fake.applied.load(std::sync::atomic::Ordering::SeqCst);

        assert!(panel.root.emit("about-integration-install", "clicked"));
        assert!(support::until(|| panel.text("about-consent", "opened") == "true"));
        assert_eq!(applied(), 0, "nothing runs before the reader answers");
        assert!(panel.root.emit("about-consent-cancel", "triggered"));
        assert!(support::until(|| panel.text("about-consent", "opened") == "false"));
        assert!(panel.data()["consent"].is_null(), "a no leaves no question asked");
        assert_eq!(applied(), 0, "a no changes nothing");

        assert!(panel.root.emit("about-integration-install", "clicked"));
        assert!(support::until(|| panel.text("about-consent", "opened") == "true"));
        assert!(panel.root.emit("about-consent-confirm", "triggered"));
        assert!(
            support::until(|| applied() == 1 && panel.data()["busy"] == false),
            "the confirmed change did not run to its end"
        );
        assert_eq!(panel.text("about-integration-result", "visible"), "true");
        assert_eq!(
            panel.text("about-integration-result", "text"),
            panel.data()["result"].as_str().unwrap_or_default()
        );
    }

    /// Without a tray service, the page warns in an accessible alert and keeps Quit in Recovery.
    fn without_a_tray_service_the_page_warns_and_keeps_quit() {
        let panel = open_compact_with(|model| {
            model.general.unavailable.insert(
                tessera_ui::preferences::edit::ControlId::ShowTrayIcon
                    .id()
                    .to_owned(),
                "StatusNotifierWatcher missing".to_owned(),
            );
        });
        let english = |id: &str| panel.state.text(id);

        assert_eq!(panel.text("diag-warnings-box", "visible"), "true");
        assert_eq!(panel.text("diag-warnings", "visible"), "true");
        let text = panel.text("diag-warnings", "text");
        assert!(text.contains(&english("error-app-tray")), "{text}");
        assert!(
            text.contains(&english("ui-tooltip-show-tray-icon")),
            "{text}"
        );
        assert_eq!(
            panel.root().accessible_name("diag-warnings").as_deref(),
            Some(text.as_str())
        );

        assert!(panel.root().emit("diag-recovery", "clicked"));
        support::settle();
        assert_eq!(panel.text("diag-quit", "visible"), "true");
        assert_eq!(panel.text("diag-quit", "text"), english("ui-tray-quit"));
    }
}

/// The session offers its opt-in integration, not yet installed.
fn offer(model: &mut PreferencesModel) {
    model.debug.integration = Some(tessera_ui::IntegrationHandle::new(
        tessera_ui_test_support::test_support::FakeIntegration::new(
            tessera_ui::IntegrationState::Absent,
        ),
    ));
}

/// A backend through which no window manager is reached: it claims no operation.
fn unreached() -> tessera_ui::preferences::BackendFacts {
    tessera_ui::preferences::BackendFacts {
        id: "gnome_wayland".to_owned(),
        experimental: true,
        capabilities: vec![("window-enumerate".to_owned(), "unavailable")],
    }
}
