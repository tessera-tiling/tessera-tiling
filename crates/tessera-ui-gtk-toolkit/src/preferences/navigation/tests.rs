// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::cell::RefCell;

use crate::preferences::test_support::{display_available, pump_until};

/// A shell opened on Areas and windows, with the sections its handlers were told to open.
fn shell(localizer: &Rc<Localizer>) -> (NavigationShell, Rc<RefCell<Vec<SectionId>>>) {
    gtk4::init().expect("gtk init");
    let opened = Rc::new(RefCell::new(Vec::new()));
    let shell = NavigationShell::build(
        Rc::clone(localizer),
        tessera_ui::preferences::navigation::build_search_index(localizer),
        SectionId::Session,
        {
            let opened = Rc::clone(&opened);
            move |section| opened.borrow_mut().push(section)
        },
        {
            let opened = Rc::clone(&opened);
            move |entry| opened.borrow_mut().push(entry.section)
        },
    );
    (shell, opened)
}

/// The first row of each group shows its title as a header GTK really
/// parents into the list; a header set outside the header function stays
/// unparented and renders blank.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_group_title_is_a_parented_header_over_its_first_row() {
    if !display_available("each_group_title_is_a_parented_header_over_its_first_row") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, _) = shell(&localizer);
        let window = gtk4::Window::new();
        let root = shell.list.parent().expect("the list sits in the shell");
        root.unparent();
        window.set_child(Some(&root));
        window.present();
        for _ in 0..50 {
            let _ = gtk4::glib::MainContext::default().iteration(false);
        }

        let mut previous = None;
        for (index, section) in SectionId::all().iter().enumerate() {
            let row = shell.list.row_at_index(index as i32).expect("row");
            let header = row.header();
            if previous == Some(section.group()) {
                assert!(header.is_none(), "{} repeats a header", section.id());
                continue;
            }
            previous = Some(section.group());
            if section.group().message_id().is_none() {
                // The untitled group has no legend: the core's separator line sets it apart.
                assert!(
                    header.is_some_and(|line| line.is::<gtk4::Separator>()),
                    "{} has a legend, not the separator line",
                    section.id()
                );
                for design in [tessera_ui::Design::Gnome, tessera_ui::Design::Xfce] {
                    install_group_headers(&shell.list, &localizer, design);
                    let line = row.header().expect("the separator line");
                    let rule = tessera_ui::toolkit::drawn::DrawnValues::for_design(design)
                        .sidebar_separator;
                    assert_eq!(
                        [
                            line.margin_top(),
                            line.margin_bottom(),
                            line.margin_start(),
                            line.margin_end()
                        ],
                        [rule.gap_above, rule.gap_below, rule.inset, rule.inset]
                            .map(|gap| gap as i32),
                        "the line keeps the core gaps of {design:?}",
                    );
                }
                continue;
            }
            let header = header.unwrap_or_else(|| panic!("{} has no header", section.id()));
            let label = header.downcast::<gtk4::Label>().expect("a label header");
            assert_eq!(label.text(), section.group().title(&localizer));
            assert!(
                label.parent().is_some(),
                "the {} header is not in the widget tree",
                section.id()
            );
        }
    });
}

/// The rows follow `SectionId::all()` under their section titles; the last group
/// (About) is untitled, so its row has no legend.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_follows_the_shared_section_order() {
    if !display_available("the_sidebar_follows_the_shared_section_order") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, _) = shell(&localizer);
        let window = gtk4::Window::new();
        let root = shell.list.parent().expect("the list sits in the shell");
        root.unparent();
        window.set_child(Some(&root));
        window.present();
        for _ in 0..50 {
            let _ = gtk4::glib::MainContext::default().iteration(false);
        }

        for (index, section) in SectionId::all().iter().enumerate() {
            let row = shell.list.row_at_index(index as i32).expect("row");
            assert_eq!(row.widget_name().as_str(), section.id());
            let content = row.child().and_downcast::<gtk4::Box>().expect("row box");
            let title = content
                .last_child()
                .and_then(|pill| pill.prev_sibling())
                .and_downcast::<gtk4::Label>()
                .expect("title label");
            assert_eq!(title.text(), section.title(&localizer));
        }
        // The last row opens the untitled group: its header is the separator line, no legend.
        let last = SectionId::all().len() as i32 - 1;
        assert!(
            shell
                .list
                .row_at_index(last)
                .expect("row")
                .header()
                .is_some_and(|line| line.is::<gtk4::Separator>())
        );
    });
}

/// The sidebar starts at the first section of the shared order: that row is the
/// selected one, and every section of the order has its row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_selects_the_first_section_and_lists_every_section() {
    if !display_available("the_sidebar_selects_the_first_section_and_lists_every_section") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        gtk4::init().expect("gtk init");
        let shell = NavigationShell::build(
            Rc::clone(&localizer),
            tessera_ui::preferences::navigation::build_search_index(&localizer),
            SectionId::all()[0],
            |_| {},
            |_| {},
        );

        let selected = shell.list.selected_row().expect("a section is selected");
        assert_eq!(
            selected.widget_name().as_str(),
            SectionId::all()[0].id(),
            "the first row of the shared order is the selected one"
        );
        let mut rows = 0_i32;
        while shell.list.row_at_index(rows).is_some() {
            rows += 1;
        }
        assert_eq!(
            rows as usize,
            SectionId::all().len(),
            "every section of the shared order has a row"
        );
    });
}

/// Activates the row at `index` of `list` as Enter or Space would: a section
/// row, or the button inside the card of a result.
fn press(list: &gtk4::ListBox, index: i32) {
    let row = list.row_at_index(index).expect("the list has the row");
    if row.is_activatable() {
        row.emit_by_name::<()>("activate", &[]);
    } else {
        focus_target(&row)
            .and_downcast::<gtk4::Button>()
            .expect("the row holds a button")
            .emit_clicked();
    }
}

fn highlighted(shell: &NavigationShell) -> Option<String> {
    shell
        .list
        .selected_row()
        .map(|row| row.widget_name().to_string())
}

/// Every section name stays on one line of its `NavRowHeight` row inside the 200 px
/// sidebar: a name that wraps makes its row taller than the others.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_section_name_keeps_its_row_on_one_line() {
    if !display_available("every_section_name_keeps_its_row_on_one_line") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("pt-BR"));
        let (shell, _) = shell(&localizer);
        let window = gtk4::Window::new();
        window.set_default_size(200, 600);
        let root = shell.list.parent().expect("the list sits in the shell");
        root.unparent();
        window.set_child(Some(&root));
        window.present();
        for _ in 0..50 {
            let _ = gtk4::glib::MainContext::default().iteration(false);
        }

        let row_height = px(GnomeHig.metric(Measure::NavRowHeight));
        for (index, section) in SectionId::all().iter().enumerate() {
            let row = shell.list.row_at_index(index as i32).expect("row");
            let label = row
                .child()
                .and_downcast::<gtk4::Box>()
                .expect("row box")
                .last_child()
                .and_then(|pill| pill.prev_sibling())
                .and_downcast::<gtk4::Label>()
                .expect("title label");
            assert_eq!(
                label.layout().line_count(),
                1,
                "{} wraps onto more than one line",
                section.id()
            );
            assert!(
                row.height() <= row_height,
                "{} grows its row past {row_height} px",
                section.id()
            );
        }
    });
}

/// Ending a search brings the sections back with the open one highlighted,
/// not the one the window started on.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ending_a_search_keeps_the_section_a_button_opened() {
    if !display_available("ending_a_search_keeps_the_section_a_button_opened") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, opened) = shell(&localizer);
        let section = SectionId::all()[3];

        press(&shell.list, 3);
        assert_eq!(opened.borrow().as_slice(), [section]);
        shell.search.set_text("a");
        shell.search.set_text("");

        assert_eq!(highlighted(&shell).as_deref(), Some(section.id()));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ending_a_search_keeps_the_section_a_result_opened() {
    if !display_available("ending_a_search_keeps_the_section_a_result_opened") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let index = tessera_ui::preferences::navigation::build_search_index(&localizer);
        let target = index
            .entries()
            .iter()
            .find(|entry| entry.section != SectionId::Session)
            .expect("a control lies outside the section the window opens on")
            .clone();
        let position = index
            .search(&target.label)
            .iter()
            .position(|hit| hit.entry == target)
            .expect("the label finds its control");
        let (shell, opened) = shell(&localizer);

        shell.search.set_text(&target.label);
        pump_until("the search results to populate", || {
            shell.results.row_at_index(position as i32).is_some()
        });
        press(&shell.results, position as i32);
        assert_eq!(opened.borrow().as_slice(), [target.section]);
        shell.search.set_text("");
        pump_until("the results list to clear", || {
            shell.results.first_child().is_none()
        });
        assert_eq!(highlighted(&shell).as_deref(), Some(target.section.id()));
    });
}

/// A click on a section row opens that section once and selects its row.
///
/// Activating the row is the only way to open a section, so one activation
/// reaches the section handler once and the row it came from is the
/// selected one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn clicking_a_section_row_opens_it_once_and_selects_it() {
    if !display_available("clicking_a_section_row_opens_it_once_and_selects_it") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, opened) = shell(&localizer);
        let mut expected: Vec<SectionId> = Vec::new();

        for (index, section) in SectionId::all().iter().enumerate() {
            press(&shell.list, index as i32);
            expected.push(*section);
            for (index, id) in SectionId::all().iter().enumerate() {
                let row = shell.list.row_at_index(index as i32).expect("section");
                assert_eq!(row.is_selected(), id == section);
                assert!(gtk4::test_accessible_has_state(
                    &row,
                    gtk4::AccessibleState::Selected
                ));
            }

            assert_eq!(
                opened.borrow().as_slice(),
                expected.as_slice(),
                "the click on {} must open one section, not more",
                section.id()
            );
            assert_eq!(
                highlighted(&shell).as_deref(),
                Some(section.id()),
                "the click on {} must select its row",
                section.id()
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ending_a_search_keeps_the_section_mark_active_chose() {
    if !display_available("ending_a_search_keeps_the_section_mark_active_chose") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, _) = shell(&localizer);
        let section = SectionId::all()[3];

        shell.mark_active(section);
        shell.search.set_text("a");
        pump_until("the search results to populate", || {
            shell.results.first_child().is_some()
        });
        shell.search.set_text("");
        pump_until("the results list to clear", || {
            shell.results.first_child().is_none()
        });
        assert_eq!(highlighted(&shell).as_deref(), Some(section.id()));
    });
}

/// A query of blanks is no query: the results go away and nothing is said, instead of
/// a "no results" card for text the reader has not typed yet.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_query_of_blanks_hides_the_results_and_clears_the_status() {
    if !display_available("a_query_of_blanks_hides_the_results_and_clears_the_status") {
        return;
    }
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, _) = shell(&localizer);
        // The results popover needs a window to parent its surface; the list is only
        // visible once the popover shows.
        let window = gtk4::Window::new();
        window.set_child(Some(&shell.search_bar));
        window.present();
        shell.search.set_text("a");
        pump_until("the results popover to show", || shell.results.is_visible());
        assert!(shell.results.is_visible(), "a real query shows its results");

        shell.search.set_text("   ");
        pump_until("the results popover to hide", || {
            !shell.results.is_visible()
        });
        assert!(
            !shell.results.is_visible(),
            "blanks only: the results list is hidden"
        );
        assert!(
            shell.results.first_child().is_none(),
            "blanks only: no result and no empty-state card stays in the list"
        );
    });
}

/// Escape in the search field is the core's question: it answers from the query it holds,
/// and the field neither clears itself nor closes the window on its own reading of its text.
/// The core holds nothing here, so the Escape goes on and the window closes.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_in_the_search_field_is_answered_by_the_core() {
    assert!(
        display_available("escape_in_the_search_field_is_answered_by_the_core"),
        "needs a display: run it through the x11 live session"
    );
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, _) = shell(&localizer);
        let window = gtk4::Window::new();
        window.set_child(Some(&shell.search_bar));
        window.present();
        shell.search.set_text("window");
        shell.state.borrow_mut().set_query("");

        shell.search.emit_by_name::<()>("stop-search", &[]);

        assert!(!window.is_visible(), "the core had no query: Escape closes");
        window.destroy();
    });
}

/// A query the core holds is cleared by the core, and the field shows the answer.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_with_a_typed_query_shows_the_empty_query_the_core_answers() {
    assert!(
        display_available("escape_with_a_typed_query_shows_the_empty_query_the_core_answers"),
        "needs a display: run it through the x11 live session"
    );
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, _) = shell(&localizer);
        let window = gtk4::Window::new();
        window.set_child(Some(&shell.search_bar));
        window.present();
        shell.search.set_text("window");

        shell.search.emit_by_name::<()>("stop-search", &[]);

        assert!(window.is_visible(), "the first Escape keeps the window");
        assert_eq!(shell.search.text(), "", "the field shows the core's query");
        assert_eq!(shell.state.borrow().query(), "");
        shell.search.emit_by_name::<()>("stop-search", &[]);
        assert!(!window.is_visible(), "the second Escape closes it");
        window.destroy();
    });
}

/// A section the model does not offer has no row: the list keeps the others in table order.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_section_that_is_not_offered_has_no_row() {
    assert!(
        display_available("a_section_that_is_not_offered_has_no_row"),
        "needs a display: run it through the x11 live session"
    );
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let (shell, _) = shell(&localizer);

        shell.offer_only(|section| section != SectionId::Mouse);

        let mut rows = Vec::new();
        let mut child = shell.list.first_child();
        while let Some(widget) = child {
            rows.extend(SectionId::from_id(&widget.widget_name()));
            child = widget.next_sibling();
        }
        let offered: Vec<SectionId> = SectionId::all()
            .iter()
            .copied()
            .filter(|section| *section != SectionId::Mouse)
            .collect();
        assert_eq!(rows, offered);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn pro_pages_follow_the_license_in_an_open_window() {
    use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
    if !display_available("pro_pages_follow_the_license_in_an_open_window") {
        return;
    }
    gtk4::test_synced(|| {
        let _pages = register();
        let words = Rc::new(Localizer::with_locale("en"));
        let (shell, _) = shell(&words);
        let mut model = tessera_ui::PreferencesModel::new(&words);

        for active in [false, true, false, true] {
            let expected = update(&mut model, active);
            shell.set_query(&words.text("ui-header-desc-session"));
            shell.follow_model(&words, &model);
            assert_eq!(
                shell
                    .results
                    .first_child()
                    .and_then(|row| row.first_child())
                    .is_some_and(|child| child.is::<gtk4::Button>()),
                active
            );
            for (section, visible) in expected {
                assert_eq!(
                    !shell.index.borrow().entries_for(section).is_empty(),
                    visible
                );
                let mut row = shell.list.first_child();
                let mut found = false;
                while let Some(widget) = row {
                    found |= widget.widget_name().as_str() == section.id();
                    row = widget.next_sibling();
                }
                assert_eq!(found, visible);
            }
        }
    });
}
