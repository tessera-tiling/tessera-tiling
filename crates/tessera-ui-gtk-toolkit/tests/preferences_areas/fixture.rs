// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget-level proof of the "Areas and windows" page: one card per area with
//! its layout and window count, the one-step "Move to…" on a row with its
//! undo, the selection bar that shows only with a selection, the monitors
//! standing in for the areas where the system has none, the follow switch
//! that moved here from Layouts, and the "Create rule…" hand-off to the Rules
//! editor.
//!
//! The page lives in a GTK window, so these need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_areas_page`.

use crate::support;

pub(super) use support::{
    button_labelled, cards, find_by, find_named, label_showing, press_card, row_control,
    texts_under,
};

pub(super) use std::cell::RefCell;
pub(super) use std::rc::Rc;

pub(super) use gtk4::prelude::*;
pub(super) use tessera_i18n::Localizer;
pub(super) use tessera_ui::ChangeFailure;
pub(super) use tessera_ui::preferences::pages::areas::board_layout;
pub(super) use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel, WindowPlacement,
    WorkspaceLayoutRow,
};
pub(super) use tessera_ui::toolkit::layout::{Size, WindowSpec};

pub(super) fn placed(
    app: &str,
    title: Option<&str>,
    window: u64,
    area: u32,
    floating: bool,
) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: title.map(str::to_owned),
        placement: Some(WindowPlacement {
            output: None,
            state: if floating {
                tessera_ui::preferences::PlacementState::Floating
            } else {
                tessera_ui::preferences::PlacementState::Tiled
            },
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

/// A model with three workspaces, the session on the first.
pub(super) fn model() -> PreferencesModel {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("en"),
    );
    // The session stays where it is after a move; the follow test turns this on.
    model.general.follow_space_thrown_windows = false;
    model.active_tab = tessera_ui::preferences::PreferenceTab::Session;
    model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
    model.workspace_layout_rows = (0..3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Workspace {}", workspace + 1),
            layout: tessera_core::layout::LayoutId::Tall,
        })
        .collect();
    model
}

/// Firefox and Mail on the first workspace, a floating Calc on the second;
/// the fourth window has no known area and is not listed.
pub(super) fn windows() -> OpenWindows {
    OpenWindows::Listed(vec![
        placed("Firefox", Some("Docs"), 1, 0, false),
        placed("Mail", Some("Inbox"), 2, 0, false),
        placed("Calc", None, 3, 1, true),
        OpenWindowRow {
            identity: Default::default(),
            app_name: None,
            size: None,
            app: "Ghost".into(),
            instance: "ghost".into(),
            title: None,
            placement: None,
            workspace: None,
        },
    ])
}

pub(super) type Changes = Rc<RefCell<Vec<PreferencesChange>>>;

/// Presents the window; a move of a window in `refused` is refused.
pub(super) fn present(
    id: &str,
    open_windows: OpenWindows,
    refused: &[u64],
) -> (gtk4::ApplicationWindow, Changes) {
    present_with(id, model, open_windows, refused)
}

/// [`present`] over the model `build` makes.
pub(super) fn present_with(
    id: &str,
    build: fn() -> PreferencesModel,
    open_windows: OpenWindows,
    refused: &[u64],
) -> (gtk4::ApplicationWindow, Changes) {
    gtk4::init().expect("GTK display");
    let app = support::application(format!(
        "app.tesseratiling.test.preferences_areas_page.{id}"
    ));
    let changes: Changes = Rc::default();
    let sink = Rc::clone(&changes);
    let refused = refused.to_vec();
    // The session the page reads again after an answer: a move it takes puts the window there.
    let listed = Rc::new(RefCell::new(open_windows));
    let session = Rc::clone(&listed);
    let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
        &app,
        &tessera_ui_gtk_toolkit::preferences::PlainLook,
        &tessera_ui_gtk_toolkit::PreferencesServices::new(
            Rc::new(build),
            Rc::new(move |change| {
                sink.borrow_mut().push(change.clone());
                let PreferencesChange::MoveWindowToArea { window, area } = change else {
                    return Ok(());
                };
                if refused.contains(&window.raw()) {
                    return Err(ChangeFailure::Rejected("no such window".to_owned()));
                }
                if let OpenWindows::Listed(rows) = &mut *session.borrow_mut() {
                    for row in rows.iter_mut() {
                        if let Some(placement) =
                            row.placement.as_mut().filter(|p| p.window == window)
                        {
                            placement.area = area;
                            row.workspace = Some(area);
                        }
                    }
                }
                Ok(())
            }),
        )
        .with_open_windows(Rc::new(move || listed.borrow().clone())),
    );
    window.present();
    support::settle();
    (window, changes)
}

pub(super) fn texts(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    texts_under(root, &mut texts);
    texts
}

pub(super) fn moves(changes: &Changes) -> Vec<(u64, u32)> {
    changes
        .borrow()
        .iter()
        .filter_map(|change| match change {
            PreferencesChange::MoveWindowToArea { window, area } => Some((window.raw(), *area)),
            _ => None,
        })
        .collect()
}

/// The select control of the row of the window `id`: the check box the core draws there.
pub(super) fn row_select(root: &gtk4::Widget, id: &str) -> gtk4::CheckButton {
    let rule = row_control::<gtk4::Button>(root, id);
    let row = rule
        .ancestor(gtk4::ListBoxRow::static_type())
        .expect("the row of the control");
    find_by(&row, |_: &gtk4::CheckButton| true)
        .unwrap_or_else(|| panic!("no select control in the row of {id}"))
}

pub(super) fn select(root: &gtk4::Widget, window: u64) {
    row_select(root, &window.to_string()).set_active(true);
}

/// Picks the destination `to` in the "Move to…" pop-up of the row of the window `id`.
pub(super) fn pick(root: &gtk4::Widget, id: u64, to: &str) {
    choose(&row_control::<gtk4::DropDown>(root, &id.to_string()), to);
}

/// Picks the entry of `dropdown` that starts with `destination`.
pub(super) fn choose(dropdown: &gtk4::DropDown, destination: &str) {
    let at = entries(dropdown)
        .iter()
        .position(|entry| entry.starts_with(destination))
        .unwrap_or_else(|| panic!("no entry for {destination}"));
    dropdown.set_selected(u32::try_from(at).expect("a small index"));
    // The page realizes the tree again once the drop-down is done reporting.
    support::settle();
}

/// The cards of the board, in order.
pub(super) fn board_cards(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    cards(&support::named::<gtk4::Widget>(root, "session.board"))
}

/// The card of the area `area`.
pub(super) fn card(root: &gtk4::Widget, area: usize) -> gtk4::Widget {
    board_cards(root).swap_remove(area)
}

/// The entries of a pop-up, in order.
pub(super) fn entries(dropdown: &gtk4::DropDown) -> Vec<String> {
    let model = dropdown.model().expect("the pop-up has a model");
    (0..model.n_items())
        .filter_map(|position| model.item(position))
        .filter_map(|item| item.downcast::<gtk4::StringObject>().ok())
        .map(|text| text.string().to_string())
        .collect()
}

/// The destinations a pop-up offers: the entry after the one that says what it does, each
/// without the count of windows it carries.
pub(super) fn destinations(dropdown: &gtk4::DropDown) -> Vec<String> {
    entries(dropdown)
        .into_iter()
        .skip(1)
        .map(|entry| entry.split(" · ").next().unwrap_or_default().to_owned())
        .collect()
}

/// The pop-up of the selection bar, named for accessibility by its own label.
pub(super) fn selection_move(root: &gtk4::Widget) -> gtk4::DropDown {
    let label = Localizer::with_locale("en").text("ui-areas-move-selected-to");
    find_by(root, |dropdown: &gtk4::DropDown| {
        support::accessible_label_is(dropdown, &label)
    })
    .expect("the selection bar offers its move")
}

pub(super) fn card_label(name: &str, tiled: usize, floating: usize) -> String {
    let en = Localizer::with_locale("en");
    en.text_with_pairs(
        "ui-areas-card-label",
        &[
            ("name", name.to_owned()),
            ("tiled", tiled.to_string()),
            ("floating", floating.to_string()),
            (
                "layout",
                tessera_ui::preferences::layout_label(tessera_core::layout::LayoutId::Tall, &en),
            ),
        ],
    )
}
