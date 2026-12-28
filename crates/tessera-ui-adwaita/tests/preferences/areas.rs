// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Areas and windows" page in the libadwaita look, realized from the tree the core
//! declares for it: the "Move to…" of a window row and the layout box of a card are plain
//! drop-downs (libadwaita lets a combo row only into a list, and the row of a list is one),
//! choices in list rows are `AdwComboRow`s, and the notice of a move is an `AdwToast` in the window's
//! `AdwToastOverlay`, with Undo as its button, not a line of the page.
//!
//! The window needs a display: the `x11` live session runs `cargo test -p tessera-ui-adwaita
//! --test preferences_areas_adwaita`.

use crate::support::{OpenPreferences, adwaita_look, find_widget, wait_until};

use gtk4::glib;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesChange;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferenceTab, PreferencesModel, WindowPlacement,
    WorkspaceLayoutRow,
};

fn is(object: &impl IsA<glib::Object>, name: &str) -> bool {
    glib::Type::from_name(name).is_some_and(|type_| object.as_ref().type_().is_a(type_))
}

fn model() -> PreferencesModel {
    let mut model =
        PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
    model.active_tab = PreferenceTab::Session;
    model.workspace_layout_rows = (0..2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Workspace {}", workspace + 1),
            layout: tessera_core::layout::LayoutId::Tall,
        })
        .collect();
    model
}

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

/// The open window, kept so the handle destroys it when the test ends, and the window itself.
fn open(id: &str) -> (OpenPreferences, gtk4::ApplicationWindow) {
    open_with(id, model())
}

fn open_with(id: &str, model: PreferencesModel) -> (OpenPreferences, gtk4::ApplicationWindow) {
    let open = OpenPreferences::builder(adwaita_look())
        .id(&format!("AdwAreas.{id}"))
        .model(move |shown| *shown = model.clone())
        .open_windows(windows())
        .open();
    let window = open.window.clone();
    (open, window)
}

/// The "Move to…" row of the window "1", named by the key of its row.
fn move_to(root: &gtk4::Widget) -> gtk4::Widget {
    find_widget(root, &|widget| {
        widget.widget_name() == "1" && widget.is::<gtk4::DropDown>()
    })
    .expect("the window row offers its move as a plain drop-down")
}

/// Every widget under `root` the `test` accepts, in tree order.
fn all(root: &gtk4::Widget, test: &dyn Fn(&gtk4::Widget) -> bool) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    let mut next = Some(root.clone());
    while let Some(widget) = next {
        if test(&widget) {
            found.push(widget.clone());
        }
        next = widget.first_child().or_else(|| {
            let mut up = Some(widget);
            while let Some(current) = up {
                if &current == root {
                    return None;
                }
                if let Some(sibling) = current.next_sibling() {
                    return Some(sibling);
                }
                up = current.parent();
            }
            None
        });
    }
    found
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn selected_area_and_focus_follow_the_accent() {
    crate::support::synced(|| {
        let (_open, window) = open("accent-paint");
        let root = window.upcast_ref::<gtk4::Widget>();
        let card = all(root, &|w| {
            w.has_css_class("tessera-area-card") && w.has_css_class("tessera-area-current")
        })
        .into_iter()
        .next()
        .expect("selected area card");
        let button = all(&card, &|w| w.is::<gtk4::Button>() && w.is_focusable())
            .into_iter()
            .next()
            .expect("focusable area control");
        let other = all(root, &|w| {
            w.is::<gtk4::Button>() && w.is_focusable() && w != &button
        })
        .into_iter()
        .next()
        .expect("another focusable control");

        for dark in [false, true] {
            tessera_ui_gtk_toolkit::preferences::style::set_provider_dark(&window, dark);
            tessera_ui::plugin::notify_accent(None);
            other.grab_focus();
            crate::support::settle();
            let native_unfocused = crate::support::painted_pixels(root);
            button.grab_focus();
            window.set_focus_visible(true);
            crate::support::settle();
            let native_focused = crate::support::painted_pixels(root);
            for accent in [[0xc6, 0x46, 0x00], [0x10, 0x7c, 0x10]] {
                tessera_ui::plugin::notify_accent(Some(accent));
                crate::support::settle();
                let expected = tessera_ui::accent::accent_in_force(dark).expect("accent");
                let bounds = card.compute_bounds(root).expect("card bounds");
                let pixels = crate::support::painted_pixels(root);
                let width = root.width() as usize;
                let x = (bounds.x() + bounds.width() / 2.0) as usize;
                let y = bounds.y().max(4.0) as usize;
                assert!(
                    (y - 4..=y + 4).any(|row| {
                        let p = &pixels[(row * width + x) * 4..][..4];
                        p[2].abs_diff(expected[0]) <= 5
                            && p[1].abs_diff(expected[1]) <= 5
                            && p[0].abs_diff(expected[2]) <= 5
                    }),
                    "selected area border must paint {expected:?}"
                );
                other.grab_focus();
                crate::support::settle();
                let unfocused = crate::support::painted_pixels(root);
                button.grab_focus();
                window.set_focus_visible(true);
                crate::support::settle();
                assert!(
                    button.has_visible_focus(),
                    "area control has keyboard focus"
                );
                let focused = crate::support::painted_pixels(root);
                let bounds = button.compute_bounds(root).expect("button bounds");
                let left = (bounds.x() as i32 - 4).max(0) as usize;
                let top = (bounds.y() as i32 - 4).max(0) as usize;
                let right = ((bounds.x() + bounds.width()) as usize + 4).min(width - 1);
                let bottom =
                    ((bounds.y() + bounds.height()) as usize + 4).min(root.height() as usize - 1);
                let native_changes: Vec<_> = (top..=bottom)
                    .flat_map(|row| (left..=right).map(move |col| (row * width + col) * 4))
                    .filter(|&i| native_focused[i..i + 4] != native_unfocused[i..i + 4])
                    .collect();
                assert!(!native_changes.is_empty(), "native focus must paint");
                let mismatches: Vec<_> = native_changes
                    .iter()
                    .copied()
                    .filter(|&i| {
                        (0..4).any(|c| {
                            (i16::from(focused[i + c])
                                - i16::from(unfocused[i + c])
                                - i16::from(native_focused[i + c])
                                + i16::from(native_unfocused[i + c]))
                            .abs()
                                > 4
                        })
                    })
                    .collect();
                assert!(
                    mismatches.is_empty(),
                    "native focus changed dark={dark} accent={accent:?}: {} of {} pixels, first {:?}",
                    mismatches.len(),
                    native_changes.len(),
                    mismatches.first().map(|&i| (
                        i,
                        &native_focused[i..i + 4],
                        &native_unfocused[i..i + 4],
                        &focused[i..i + 4],
                        &unfocused[i..i + 4]
                    ))
                );
            }
        }
        tessera_ui::plugin::notify_accent(None);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn move_to_is_a_plain_drop_down_on_a_window_row_and_in_the_bar() {
    crate::support::synced(|| {
        let (_open, window) = open("combo");
        let root = window.upcast_ref::<gtk4::Widget>();

        // The row of the window "1": the selector and the "Move to…" sit in its line.
        let combo = move_to(root);
        let selector = std::iter::successors(combo.parent(), |widget| widget.parent())
            .find_map(|line| find_widget(&line, &|widget| widget.is::<gtk4::CheckButton>()))
            .expect("the selector of the window is a bare checkbox, not a row");
        let drop_downs =
            |root: &gtk4::Widget| all(root, &|widget| widget.is::<gtk4::DropDown>()).len();
        let combos = |root: &gtk4::Widget| all(root, &|widget| is(widget, "AdwComboRow")).len();
        let (drops, rows) = (drop_downs(root), combos(root));
        assert!(
            drops >= 2,
            "the layout of a card and the move are drop-downs"
        );

        // The selection bar is a bare group, so its choice is a plain drop-down too.
        selector
            .downcast::<gtk4::CheckButton>()
            .expect("a checkbox")
            .set_active(true);
        assert!(
            wait_until(|| drop_downs(root) == drops + 1),
            "the selection bar offers the move as a drop-down"
        );
        assert_eq!(combos(root), rows, "the bar adds no combo row");
        window.close();
    });
}

/// The guard of the other side: a choice in a row of a list stays an `AdwComboRow`, which
/// libadwaita draws only inside a `GtkListBox`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_choice_in_a_list_row_is_an_adw_combo_row_inside_a_list_box() {
    crate::support::synced(|| {
        let mut with_language = model();
        with_language.active_tab = PreferenceTab::Application;
        let (_open, window) = open_with("combo-row", with_language);
        let root = window.upcast_ref::<gtk4::Widget>();

        let rows = all(root, &|widget| is(widget, "AdwComboRow"));
        assert!(
            !rows.is_empty(),
            "the language of the Application page is a combo row"
        );
        for row in rows {
            assert!(
                row.parent()
                    .is_some_and(|parent| parent.is::<gtk4::ListBox>()),
                "the combo row {:?} sits in a list box",
                row.widget_name()
            );
        }
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_move_is_reported_by_a_toast_with_undo_not_by_a_line_of_the_page() {
    crate::support::synced(|| {
        let (open, window) = open("toast");
        let changes = &open.changes;
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(
            find_widget(root, &|widget| is(widget, "AdwToastOverlay")).is_some(),
            "the window frame holds a toast overlay"
        );

        // "Workspace 2" is the first destination after the entry that names the control.
        move_to(root).set_property("selected", 1u32);
        // A drop-down reports its choice from an idle, after its own selection returns.
        crate::support::settle();
        assert!(
            changes.borrow().iter().any(|change| matches!(
                change,
                PreferencesChange::MoveWindowToArea { window, area: 1 } if window.raw() == 1
            )),
            "choosing a destination moves the window: {:?}",
            changes.borrow()
        );
        assert!(
            wait_until(
                || find_widget(root, &|widget| widget.type_().name() == "AdwToastWidget").is_some()
            ),
            "the notice shows as a libadwaita toast"
        );

        // Undo is the button of the toast: it sends the move back.
        let labelled = |widget: &gtk4::Widget| {
            widget
                .downcast_ref::<gtk4::Button>()
                .is_some_and(|button| button.label().is_some_and(|label| !label.is_empty()))
        };
        let toast_of = || find_widget(root, &|widget| widget.type_().name() == "AdwToastWidget");
        assert!(
            wait_until(|| toast_of().is_some_and(|toast| !all(&toast, &labelled).is_empty())),
            "the toast has a labelled button"
        );
        let toast = toast_of().expect("the toast");
        let undo = all(&toast, &labelled).remove(0);
        let undo = undo.downcast_ref::<gtk4::Button>().expect("a button");
        undo.emit_clicked();
        assert!(
            changes.borrow().iter().any(|change| matches!(
                change,
                PreferencesChange::MoveWindowToArea { window, area: 0 } if window.raw() == 1
            )),
            "Undo moves the window back: {:?}",
            changes.borrow()
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_dropped_on_an_area_card_moves_there_as_the_pop_up_does() {
    crate::support::synced(|| {
        let (open, window) = open("drag-drop");
        let root = window.upcast_ref::<gtk4::Widget>();
        let cards = all(root, &|widget| widget.has_css_class("tessera-area-card"));
        let target = cards
            .get(1)
            .and_then(|card| {
                let controllers = card.observe_controllers();
                (0..controllers.n_items())
                    .filter_map(|at| controllers.item(at))
                    .find_map(|controller| controller.downcast::<gtk4::DropTarget>().ok())
            })
            .expect("the second area card takes a dropped window");
        assert!(target.emit_by_name::<bool>(
            "drop",
            &[
                &gtk4::glib::BoxedValue("tessera-window:1".to_value()),
                &0.0_f64,
                &0.0_f64
            ]
        ));
        // The drop reports the same choice as the pop-up, from an idle.
        crate::support::settle();
        assert!(
            open.changes.borrow().iter().any(|change| matches!(
                change,
                PreferencesChange::MoveWindowToArea { window, area: 1 } if window.raw() == 1
            )),
            "the drop is the move of the pop-up: {:?}",
            open.changes.borrow()
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_removed_rule_is_reported_by_a_toast_with_undo() {
    crate::support::synced(|| {
        let mut rules = model();
        rules.active_tab = PreferenceTab::Rules;
        rules.floating.applications = vec![tessera_settings::FloatingBundle {
            bundle_id: "firefox".to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }];
        let (open, window) = open_with("rule-toast", rules);
        let changes = &open.changes;
        let root = window.upcast_ref::<gtk4::Widget>();

        let remove_label = crate::support::en("ui-rules-remove");
        let remove_for = crate::support::en_with("ui-rules-remove-for", &[("app", "Firefox")]);
        find_widget(root, &|widget| {
            widget.downcast_ref::<gtk4::Button>().is_some_and(|button| {
                button.is_mapped()
                    && (crate::support::accessible_label_is(button, &remove_for)
                        || button.label().as_deref() == Some(remove_label.as_str())
                        || find_widget(button.upcast_ref(), &|child| {
                            child
                                .downcast_ref::<gtk4::Label>()
                                .is_some_and(|label| label.text() == remove_label)
                        })
                        .is_some())
            })
        })
        .and_downcast::<gtk4::Button>()
        .expect("the rule has its Remove button")
        .emit_clicked();

        assert!(
            changes
                .borrow()
                .contains(&PreferencesChange::RemoveFloatingRule { index: 0 }),
            "{:?}",
            changes.borrow()
        );
        assert!(
            wait_until(
                || find_widget(root, &|widget| widget.type_().name() == "AdwToastWidget").is_some()
            ),
            "the removal shows as a libadwaita toast with Undo"
        );
        window.close();
    });
}

/// The layout name a card of an area shows is one line, whole, at the wide and the narrow
/// width of the window: the drop-down of the card does not wrap or ellipsize its value.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layout_name_of_an_area_card_stays_on_one_line_wide_and_narrow() {
    if !crate::support::test_env::require_profile(
        "the_layout_name_of_an_area_card_stays_on_one_line_wide_and_narrow",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        let spec = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES;
        for width in [spec.width() as i32, spec.compact_width() as i32] {
            // pt-BR: "Principal à esquerda", the longest layout name of the card.
            let mut shown = PreferencesModel::from_config(
                Settings::default(),
                &Localizer::with_locale("pt-BR"),
            );
            shown.active_tab = PreferenceTab::Session;
            shown.workspace_layout_rows = model().workspace_layout_rows;
            let (_open, window) = open_with(&format!("one-line{width}"), shown);
            window.set_default_size(width, 780);
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            window.present();
            assert!(
                wait_until(|| window.width() <= width),
                "{width}: window width"
            );
            crate::support::settle_for(80, std::time::Duration::from_millis(10));
            let root = window.upcast_ref::<gtk4::Widget>();
            let cards = all(root, &|widget| {
                widget.is::<gtk4::DropDown>() && widget.widget_name() != "1" && widget.is_mapped()
            });
            assert!(
                !cards.is_empty(),
                "{width}: a card shows its layout drop-down"
            );
            for dropdown in cards {
                let labels = all(&dropdown, &|widget| {
                    widget.is::<gtk4::Label>() && widget.is_mapped() && widget.width() > 0
                });
                assert!(!labels.is_empty(), "{width}: the drop-down shows its value");
                for widget in labels {
                    let label = widget.downcast::<gtk4::Label>().expect("a label");
                    let (_, natural, _, _) = label.measure(gtk4::Orientation::Horizontal, -1);
                    assert_eq!(
                        label.layout().line_count(),
                        1,
                        "{width}: '{}' wraps",
                        label.text()
                    );
                    assert!(
                        !label.layout().is_ellipsized(),
                        "{width}: '{}' is ellipsized",
                        label.text()
                    );
                    assert!(
                        natural <= label.width(),
                        "{width}: '{}' asks {natural} px, has {}",
                        label.text(),
                        label.width()
                    );
                }
            }
            window.close();
        }
    });
}

/// A cycle of two and an area on a layout outside it.
fn cycle_model() -> PreferencesModel {
    use tessera_core::layout::LayoutId;
    let mut model = model();
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide];
    model.workspace_layout_rows[1].layout = LayoutId::Grid;
    model
}

/// The entries of a pop-up, in order.
fn entries(dropdown: &gtk4::DropDown) -> Vec<String> {
    let model = dropdown.model().expect("the pop-up has a model");
    (0..model.n_items())
        .filter_map(|at| model.item(at))
        .filter_map(|item| item.downcast::<gtk4::StringObject>().ok())
        .map(|text| text.string().to_string())
        .collect()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_card_combo_offers_the_cycle_plus_the_layout_in_use() {
    use tessera_core::layout::LayoutId;
    crate::support::synced(|| {
        let (open, window) = open_with("card-combo", cycle_model());
        let root = window.upcast_ref::<gtk4::Widget>();
        let english = crate::support::en_localizer();
        let names = |ids: &[LayoutId]| -> Vec<String> {
            ids.iter()
                .map(|id| tessera_ui::preferences::layout_label(*id, &english))
                .collect()
        };
        let cards = all(root, &|widget| widget.has_css_class("tessera-area-card"));
        let combo = |area: usize| {
            all(&cards[area], &|widget| widget.is::<gtk4::DropDown>())
                .pop()
                .and_then(|widget| widget.downcast::<gtk4::DropDown>().ok())
                .expect("the layout choice")
        };

        assert_eq!(entries(&combo(0)), names(&[LayoutId::Tall, LayoutId::Wide]));
        assert_eq!(combo(0).selected(), 0);
        assert_eq!(
            entries(&combo(1)),
            names(&[LayoutId::Tall, LayoutId::Wide, LayoutId::Grid])
        );
        assert_eq!(combo(1).selected(), 2);

        combo(1).set_selected(0);
        assert!(
            wait_until(|| {
                open.changes.borrow().iter().any(|change| {
                    matches!(
                        change,
                        PreferencesChange::SetWorkspaceLayout {
                            workspace: 1,
                            layout: LayoutId::Tall
                        }
                    )
                })
            }),
            "the index maps back through the same list"
        );
        window.close();
    });
}

/// `.list-head`: the heading of the window list and its filter stand on one line, and the
/// first window row stands under the filter (the page's spacing is checked by the layout
/// invariants of the swept pages).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_list_heading_and_its_filter_share_a_line_in_the_wide_form() {
    crate::support::synced(|| {
        let (_open, window) = open("list-head");
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(wait_until(|| !all(root, &|w| w
            .has_css_class("tessera-area-card"))
        .is_empty()));
        let at = |w: &gtk4::Widget| w.compute_bounds(root).expect("bounds");
        let text_of = |needle: &str| {
            all(root, &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|l| l.text().contains(needle))
            })
            .into_iter()
            .find(|w| at(w).width() > 0.0)
            .unwrap_or_else(|| panic!("label {needle}"))
        };
        let heading = text_of("Windows in");
        let row = text_of("Firefox");
        let entry = all(root, &|w| w.is::<gtk4::Text>())
            .into_iter()
            .find(|w| at(w).width() > 0.0)
            .expect("filter");
        assert!(
            (at(&entry).y() - at(&heading).y()).abs() < at(&heading).height(),
            "the filter stands on the heading's line"
        );
        assert!(
            at(&row).y() >= at(&entry).y() + at(&entry).height(),
            "the first window row stands under the filter"
        );
        window.close();
    });
}

/// The window list draws the line the core declares between two rows, one hairline thick, and
/// none above the first row or under the last (`.list > .row + .row { border-top }`).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_list_draws_one_line_between_its_rows_and_none_around_them() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let OpenWindows::Listed(one) = windows() else {
            unreachable!("the fixture lists its window")
        };
        let listed = OpenWindows::Listed(
            ["Firefox", "Mail", "Calc"]
                .iter()
                .enumerate()
                .map(|(at, app)| OpenWindowRow {
                    app: (*app).into(),
                    placement: Some(WindowPlacement::new(
                        tessera_core::layout::WindowId::new(at as u64 + 1),
                        0,
                    )),
                    ..one[0].clone()
                })
                .collect(),
        );
        for (style, look) in crate::support::looks() {
            let open = OpenPreferences::builder(look)
                .id(&format!("AdwAreas.lines.{style}"))
                .model(|shown| *shown = model())
                .open_windows(listed.clone())
                .open();
            let root = open.window.clone().upcast::<gtk4::Widget>();
            assert!(wait_until(|| find_widget(&root, &|w| w
                .has_css_class("tessera-window-list"))
            .is_some()));
            let list = find_widget(&root, &|w| w.has_css_class("tessera-window-list"))
                .expect("the window list");
            let rows = all(&list, &|w| w.is::<gtk4::ListBoxRow>() && w.is_visible());
            assert_eq!(rows.len(), 3, "{style}: a row per window");
            assert_eq!(
                crate::support::lines_across(&rows),
                [vec![], vec![0], vec![0]],
                "{style}: the lines of each row"
            );
            open.window.close();
        }
    });
}
