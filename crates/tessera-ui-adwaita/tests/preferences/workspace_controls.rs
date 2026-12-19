// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget-level proof that the per-workspace controls of the Layouts tab emit
//! the exact `PreferencesChange` values the session applies.
//!
//! The controls live in a GTK stack, so this needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_workspace_controls`.

use crate::support;

use crate::support::find_named;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::{PreferencesChange, PreferencesModel, WorkspaceLayoutRow};
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

fn named<T: IsA<gtk4::Widget>>(root: &gtk4::Widget, name: &str) -> T {
    find_named(root, name)
        .unwrap_or_else(|| panic!("no control named {name}"))
        .downcast()
        .expect("the control has the expected type")
}

/// A model with two workspaces.
fn model_with_workspaces() -> PreferencesModel {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &crate::support::en_localizer(),
    );
    model.active_tab = tessera_ui::SectionId::Layouts;
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = vec![
        WorkspaceLayoutRow {
            workspace: 0,
            name: "Web".into(),
            layout: LayoutId::Tall,
        },
        WorkspaceLayoutRow {
            workspace: 1,
            name: "Code".into(),
            layout: LayoutId::Wide,
        },
    ];
    model
}

/// The layout names a dropdown lists, in its own order: the page decides which layouts a
/// workspace may take, so the position of a layout is read from the control, not assumed.
fn listed(dropdown: &gtk4::Widget) -> Vec<String> {
    let model = dropdown
        .property::<Option<gtk4::gio::ListModel>>("model")
        .expect("the dropdown has a model");
    (0..model.n_items())
        .filter_map(|position| model.item(position))
        .filter_map(|item| item.downcast::<gtk4::StringObject>().ok())
        .map(|item| item.string().to_string())
        .collect()
}

/// The position of `layout` in what `dropdown` lists.
fn layout_index(dropdown: &gtk4::Widget, layout: LayoutId) -> u32 {
    let name = tessera_i18n::Localizer::with_locale("en")
        .text(tessera_ui::preferences::layout_message(layout).as_str());
    let names = listed(dropdown);
    names
        .iter()
        .position(|listed| *listed == name)
        .unwrap_or_else(|| panic!("{name} is not offered: {names:?}")) as u32
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_per_workspace_controls_emit_exact_changes() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display");
        // The switch and the dropdown are a `Switch` and a `DropDown` in the plain look, a
        // `SwitchRow` and a `ComboRow` in libadwaita: both answer to `active` and `selected`.
        for (style, look) in support::looks() {
            let app = support::application(format!(
                "app.tesseratiling.test.preferences_workspace_controls.{style}"
            ));

            // The session keeps what it confirmed, and the snapshot the page is built from holds
            // it: a switch the page did not follow would be put back.
            let model = Rc::new(RefCell::new(model_with_workspaces()));
            let changes = Rc::new(RefCell::new(Vec::new()));
            let services = PreferencesServices::new(
                Rc::new({
                    let model = Rc::clone(&model);
                    move || model.borrow().clone()
                }),
                Rc::new({
                    let (model, sink) = (Rc::clone(&model), changes.clone());
                    move |change| {
                        match &change {
                            PreferencesChange::SetPerWorkspaceLayouts(on) => {
                                model.borrow_mut().per_workspace_layouts = *on;
                            }
                            PreferencesChange::SetWorkspaceLayout { workspace, layout } => {
                                for row in &mut model.borrow_mut().workspace_layout_rows {
                                    if row.workspace == *workspace {
                                        row.layout = *layout;
                                    }
                                }
                            }
                            _ => {}
                        }
                        sink.borrow_mut().push(change);
                        Ok(())
                    }
                }),
            );
            let window = present_preferences_with_services(&app, look.as_ref(), &services);
            let root = window.upcast_ref::<gtk4::Widget>();

            // The switch turns the per-workspace layouts on and off.
            let toggle: gtk4::Widget = named(root, "layouts.workspace-layouts");
            assert!(
                toggle.property::<bool>("active"),
                "{style}: the model already has them on"
            );
            toggle.set_property("active", false);
            assert_eq!(
                changes.borrow().last(),
                Some(&PreferencesChange::SetPerWorkspaceLayouts(false)),
                "{style}: the switch reports the value it moved to"
            );

            // The table has one row while the switch is off, and a row per workspace after.
            assert!(
                support::find_named(root, "layouts.workspace-layout-1").is_none(),
                "{style}: the per-workspace rows are gone while the switch is off"
            );
            toggle.set_property("active", true);
            assert_eq!(
                changes.borrow().last(),
                Some(&PreferencesChange::SetPerWorkspaceLayouts(true)),
                "{style}: the switch reports the value it moved to"
            );

            // The dropdown of one workspace names that workspace and the layout
            // the catalog lists at the selected index.
            let dropdown: gtk4::Widget = named(root, "layouts.workspace-layout-1");
            assert!(
                support::is_shown(&dropdown) && dropdown.is_sensitive(),
                "{style}: the per-workspace choices come back with the switch"
            );
            assert_eq!(
                dropdown.property::<u32>("selected"),
                layout_index(&dropdown, LayoutId::Wide)
            );
            dropdown.set_property("selected", layout_index(&dropdown, LayoutId::Maximized));
            // A drop-down reports its choice from an idle, after its own selection returns.
            support::settle();
            assert_eq!(
                changes.borrow().last(),
                Some(&PreferencesChange::SetWorkspaceLayout {
                    workspace: 1,
                    layout: LayoutId::Maximized,
                }),
                "{style}: the dropdown names the workspace it belongs to"
            );

            window.destroy();
        }
    });
}
