// SPDX-License-Identifier: GPL-3.0-or-later
//! A multi-window move the session refuses in part, driven by real key presses (WCAG 2.1.1,
//! 3.3.1, 4.1.3): the windows the session did not move stay selected, the notice names the
//! windows that stayed, and Undo, reached with Tab and activated with Return, puts back only
//! the window that did move.
//!
//! Needs a live session that takes key input (xdotool on X11, Mutter's RemoteDesktop on GNOME
//! Wayland): the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y -- --test-threads=1`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferenceTab, PreferencesModel, WindowPlacement,
    WorkspaceLayoutRow,
};
use tessera_ui::{ChangeFailure, PreferencesChange};
use tessera_ui_gtk_toolkit::PreferencesServices;

use crate::support::{
    KeyboardInput, accessible_label_is, each_look, find_by, find_widget, row_control, settle,
    texts_under, wait_until,
};

fn window_row(app: &str, window: u64) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: None,
        placement: Some(WindowPlacement::new(
            tessera_core::layout::WindowId::new(window),
            0,
        )),
        workspace: Some(0),
    }
}

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("en"),
    );
    model.general.follow_space_thrown_windows = false;
    model.active_tab = PreferenceTab::Session;
    model.workspace_layout_rows = (0..3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Workspace {}", workspace + 1),
            layout: tessera_core::layout::LayoutId::Tall,
        })
        .collect();
    model
}

fn select_of(root: &gtk4::Widget, window: &str) -> gtk4::CheckButton {
    let row = row_control::<gtk4::Button>(root, window)
        .ancestor(gtk4::ListBoxRow::static_type())
        .expect("the row of the window");
    find_by(&row, |_: &gtk4::CheckButton| true).expect("the select control of the row")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_partly_refused_move_keeps_the_rest_selected_and_undo_is_one_tab_run_away() {
    each_look(|style, look| {
        let app = crate::support::application(format!(
            "app.tesseratiling.test.a11y_partial_move.{style}"
        ));
        let changes: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
        let sink = Rc::clone(&changes);
        let windows = OpenWindows::Listed(vec![window_row("Firefox", 1), window_row("Mail", 2)]);
        let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
            &app,
            look.as_ref(),
            &PreferencesServices::new(
                Rc::new(model),
                Rc::new(move |change| {
                    let refuse = matches!(
                        change,
                        PreferencesChange::MoveWindowToArea { window, area: 1 } if window.raw() == 2
                    );
                    sink.borrow_mut().push(change);
                    if refuse {
                        Err(ChangeFailure::Rejected("no such window".to_owned()))
                    } else {
                        Ok(())
                    }
                }),
            )
            .with_open_windows(Rc::new(move || windows.clone())),
        );
        window.present();
        settle();
        let root = window.upcast_ref::<gtk4::Widget>();
        let input = KeyboardInput::new(&window);

        // Both windows are selected with Space on their own check boxes.
        for id in ["1", "2"] {
            let select = select_of(root, id);
            select.grab_focus();
            assert!(
                wait_until(|| select.has_focus()),
                "{style}: {id} takes the focus"
            );
            input.press("space");
            assert!(
                wait_until(|| select.is_active()),
                "{style}: Space selects {id}"
            );
        }

        // The selection bar's "Move to…" is operated with the keyboard alone.
        let label = Localizer::with_locale("en").text("ui-areas-move-selected-to");
        let bar = find_by(root, |dropdown: &gtk4::DropDown| {
            accessible_label_is(dropdown, &label)
        })
        .expect("the selection bar offers its move");
        bar.grab_focus();
        assert!(
            wait_until(|| bar.has_focus() || bar.focus_child().is_some()),
            "{style}: the bar takes focus"
        );
        // Return opens the pop-up on "(None)"; two Downs pass the area the windows are in.
        input.press("Return");
        input.press("Down");
        input.press("Down");
        input.press("Return");
        assert!(
            wait_until(|| changes.borrow().len() >= 2),
            "{style}: the keyboard move reaches the session: {:?}",
            changes.borrow()
        );
        settle();

        let moved: Vec<(u64, u32)> = changes
            .borrow()
            .iter()
            .filter_map(|change| match change {
                PreferencesChange::MoveWindowToArea { window, area } => Some((window.raw(), *area)),
                _ => None,
            })
            .collect();
        assert_eq!(moved, [(1, 1), (2, 1)], "{style}: both windows are asked");

        // The refused window stays selected; the moved one left the selection.
        assert!(
            select_of(root, "2").is_active(),
            "{style}: the refused window stays selected"
        );
        assert!(
            find_widget(root, &|w| w.widget_name() == "1").is_none(),
            "{style}: the moved window left the area"
        );
        let mut shown = Vec::new();
        texts_under(root, &mut shown);
        assert!(
            shown.iter().any(|text| text.contains("could not be moved")),
            "{style}: the notice says one window stayed: {shown:?}"
        );

        // Undo is reached with Tab and activated with Return: it puts back the moved window only.
        let undo = find_by(root, |button: &gtk4::Button| {
            button.label().as_deref() == Some("Undo")
                || find_by(button.upcast_ref(), |label: &gtk4::Label| {
                    label.text() == "Undo"
                })
                .is_some()
        })
        .expect("Undo is offered for the window that did move");
        let mut tabs = 0;
        while !undo.has_focus() && tabs < 60 {
            input.press("Tab");
            tabs += 1;
        }
        assert!(
            undo.has_focus(),
            "{style}: Tab reaches Undo within {tabs} presses"
        );
        input.press("Return");
        assert!(
            wait_until(|| changes.borrow().len() == 3),
            "{style}: Undo reaches the session: {:?}",
            changes.borrow()
        );
        assert!(
            matches!(
                changes.borrow()[2],
                PreferencesChange::MoveWindowToArea { window, area: 0 } if window.raw() == 1
            ),
            "{style}: Undo puts back window 1 only: {:?}",
            changes.borrow()
        );
        eprintln!("PARTIAL-MOVE {style}: Tab presses to Undo = {tabs}");
        window.close();
    });
}
