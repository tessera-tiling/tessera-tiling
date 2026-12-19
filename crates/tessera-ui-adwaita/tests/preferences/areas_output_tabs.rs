// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! with two outputs the libadwaita "Areas and windows" page shows one tab per
//! monitor, in the order the core gives them, and a tab narrows the areas to its monitor.
//!
//! Needs a display: `TESSERA_REQUIRE_ADWAITA=1 the x11 live session cargo test -p
//! tessera-ui-adwaita --test areas_output_tabs`.

use crate::support;

use gtk4::prelude::*;
use support::{OpenPreferences, adwaita_look, find_by, named, texts_under};
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferenceTab, WindowPlacement, WorkspaceLayoutRow,
};

fn on(app: &str, window: u64, output: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: None,
        placement: Some(WindowPlacement {
            output: Some(output),
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), 0)
        }),
        workspace: Some(0),
    }
}

fn tab(root: &gtk4::Widget, name: &str) -> Option<gtk4::ToggleButton> {
    find_by(root, |tab: &gtk4::ToggleButton| {
        tab.label().is_some_and(|label| label == name)
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn two_outputs_show_their_tabs_and_a_tab_switches_the_areas() {
    const TEST: &str = "two_outputs_show_their_tabs_and_a_tab_switches_the_areas";
    if !(support::test_env::require_profile(TEST, &["x11-bare", "x11", "all", "gnome-wayland"])
        && support::libadwaita_or_unrun(TEST))
    {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(adwaita_look())
            .id("AdwOutputTabs")
            .model(|model| {
                model.active_tab = PreferenceTab::Session;
                model.workspace_layout_rows = vec![WorkspaceLayoutRow {
                    workspace: 0,
                    name: "Workspace 1".into(),
                    layout: tessera_core::layout::LayoutId::Tall,
                }];
                model.outputs = vec!["DP-2".into(), "DP-0".into()];
                model.monitors = vec![(1, "DP-2".into()), (2, "DP-0".into())];
                model.monitor_move_targets = model.monitors.clone();
            })
            .open_windows(OpenWindows::Listed(vec![
                on("Firefox", 1, 1),
                on("Mail", 2, 2),
            ]))
            .open();
        let root = open.window.upcast_ref::<gtk4::Widget>();
        let listed = |app: &str| {
            let mut texts = Vec::new();
            texts_under(&named::<gtk4::Widget>(root, "session.windows"), &mut texts);
            texts.iter().any(|text| text.starts_with(app))
        };

        let first = tab(root, "DP-2").expect("a tab for DP-2");
        let second = tab(root, "DP-0").expect("a tab for DP-0");
        let strip = first
            .ancestor(gtk4::FlowBox::static_type())
            .expect("the strip");
        assert_eq!(
            second.ancestor(gtk4::FlowBox::static_type()).as_ref(),
            Some(&strip),
            "both tabs sit in one strip, DP-2 first"
        );
        // One selector for the monitors: each monitor has one tab, and the page holds no
        // second strip that repeats them.
        let monitor_tabs: Vec<gtk4::ToggleButton> = support::widgets_under(root)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::ToggleButton>().ok())
            .filter(|toggle| {
                toggle
                    .label()
                    .is_some_and(|label| label == "DP-2" || label == "DP-0")
            })
            .collect();
        assert_eq!(
            monitor_tabs.len(),
            2,
            "each monitor has one tab, none duplicated"
        );
        assert!(first.is_active(), "the first monitor starts chosen");
        assert!(listed("Firefox") && !listed("Mail"));

        second.emit_clicked();
        support::settle();
        assert!(
            listed("Mail") && !listed("Firefox"),
            "the areas follow the tab"
        );
        // The tab is page state in the core (areas_state.rs: `Ok(None)` on a monitor press):
        // no `SelectScope(Output)` is emitted.
        assert!(open.changes.borrow().is_empty());
    });
}
