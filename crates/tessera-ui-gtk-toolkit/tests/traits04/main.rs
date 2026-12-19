// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The GTK provider shows what the core declares for two parts of the preferences window:
//! one monitor topology with one tab per monitor, and the Layouts behavior groups open, without
//! a `Fold`.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test traits04 -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferenceTab, WindowPlacement, WorkspaceLayoutRow,
};
use tessera_ui_gtk_toolkit::preferences::PlainLook;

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

/// Two outputs give one strip of tabs, one tab per monitor, all inside one monitor-scope
/// card: no second strip or card repeats the monitors.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn two_outputs_show_one_scope_card_without_duplicate_tabs() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = support::OpenPreferences::builder(Rc::new(PlainLook))
            .id("traits04.tabs")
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
        let tabs: Vec<gtk4::ToggleButton> = support::widgets_under(root)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::ToggleButton>().ok())
            .filter(|toggle| {
                toggle
                    .label()
                    .is_some_and(|label| label.ends_with("DP-2") || label.ends_with("DP-0"))
            })
            .collect();
        assert_eq!(tabs.len(), 2, "each monitor has one tab, none duplicated");
        let strip = tabs[0]
            .ancestor(gtk4::FlowBox::static_type())
            .expect("the strip");
        assert_eq!(
            tabs[1].ancestor(gtk4::FlowBox::static_type()).as_ref(),
            Some(&strip),
            "both tabs sit in one strip"
        );
        // The monitors live in the one scope card the core draws: the strip of tabs sits in
        // it, and no second card repeats the monitors.
        let cards = support::widgets_under(root)
            .into_iter()
            .filter(|widget| widget.has_css_class("tessera-mon-scope"))
            .collect::<Vec<_>>();
        assert_eq!(cards.len(), 1, "one monitor-scope card, drawn once");
        let in_card = tabs
            .iter()
            .filter(|tab| {
                let mut node = tab.parent();
                while let Some(widget) = node {
                    if widget == cards[0] {
                        return true;
                    }
                    node = widget.parent();
                }
                false
            })
            .count();
        assert_eq!(in_card, tabs.len(), "every tab sits in the one scope card");
    });
}

/// The behavior groups of Layouts — new windows, limits and the folder of the reader's
/// layouts — stand open: no `Fold` hides one and a control of each is in sight.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_three_behavior_groups_are_open_without_folds() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = support::OpenPreferences::open("traits04.layouts", "en");
        let page = open.page(SectionId::Layouts);
        let stack = support::find_stack_with(open.window.upcast_ref(), SectionId::Layouts.id())
            .expect("the sections stack exists");
        stack.set_visible_child_name(SectionId::Layouts.id());
        support::settle();
        let widgets = support::widgets_under(&page);
        assert!(
            widgets
                .iter()
                .all(|widget| !widget.has_css_class("tessera-fold")),
            "no fold hides a behavior group"
        );
        for anchor in [
            "layouts.resize-interval",
            "layouts.min-width",
            "layouts.custom-layouts-folder",
        ] {
            let control = support::find_present(&page, anchor)
                .unwrap_or_else(|| panic!("{anchor} is mounted without opening a fold"));
            assert!(support::is_shown(&control), "{anchor} stands in sight");
        }
    });
}
