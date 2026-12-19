// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Move to…" drop-down of a window row is a regular line, as the prototype draws it:
//! libadwaita's stylesheet sets a bold weight on the toggle button of a plain `GtkDropDown`,
//! and the page must override it.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test narrow_width -- --test-threads=1 row_dropdown_weight::`.

use std::rc::Rc;

use gtk4::pango::Weight;
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferenceTab, PreferencesModel, WindowPlacement,
    WorkspaceLayoutRow,
};
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

use crate::support::{self, DISPLAY_PROFILES, adwaita_look, en_localizer, wait_until};
use crate::test_env;

fn windows() -> OpenWindows {
    OpenWindows::Listed(vec![OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class("Firefox"),
        app_name: None,
        size: None,
        app: "Firefox".into(),
        instance: "firefox".into(),
        title: Some("Docs".into()),
        placement: Some(WindowPlacement::new(
            tessera_core::layout::WindowId::new(1),
            0,
        )),
        workspace: Some(0),
    }])
}

fn dropdowns(widget: &gtk4::Widget, found: &mut Vec<gtk4::DropDown>) {
    if let Some(dropdown) = widget.downcast_ref::<gtk4::DropDown>() {
        found.push(dropdown.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        dropdowns(&current, found);
        child = current.next_sibling();
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_move_to_dropdown_of_a_window_row_is_not_bold() {
    if !test_env::require_profile("row_dropdown_weight", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("the_move_to_dropdown_of_a_window_row_is_not_bold") {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.AdwRowDropdownWeight");
        let mut model = PreferencesModel::from_config(Settings::default(), &en_localizer());
        model.active_tab = PreferenceTab::Session;
        model.workspace_layout_rows = (0..2)
            .map(|workspace| WorkspaceLayoutRow {
                workspace,
                name: format!("Workspace {}", workspace + 1),
                layout: tessera_core::layout::LayoutId::Tall,
            })
            .collect();
        let snapshot = model.clone();
        configure_application_with_look(
            &app,
            adwaita_look(),
            model,
            PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(())))
                .with_open_windows(Rc::new(windows)),
        );
        app.activate_action("preferences", None);
        assert!(wait_until(|| app.windows().len() == 1));
        let window = app.windows()[0].clone();
        window.set_default_size(WindowSpec::PREFERENCES.width() as i32, 900);
        window.present();
        let root = window.clone().upcast::<gtk4::Widget>();
        support::settle_for(80, std::time::Duration::from_millis(10));

        let mut found = Vec::new();
        dropdowns(&root, &mut found);
        let row_dropdowns: Vec<_> = found
            .iter()
            .filter(|dropdown| dropdown.is_mapped() && dropdown.widget_name() == "1")
            .collect();
        assert!(
            !row_dropdowns.is_empty(),
            "the window row has its drop-down; found {:?}",
            found
                .iter()
                .map(|d| (d.widget_name(), d.is_mapped()))
                .collect::<Vec<_>>()
        );
        for dropdown in row_dropdowns {
            let button = dropdown.first_child().expect("a drop-down has its button");
            let weight = button
                .pango_context()
                .font_description()
                .map(|d| d.weight());
            assert_eq!(weight, Some(Weight::Normal), "the button is a regular line");
        }
        window.destroy();
    });
}
