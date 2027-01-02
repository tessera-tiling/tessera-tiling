// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_where_table_sends_one_change_per_cell() {
    // A table cell offers the layouts of the cycle in its order; take the second.
    let (index, layout) = (1, crate::common::default_layout_cycle()[1]);
    // A monitor column.
    each_page_with(two_areas_on_two_monitors, move |page| {
        choose(page, "layouts.table-1-HDMI-1", index);
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SetWorkspaceOutputLayout {
                workspace: 1,
                output: "HDMI-1".to_owned(),
                layout,
            })
        );
    });
    // Every monitor, on the row of an area.
    each_page_with(
        |model| {
            two_areas_on_two_monitors(model);
            model.arrangement = tessera_ui::preferences::ArrangementChoice::Shared;
        },
        move |page| {
            choose(page, "layouts.workspace-layout-1", index);
            assert_eq!(
                page.emitted.borrow().last(),
                Some(&PreferencesChange::SetWorkspaceLayout {
                    workspace: 1,
                    layout,
                })
            );
        },
    );
    // Every monitor and every area.
    let (index, layout) = another_layout(layout);
    each_page_with(
        |model| model.per_workspace_layouts = false,
        move |page| {
            choose(page, "layouts.table-all", index);
            assert_eq!(
                page.emitted.borrow().last(),
                Some(&PreferencesChange::SelectLayout(layout))
            );
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn add_layout_offers_each_layout_outside_the_cycle() {
    each_page(|page| {
        let add = add_button(&page.scope)
            .and_downcast::<gtk4::Button>()
            .expect("the add button is on the page");
        assert!(
            add_choice(&page.scope).is_none(),
            "the gallery adds a layout with a button, not with a choice"
        );
        let toplevels_before = gtk4::Window::list_toplevels().len();
        add.emit_clicked();
        settle();
        let sheet = find_named(
            page.window.upcast_ref(),
            tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME,
        )
        .filter(|sheet| sheet.is_mapped())
        .or_else(|| {
            gtk4::Window::list_toplevels()
                .into_iter()
                .filter_map(|toplevel| toplevel.downcast::<gtk4::Window>().ok())
                .find(|dialog| {
                    dialog.widget_name()
                        == tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME
                        && dialog.is_visible()
                })
                .map(Cast::upcast)
        })
        .expect("the add sheet is open");
        // The dialog's header bar holds the title and the close button: the card holds neither.
        let card = support::find_widget(&sheet, &|w| {
            w.is::<gtk4::Box>()
                && w.first_child().is_some_and(|c| c.is::<gtk4::Label>())
                && w.first_child()
                    .and_then(|c| c.next_sibling())
                    .is_some_and(|c| c.is::<gtk4::Box>())
        })
        .expect("the sheet holds its card");
        let title = card
            .first_child()
            .and_downcast::<gtk4::Label>()
            .expect("the card starts with its title");
        let close = title
            .next_sibling()
            .and_then(|body| body.first_child())
            .expect("the card body starts with its close button");
        assert!(!title.is_visible(), "the header bar holds the title");
        assert!(!close.is_visible(), "the header bar holds the close button");
        let listed: Vec<String> = Page::labels(&sheet)
            .into_iter()
            .map(|label| label.text().to_string())
            .collect();
        let layout_cycle = crate::common::default_layout_cycle();
        let outside: Vec<String> = tessera_ui::preferences::LAYOUT_ENTRIES
            .iter()
            .filter(|entry| !layout_cycle.contains(&entry.id))
            .map(|entry| en(tessera_ui::preferences::layout_message(entry.id).as_str()))
            .collect();
        assert_eq!(
            outside.len(),
            tessera_ui::preferences::LAYOUT_ENTRIES.len() - layout_cycle.len()
        );
        for name in &outside {
            assert!(listed.contains(name), "{name} is offered: {listed:?}");
        }
        for layout in layout_cycle {
            let name = en(tessera_ui::preferences::layout_message(*layout).as_str());
            assert!(!listed.contains(&name), "{name} is in the cycle already");
        }
        assert!(
            support::press_key(
                &sheet,
                gtk4::gdk::Key::Escape,
                gtk4::gdk::ModifierType::empty()
            ) > 0,
            "the sheet handles Escape"
        );
        assert!(wait_until(|| !sheet.is_mapped()), "Escape closes the sheet");
        add.emit_clicked();
        let reopened = || {
            find_named(
                page.window.upcast_ref(),
                tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME,
            )
            .filter(|sheet| sheet.is_mapped())
            .or_else(|| {
                gtk4::Window::list_toplevels().into_iter().find(|window| {
                    window.widget_name()
                        == tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME
                        && window.is_mapped()
                })
            })
        };
        assert!(wait_until(|| reopened().is_some()), "the sheet reopens");
        let sheet = reopened().expect("the reopened sheet");
        assert!(
            wait_until(|| Page::labels(&sheet)
                .into_iter()
                .any(|label| label.is_mapped()
                    && label.is_visible()
                    && outside.iter().any(|name| label.text() == *name))),
            "the reopened sheet shows a layout choice"
        );
        assert!(
            support::press_key(
                &sheet,
                gtk4::gdk::Key::Escape,
                gtk4::gdk::ModifierType::empty()
            ) > 0,
            "the reopened sheet handles Escape"
        );
        assert!(
            wait_until(|| !sheet.is_mapped()),
            "Escape closes the reopened sheet"
        );
        add.emit_clicked();
        assert!(
            wait_until(|| reopened().is_some()),
            "the sheet opens a third time"
        );
        let third = reopened().expect("the third sheet");
        assert!(
            support::press_key(
                &third,
                gtk4::gdk::Key::Escape,
                gtk4::gdk::ModifierType::empty()
            ) > 0
        );
        assert!(wait_until(|| !third.is_mapped()), "the third sheet closes");
        assert_eq!(
            gtk4::Window::list_toplevels().len(),
            toplevels_before,
            "closing the sheet must not retain toplevel windows"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn without_areas_the_memory_switch_is_gone() {
    each_page_with(
        |model| {
            two_areas_on_two_monitors(model);
            model.general.unavailable.insert(
                tessera_ui::preferences::edit::ControlId::PerWorkspaceLayouts
                    .id()
                    .to_owned(),
                "No workspaces here".to_owned(),
            );
        },
        |page| {
            assert!(find_named(&page.scope, "layouts.workspace-layouts").is_none());
            assert!(find_named(&page.scope, "layouts.table-all-DP-1").is_some());
            assert!(find_named(&page.scope, "layouts.table-0-DP-1").is_none());
        },
    );
}

/// The "order of …" keys note is removed: the head row keeps only the reorder hint, so no visible
/// label names the cycle accelerator.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cycle_heading_no_longer_names_the_next_layout_keys() {
    each_page_with(
        |model| {
            model.shortcuts.command_accelerators.insert(
                tessera_core::actions::ids::CYCLE_LAYOUT.to_owned(),
                "<Alt><Shift>space".to_owned(),
            );
        },
        |page| {
            let expected =
                tessera_ui::combination_keys("<Alt><Shift>space", &crate::support::en_localizer())
                    .expect("a combination");
            let keys = en_with("ui-layouts-cycle-order", &[("keys", &expected.join("+"))]);
            let labels = Page::labels(&page.scope);
            assert!(
                !labels
                    .iter()
                    .any(|label| label.is_visible() && label.text() == keys),
                "the order-of-keys hint is removed: {keys:?}"
            );
        },
    );
}

/// There is no "Monitors" group and no scope rows; the per-monitor switch is offered by "Where
/// to use" only with more than one monitor.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_per_monitor_switch_is_offered_only_with_two_monitors_and_there_is_no_monitors_group() {
    fn no_group(page: &Page) {
        let texts: Vec<String> = Page::labels(&page.scope)
            .iter()
            .map(|label| label.text().to_string())
            .collect();
        for id in ["ui-label-scope", "ui-label-output"] {
            assert!(!texts.contains(&en(id)), "{id} is gone");
        }
    }
    each_page(|page| {
        no_group(page);
        assert!(find_named(&page.scope, "session.arrangement").is_none());
    });
    each_page_with(
        |model| model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()],
        |page| {
            no_group(page);
            assert!(find_named(&page.scope, "session.arrangement").is_some());
            let help = en("ui-tooltip-independent-per-output");
            assert!(
                Page::labels(&page.scope)
                    .iter()
                    .any(|label| label.text() == help),
                "the switch explains itself"
            );
        },
    );
}

/// With one table column per monitor, the wide table heads each column with the monitor's name
/// and each row names its area; a narrow one names the monitor in each row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_where_table_has_a_column_per_monitor_with_a_header() {
    if !crate::support::test_env::require_profile(
        "the_where_table_has_a_column_per_monitor_with_a_header",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    each_page_with(two_areas_on_two_monitors, |page| {
        let table = find_named(&page.scope, "layouts.table").expect("the table");
        let labels = Page::labels(&table);
        for monitor in ["DP-1", "HDMI-1"] {
            assert!(
                labels.iter().any(|label| label.text().contains(monitor)),
                "{}: {monitor} heads a column",
                page.style
            );
        }
        for area in ["A", "B"] {
            assert!(
                labels.iter().any(|label| label.text() == area),
                "{}: the row of area {area} is named",
                page.style
            );
        }
        let bounds = |anchor| {
            find_named(&table, anchor)
                .expect("monitor cell")
                .compute_bounds(&table)
                .expect("cell bounds")
        };
        let measure = || {
            (
                bounds("layouts.table-0-DP-1"),
                bounds("layouts.table-0-HDMI-1"),
                bounds("layouts.table-1-DP-1"),
                bounds("layouts.table-1-HDMI-1"),
            )
        };
        let _ = wait_until(|| {
            let (left, right, row1_left, _) = measure();
            (left.y() - right.y()).abs() <= 1.0
                && right.x() >= left.x() + left.width()
                && (left.x() - row1_left.x()).abs() <= 1.0
        });
        let (left, right, row1_left, row1_right) = measure();
        assert!(
            (left.y() - right.y()).abs() <= 1.0,
            "{}: same area, one row: left={left:?}, right={right:?}",
            page.style
        );
        assert!(
            right.x() >= left.x() + left.width(),
            "{}: distinct monitor columns: left={left:?}, right={right:?}",
            page.style
        );
        assert!(
            (left.x() - row1_left.x()).abs() <= 1.0,
            "{}: DP-1 column aligned: row0={left:?}, row1={row1_left:?}, row0_hdmi={right:?}, row1_hdmi={row1_right:?}",
            page.style
        );
    });
}

/// The where table is one boxed list (`.matrix` is a `.list`): the plain look outlines it,
/// libadwaita draws it as its boxed list card.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_where_table_is_framed_as_a_boxed_list() {
    if !crate::support::test_env::require_profile(
        "the_where_table_is_framed_as_a_boxed_list",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    each_page_with(two_areas_on_two_monitors, |page| {
        let table = find_named(&page.scope, "layouts.table").expect("the table");
        let frame = if page.style == "adwaita" {
            "boxed-list"
        } else {
            "tessera-boxed"
        };
        assert!(
            table.has_css_class(frame),
            "{}: the table wears {frame}: {:?}",
            page.style,
            table.css_classes()
        );
    });
}

/// Narrow, an area's name sits over its choice instead of beside it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_where_to_use_rows_stack_the_name_over_the_choice_when_narrow() {
    if !crate::support::test_env::require_profile(
        "the_where_to_use_rows_stack_the_name_over_the_choice_when_narrow",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    each_page_with(
        |model| {
            two_areas_on_two_monitors(model);
            model.arrangement = tessera_ui::preferences::ArrangementChoice::Shared;
        },
        |page| {
            // The narrow form rebuilds the table, so the widgets are found again each time.
            let stacked = || {
                let table = find_named(&page.scope, "layouts.table").expect("the table");
                let name = Page::labels(&table)
                    .into_iter()
                    .find(|label| label.text() == "A")
                    .expect("the name of the first area");
                let choice =
                    find_named(&page.scope, "layouts.workspace-layout-0").expect("its choice");
                let (name, choice) = (
                    name.compute_bounds(&page.scope).expect("bounds"),
                    choice.compute_bounds(&page.scope).expect("bounds"),
                );
                // The name sits over the choice: the choice is under it and within its span.
                choice.y() >= name.y() + name.height() - 1.0
                    && choice.x() < name.x() + name.width() - 1.0
            };
            assert!(!stacked(), "wide: the name is beside the choice");
            tessera_ui_gtk_toolkit::preferences::hold_width(&page.window, 400);
            assert!(wait_until(stacked), "narrow: the choice is under the name");
        },
    );
}

/// Large text asks for more than the width held: the window rests at that minimum, and the held
/// width does not reset the default size under it on every layout (a fight GTK never settles).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_held_width_keeps_the_minimum_large_text_asks_for() {
    each_page(|page| {
        struct Large(gtk4::gdk::Display, gtk4::CssProvider);
        impl Drop for Large {
            fn drop(&mut self) {
                gtk4::style_context_remove_provider_for_display(&self.0, &self.1);
            }
        }
        // Text twice the size, by CSS: the Xft DPI is not honoured on every backend.
        let display = gtk4::gdk::Display::default().expect("display");
        let provider = gtk4::CssProvider::new();
        provider.load_from_string("window { font-size: 200%; }");
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
        let _restore = Large(display, provider);
        let window = &page.window;
        tessera_ui_gtk_toolkit::preferences::hold_width(window, 200);
        let minimum = || window.measure(gtk4::Orientation::Horizontal, -1).0;
        if !wait_until(|| minimum() > 200) {
            // The proof needs a minimum above the held width; some displays keep it at the width.
            println!(
                "UNRUN {}: large text does not raise the minimum above the held width here",
                page.style
            );
            return;
        }
        // The minimum and the default hold the client-side shadow; the window's own width does not.
        let pump = || {
            let rounds = std::cell::Cell::new(0);
            wait_until(|| {
                rounds.set(rounds.get() + 1);
                rounds.get() > 30
            });
        };
        // The larger text reaches the layout over a few frames: let the minimum settle first.
        pump();
        let rests = || {
            let (margin, _) = window.surface_transform();
            window.default_width() == minimum() && window.width() + 2 * margin as i32 >= minimum()
        };
        assert!(
            wait_until(rests),
            "{}: the window rests at its minimum {}: default {}, width {}",
            page.style,
            minimum(),
            window.default_width(),
            window.width()
        );
        // A held width that reset the default under the minimum would change it on every layout.
        let resets = std::rc::Rc::new(std::cell::Cell::new(0));
        let counted = std::rc::Rc::clone(&resets);
        let handler = window.connect_default_width_notify(move |_| counted.set(counted.get() + 1));
        pump();
        window.disconnect(handler);
        assert_eq!(
            resets.get(),
            0,
            "{}: the default width is reset under the minimum",
            page.style
        );
        assert!(
            rests(),
            "{}: the minimum holds while the window settles",
            page.style
        );
    });
}

/// The behavior groups — new windows, limits and the folder of the reader's layouts — stand
/// open in the behavior card: no disclosure folds one, and a row of each is in sight.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_three_behavior_groups_are_open_without_folds() {
    each_page(|page| {
        let shown_label = |text: &str| {
            support::widgets_under(&page.scope)
                .into_iter()
                .any(|widget| {
                    widget
                        .downcast_ref::<gtk4::Label>()
                        .is_some_and(|label| label.text().as_str() == text)
                        && support::is_shown(&widget)
                })
        };
        for (title, anchor, label) in [
            (
                "ui-section-layouts-new-windows",
                "layouts.resize-interval",
                "ui-label-new-windows-to-main",
            ),
            (
                "ui-section-layouts-capacity",
                "layouts.min-width",
                "ui-overflow-policy-label",
            ),
            (
                "ui-section-layouts-custom",
                "layouts.custom-layouts-folder",
                "ui-layouts-folder-label",
            ),
        ] {
            assert!(
                support::fold_toggle(&page.scope, &en(title)).is_none(),
                "{title}: no fold hides the group"
            );
            assert!(
                Page::labels(&page.scope)
                    .iter()
                    .any(|label| label.text() == en(title)),
                "{title}: the group has its heading"
            );
            assert!(
                support::find_present(&page.scope, anchor).is_some(),
                "{title}: {anchor} stands in sight"
            );
            assert!(shown_label(&en(label)), "{title}: {label} stands in sight");
        }
    });
}

/// "Where to use" comes before "On startup": the memory switch, then the table of the areas,
/// then the startup rows.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn where_to_use_comes_before_on_startup() {
    each_page_with(two_areas_on_two_monitors, |page| {
        let top = |anchor: &str| {
            let widget = find_named(&page.scope, anchor).unwrap_or_else(|| panic!("{anchor}"));
            widget
                .compute_bounds(&page.scope)
                .unwrap_or_else(|| panic!("{anchor} has no bounds"))
                .y()
        };
        let memory = top("layouts.workspace-layouts");
        let table = top("layouts.table");
        let restore = top("layouts.restore-layouts");
        assert!(
            memory < table && table < restore,
            "{memory} {table} {restore}"
        );
    });
}
