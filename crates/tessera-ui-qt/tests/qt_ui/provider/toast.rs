// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices the core declares, as the Qt bridge hands them to the QML: the fill and the
//! measures of the toast come from the core's drawn values and the time it stays from the
//! core's own lifetime, never from a literal of the library.
//!
//! The bridge's own notices module (`src/preferences/toast.rs`) is covered by its unit
//! tests; the QML reaches the same function through `Bus.toastStyle`, which `components::shell`
//! exercises on the real engine.

use serde_json::Value;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::pages::notices;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, WindowPlacement, WorkspaceLayoutRow};
use tessera_ui::toolkit::component::{Level, NodeKind};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ChangeFailure, SectionId};
use tessera_ui_qt::palette;
use tessera_ui_qt::platform::shim::{self, Politeness};

use crate::support;
use crate::support::fixtures::{KEY_TAB, OpenWindow, Probe};

fn millis(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).expect("the lifetime of a toast fits in milliseconds")
}

crate::support::qt_tests! {
    /// The toast sits where the node the core declares for it says: centred across, against the
    /// foot of the window, the distance the core's drawn values give. The distance is the
    /// anchor's, not a value the QML picks.
    fn the_toast_sits_where_its_node_anchors_it() {
        let drawn = tessera_ui_test_support::test_support::DRAWN_PROBE;
        let gap = drawn.toast.edge_gap;
        assert_ne!(gap, DrawnValues::DEFAULT.toast.edge_gap, "the probe gap equals the default");
        let open = OpenWindow::builder()
            .drawn(drawn)
            .judge(|_, _| {
                Err(ChangeFailure::NotSaved {
                    message: "not saved".to_owned(),
                    detail: "disk full".to_owned(),
                })
            })
            .open();
        open.show(SectionId::Mouse);
        let row = open.row("general.focus-follows-mouse");
        let target = open.text(&row, "checked") != "true";
        assert!(open.root.set_text(&row, "checked", &target.to_string()));
        assert!(open.root.emit(&row, "toggled"));
        support::settle();
        assert_eq!(open.text("toast", "visible"), "true");
        let (x, y) = (open.number("toast", "x"), open.number("toast", "y"));
        let (width, height) = (open.number("toast", "width"), open.number("toast", "height"));
        let (parent_width, parent_height) =
            (open.number("toast", "parent.width"), open.number("toast", "parent.height"));
        assert!((x - ((parent_width - width) / 2.0).round()).abs() < 1.0, "x {x}");
        assert!(
            (y - (parent_height - height - f64::from(gap))).abs() < 1.0,
            "the toast is {} from the foot, the core says {gap}",
            parent_height - height - y
        );
    }

    /// Showing an undo toast leaves keyboard focus on the active control, and Tab reaches Undo.
    fn showing_an_undo_toast_keeps_focus_and_tab_reaches_undo() {
        let listed = |window, area, app: &str, workspace| OpenWindowRow {
            identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
            app_name: None,
            size: None,
            app: app.to_owned(),
            instance: String::new(),
            title: None,
            placement: Some(WindowPlacement {
                output: None,
                state: tessera_ui::preferences::PlacementState::Tiled,
                ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
            }),
            workspace: Some(workspace),
        };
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
                listed(11, 0, "Firefox", 0),
                listed(12, 1, "Terminal", 1),
            ]))
            .open();
        open.choose(SectionId::Session);

        assert!(open.root.emit("areas-search", "forceActiveFocus"));
        assert!(
            support::until(|| open.text("areas-search", "activeFocus") == "true"),
            "the search field never took focus"
        );

        assert!(open.root.emit_int("areas-move-11", "activated", 0));
        assert!(
            support::until(|| {
                open.text("toast", "visible") == "true" && open.text("areas-undo", "visible") == "true"
            }),
            "moving a window never showed the undo toast"
        );

        assert_eq!(
            open.text("areas-search", "activeFocus"),
            "true",
            "showing an undo toast must keep focus on the active control"
        );
        assert_eq!(
            open.text("areas-undo", "activeFocus"),
            "false",
            "showing an undo toast must not move focus to Undo"
        );

        // The test walks the Tab chain, not the notice's lifetime: the chain is ten stops long and
        // a host under load takes longer than the nine seconds the notice stays.
        // The core times the notice: holding it keeps it while the walk goes on.
        let app = tessera_ui_qt::platform::bridge::app().expect("the window runs");
        let toast = app.controller().page_toast_id().expect("the move floated a page notice");
        app.post(tessera_ui::preferences::window_controller::WindowInput::PageToastHeld {
            toast,
            held: true,
        });
        let mut reached = false;
        for _ in 0..32 {
            assert!(open.root.press_key("", KEY_TAB, 0, ""));
            support::until(|| {
                open.text("areas-undo", "activeFocus") == "true"
                    || open.text("areas-search", "activeFocus") != "true"
            });
            support::settle();
            if open.text("areas-undo", "activeFocus") == "true" {
                reached = true;
                break;
            }
        }
        assert!(reached, "Tab never moved focus to the toast Undo button");
    }

    /// A toast is spoken as it shows: its text, politely for a notice, so a screen reader says
    /// it without the focus going there.
    fn a_toast_announces_its_text_politely() {
        hear_the_toast(false);
    }

    /// A failure toast is spoken assertively.
    fn a_failure_toast_announces_its_text_assertively() {
        hear_the_toast(true);
    }
}

/// Toggles a Mouse row in a window whose session saves the change or, with `failure`, cannot,
/// and checks the one announcement the toast makes. One window per test: the harness keeps
/// every window a test loads until it ends, and each one's toast hears the bus.
fn hear_the_toast(failure: bool) {
    let mut builder = OpenWindow::builder();
    if failure {
        builder = builder.judge(|_, _| {
            Err(ChangeFailure::NotSaved {
                message: "not saved".to_owned(),
                detail: "disk full".to_owned(),
            })
        });
    }
    let open = builder.open();
    open.show(SectionId::Mouse);
    let row = open.row("general.focus-follows-mouse");
    let target = open.text(&row, "checked") != "true";
    shim::record_announcements(true);
    assert!(open.root.set_text(&row, "checked", &target.to_string()));
    assert!(open.root.emit(&row, "toggled"));
    let shown = support::until(|| open.text("toast", "visible") == "true");
    support::settle();
    let heard = shim::take_announcements();
    shim::record_announcements(false);
    assert!(shown, "the edit never floated its toast");
    assert_eq!(open.text("toast", "error"), failure.to_string());
    let politeness = if failure {
        Politeness::Assertive
    } else {
        Politeness::Polite
    };
    assert_eq!(
        heard,
        vec![(politeness, open.text("toast-message", "text"))]
    );
}
