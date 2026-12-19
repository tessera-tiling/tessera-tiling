// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Integration tests for libadwaita preferences navigation, pages, and split view.
//!
//! Validates the libadwaita preferences window hierarchy under a display (virtual X11/Xvfb):
//! - The window is an `AdwApplicationWindow` around an `AdwOverlaySplitView`, each side an
//!   `AdwToolbarView` with its own `AdwHeaderBar`.
//! - Content is organized in an `AdwOverlaySplitView` (the deliberate architectural choice
//!   over `AdwNavigationSplitView` to maintain cross-look consistency without drill-down).
//! - Sidebar contains search and navigation list.
//! - Content area holds compact section selector, section header, and `GtkStack`.
//! - Each section tab is an `AdwPreferencesPage` populated with `AdwPreferencesGroup` and Adwaita rows.
//! - Section switching via sidebar navigation and compact selector works cleanly.

#[path = "../support/child.rs"]
mod child;
#[path = "../common/mod.rs"]
mod common;
#[path = "../support/preferences.rs"]
mod support;

mod about;
mod application;

fn application(name: &str) -> gtk4::Application {
    gtk4::init().expect("GTK display is available");
    support::application(format!("app.tesseratiling.AdwPrefs.{name}"))
}
mod areas;
mod areas_output_tabs;
mod combo_popover;
mod combo_value_width;
mod debug_section_parity;
mod error_banner;
mod integration_group;
mod language;
mod layouts;
mod mouse_diagrams;
mod overlay_rows_hidden;
mod percent_entry_escape;
mod reload;
mod rules;
mod saved_toast;
mod shortcuts;
mod spacing;
mod tabs;
mod workspace_controls;

use support::open_preferences;

use support::{adwaita_look, find_widget, focus_is_inside};

use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::WINDOW_ICON_NAME;
use tessera_ui::preferences::navigation::{SECTIONS, build_search_index};

use support::wait_until;

/// Whether the results list shows search results: the search renders them a delay
/// after the text changes, and a result row wraps its button.
fn results_shown(results: &gtk4::ListBox) -> bool {
    results.is_visible() && results.row_at_index(0).is_some()
}

/// The list the search of `window` fills with its results.
fn results_list(window: &gtk4::ApplicationWindow) -> gtk4::ListBox {
    support::search_results_list(window.upcast_ref()).expect("the window has a results list")
}

fn is(object: &impl IsA<glib::Object>, name: &str) -> bool {
    glib::Type::from_name(name).is_some_and(|type_| object.as_ref().type_().is_a(type_))
}

fn preferences_stack(window: &gtk4::ApplicationWindow) -> gtk4::Stack {
    let content = window
        .property::<Option<gtk4::Widget>>("content")
        .expect("window content");
    let split = find_widget(&content, &|w| is(w, "AdwOverlaySplitView")).expect("split view");
    let section = split
        .property::<Option<gtk4::Widget>>("content")
        .expect("split content");
    // The section scrolls as one page: the stack sits below its scroller.
    find_widget(&section, &|w| {
        w.downcast_ref::<gtk4::Stack>()
            .is_some_and(|stack| stack.child_by_name("spacing").is_some())
    })
    .and_downcast::<gtk4::Stack>()
    .expect("the section holds the preferences stack")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_window_hierarchy_and_split_view() {
    if !support::require_adwaita_display("preferences_window_hierarchy_and_split_view") {
        return;
    }

    crate::support::synced(|| {
        let app = application("window-hierarchy");
        let look = adwaita_look();
        let window = open_preferences(&app, look).open();

        assert!(is(&window, "AdwApplicationWindow"));
        assert_eq!(window.icon_name().as_deref(), Some(WINDOW_ICON_NAME));

        let content = window
            .property::<Option<gtk4::Widget>>("content")
            .expect("preferences window has content");
        assert!(
            is(&content, "AdwToastOverlay"),
            "root content must be the toast overlay around the split view"
        );
        // Two bars, one toolbar view each: the sidebar's and the content's.
        for bar in ["sidebar-header", "content-header"] {
            let header = find_widget(&content, &|widget| widget.widget_name() == bar)
                .unwrap_or_else(|| panic!("the window has the {bar} bar"));
            assert!(is(&header, "AdwHeaderBar"));
        }

        // Split view must be AdwOverlaySplitView (architectural choice §6: no drill-down)
        let split = find_widget(&content, &|widget| is(widget, "AdwOverlaySplitView"))
            .expect("the sections sit in an AdwOverlaySplitView");

        let sidebar = split
            .property::<Option<gtk4::Widget>>("sidebar")
            .expect("the split view has a sidebar");
        let section = split
            .property::<Option<gtk4::Widget>>("content")
            .expect("the split view has a content section");

        // The sidebar holds the search field, above the navigation sidebar list
        let nav_list = find_widget(&sidebar, &|widget| {
            widget.is::<gtk4::ListBox>() && widget.has_css_class("navigation-sidebar")
        })
        .expect("sidebar contains the navigation sidebar list");
        assert!(nav_list.is::<gtk4::ListBox>());
        assert!(
            find_widget(&sidebar, &|widget| {
                widget.is::<gtk4::SearchEntry>() && widget.widget_name() == "navigation-search"
            })
            .is_some(),
            "sidebar contains the search field"
        );

        // Content area holds compact selector and stack
        let compact_selector = find_widget(&section, &|widget| widget.is::<gtk4::DropDown>())
            .expect("section holds compact selector");
        assert!(compact_selector.is::<gtk4::DropDown>());

        let stack = preferences_stack(&window);
        for section_desc in SECTIONS {
            assert!(
                stack.child_by_name(section_desc.slug).is_some(),
                "stack must contain section '{}'",
                section_desc.slug
            );
        }

        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_compact_selector_switches_sections() {
    if !support::require_adwaita_display("preferences_compact_selector_switches_sections") {
        return;
    }

    crate::support::synced(|| {
        let app = application("compact-selector");
        let look = adwaita_look();
        let window = open_preferences(&app, look).open();
        let root = window.clone().upcast::<gtk4::Widget>();
        let stack = preferences_stack(&window);

        let compact_selector = find_widget(&root, &|widget| widget.is::<gtk4::DropDown>())
            .expect("compact selector")
            .downcast::<gtk4::DropDown>()
            .unwrap();

        // Select the second section via compact selector
        compact_selector.set_selected(1);
        assert!(
            wait_until(|| stack.visible_child_name().as_deref()
                == Some(support::offered_sections()[1].id())),
            "compact selector index 1 must switch stack to second section"
        );

        // Select the first section back
        compact_selector.set_selected(0);
        assert!(
            wait_until(|| stack.visible_child_name().as_deref()
                == Some(support::offered_sections()[0].id())),
            "compact selector index 0 must switch stack to first section"
        );

        window.destroy();
    });
}

/// GTK links a drop-down to its internal label by relation; the chrome drops it so the
/// section list is named once, by its property (WCAG 4.1.2).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_compact_selector_is_named_once_by_its_property() {
    if !support::require_adwaita_display("the_compact_selector_is_named_once_by_its_property") {
        return;
    }

    crate::support::synced(|| {
        let app = application("compact-selector-name");
        let window = open_preferences(&app, adwaita_look()).open();
        let root = window.clone().upcast::<gtk4::Widget>();
        let compact_selector =
            find_widget(&root, &|widget| widget.is::<gtk4::DropDown>()).expect("compact selector");

        assert!(gtk4::test_accessible_has_property(
            &compact_selector,
            gtk4::AccessibleProperty::Label
        ));
        assert!(
            !gtk4::test_accessible_has_relation(
                &compact_selector,
                gtk4::AccessibleRelation::LabelledBy
            ),
            "the selector is named by its label property, not also by a LabelledBy relation"
        );

        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_split_view_breakpoint_collapses_sidebar() {
    if !support::require_adwaita_display("preferences_split_view_breakpoint_collapses_sidebar") {
        return;
    }

    crate::support::synced(|| {
        let app = application("breakpoint-test");
        let look = adwaita_look();
        let window = open_preferences(&app, look).open();

        let content = window
            .property::<Option<gtk4::Widget>>("content")
            .expect("preferences window content");
        let split = find_widget(&content, &|widget| is(widget, "AdwOverlaySplitView"))
            .expect("the split view");

        // When opened wide, split view shows sidebar
        window.set_default_size(
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32,
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.height() as i32,
        );
        while gtk4::glib::MainContext::default().iteration(false) {}

        // A narrow monitor holds the window under the compact width to trigger AdwBreakpoint
        tessera_ui_gtk_toolkit::preferences::hold_width(&window, 360);
        assert!(
            wait_until(|| {
                !split.property::<bool>("show-sidebar") || split.property::<bool>("collapsed")
            }),
            "narrow window triggers split view collapse or hides sidebar"
        );

        window.destroy();
    });
}

/// The compact selector, the sidebar list, the search entry and the section stack of `window`.
fn navigation_parts(
    window: &gtk4::ApplicationWindow,
) -> (
    gtk4::DropDown,
    gtk4::ListBox,
    gtk4::SearchEntry,
    gtk4::Stack,
) {
    let root = window.clone().upcast::<gtk4::Widget>();
    let selector = find_widget(&root, &|w| w.is::<gtk4::DropDown>())
        .and_downcast::<gtk4::DropDown>()
        .expect("compact selector");
    let list = find_widget(&root, &|w| w.has_css_class("navigation-sidebar"))
        .and_downcast::<gtk4::ListBox>()
        .expect("navigation list");
    let placeholder = tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE)
        .text("ui-nav-search-placeholder");
    let search = find_widget(&root, &|w| {
        w.downcast_ref::<gtk4::SearchEntry>().is_some_and(|entry| {
            entry.widget_name() == "navigation-search"
                && entry.placeholder_text().as_deref() == Some(&placeholder)
        })
    })
    .and_downcast::<gtk4::SearchEntry>()
    .expect("navigation search entry");
    (selector, list, search, preferences_stack(window))
}

/// The section the list highlights, if the highlighted row is still in the list.
fn highlighted(list: &gtk4::ListBox) -> Option<String> {
    list.selected_row()
        .filter(|row| row.parent().as_ref() == Some(list.upcast_ref()))
        .map(|row| row.widget_name().to_string())
}

/// A search redraws the list; the selector must still open sections through
/// the rows the list has now, not through the ones it had at build time.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn compact_selector_drives_the_redrawn_list_after_a_search() {
    if !support::require_adwaita_display("compact_selector_drives_the_redrawn_list_after_a_search")
    {
        return;
    }

    crate::support::synced(|| {
        let app = application("compact-after-search");
        let window = open_preferences(&app, adwaita_look()).open();
        let (selector, list, search, stack) = navigation_parts(&window);
        let section = support::offered_sections()[3];

        search.set_text("a");
        search.set_text("");
        selector.set_selected(3);
        let live = list
            .row_at_index(3)
            .expect("the live row of the section")
            .upcast::<gtk4::Widget>();
        assert!(
            wait_until(|| gtk4::prelude::RootExt::focus(&window).as_ref() == Some(&live)),
            "the selector moves the focus to the live row of the section"
        );

        assert!(wait_until(
            || stack.visible_child_name().as_deref() == Some(section.id())
        ));
        assert_eq!(
            highlighted(&list).as_deref(),
            Some(section.id()),
            "the list highlights the section the selector opened"
        );
        window.destroy();
    });
}

/// Picking a result opens its section only: the row's position among the
/// results has nothing to do with the section at that position.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_result_opens_its_own_section_and_the_selector_follows_when_the_search_ends() {
    if !support::require_adwaita_display(
        "a_result_opens_its_own_section_and_the_selector_follows_when_the_search_ends",
    ) {
        return;
    }

    crate::support::synced(|| {
        let app = application("compact-result");
        let window = open_preferences(&app, adwaita_look()).open();
        let (selector, list, search, stack) = navigation_parts(&window);
        let localizer = tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE);
        let index = build_search_index(&localizer);
        // A query with a result whose section is neither the open one nor the section its position names.
        let (query, position, section) = index
            .entries()
            .iter()
            .flat_map(|entry| {
                index
                    .search(&entry.label)
                    .into_iter()
                    .enumerate()
                    .skip(1)
                    .take(support::offered_sections().len() - 1)
                    .filter(|(position, hit)| {
                        hit.entry.section != tessera_ui::SectionId::Session
                            && hit.entry.section != support::offered_sections()[*position]
                    })
                    .map(|(position, hit)| (entry.label.clone(), position, hit.entry.section))
                    .collect::<Vec<_>>()
            })
            .next()
            .expect("such a result exists");
        let visited = Rc::new(std::cell::RefCell::new(Vec::new()));
        stack.connect_visible_child_name_notify({
            let visited = Rc::clone(&visited);
            move |stack| {
                visited
                    .borrow_mut()
                    .extend(stack.visible_child_name().map(|name| name.to_string()))
            }
        });

        search.set_text(&query);
        let results = results_list(&window);
        assert!(wait_until(|| results_shown(&results)), "the results render");
        let row = results.row_at_index(position as i32).expect("result row");
        let button = find_widget(row.upcast_ref(), &|w| w.is::<gtk4::Button>())
            .and_downcast::<gtk4::Button>()
            .expect("result button");
        button.emit_clicked();
        assert!(wait_until(|| !visited.borrow().is_empty()));
        assert_eq!(
            visited.borrow().as_slice(),
            [section.id()],
            "only the result's section opens"
        );

        search.set_text("");
        let expected = support::offered_sections()
            .iter()
            .position(|candidate| *candidate == section)
            .unwrap() as u32;
        assert_eq!(selector.selected(), expected);
        assert_eq!(
            highlighted(&list).as_deref(),
            Some(section.id()),
            "the section list highlights the section the result opened"
        );
        window.destroy();
    });
}

/// Picking a section in the selector while results are listed leaves the
/// search alone: the query and its results survive the choice like they
/// survive a click in the wide list (1ad3e0ca2).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn compact_selector_keeps_the_search_it_interrupts() {
    if !support::require_adwaita_display("compact_selector_keeps_the_search_it_interrupts") {
        return;
    }

    crate::support::synced(|| {
        let app = application("compact-keeps-search");
        let window = open_preferences(&app, adwaita_look()).open();
        let (selector, list, search, stack) = navigation_parts(&window);
        let section = support::offered_sections()[3];

        search.set_text("a");
        selector.set_selected(3);

        assert!(wait_until(
            || stack.visible_child_name().as_deref() == Some(section.id())
        ));
        assert_eq!(search.text().as_str(), "a", "the search is left alone");
        assert_eq!(highlighted(&list).as_deref(), Some(section.id()));
        window.destroy();
    });
}

/// The list drives the selector, never the other way round: a row the list
/// selects without a click (the redraw after a search, `mark_active`) is only
/// shown in the selector, which must not open the section a second way.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_row_selected_without_a_click_is_mirrored_without_opening_its_section() {
    if !support::require_adwaita_display(
        "a_row_selected_without_a_click_is_mirrored_without_opening_its_section",
    ) {
        return;
    }

    crate::support::synced(|| {
        let app = application("compact-mirror");
        let window = open_preferences(&app, adwaita_look()).open();
        let (selector, list, _search, stack) = navigation_parts(&window);
        let opened = stack.visible_child_name();
        let section = support::offered_sections()[3];
        assert_ne!(
            opened.as_deref(),
            Some(section.id()),
            "another section is open"
        );
        let row = list.row_at_index(3).expect("the row of the section");
        assert_eq!(row.widget_name().as_str(), section.id());

        list.select_row(Some(&row));
        support::settle();

        assert_eq!(
            selector.selected(),
            3,
            "the selector shows the highlighted section"
        );
        assert_eq!(
            stack.visible_child_name(),
            opened,
            "nothing was clicked, so no section opened"
        );
        window.destroy();
    });
}

/// One click on a sidebar button opens its section once: the row the click
/// selects is mirrored in the selector, which must not click the button again.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_sidebar_click_opens_its_section_once() {
    if !support::require_adwaita_display("a_sidebar_click_opens_its_section_once") {
        return;
    }

    crate::support::synced(|| {
        let app = application("compact-echo");
        let window = open_preferences(&app, adwaita_look()).open();
        let (_selector, list, _search, stack) = navigation_parts(&window);
        let section = support::offered_sections()[3];
        let row = list.row_at_index(3).expect("the row of the section");
        let clicks = Rc::new(std::cell::Cell::new(0u32));
        list.connect_row_activated({
            let clicks = Rc::clone(&clicks);
            move |_, _| clicks.set(clicks.get() + 1)
        });

        row.emit_activate();

        assert!(wait_until(
            || stack.visible_child_name().as_deref() == Some(section.id())
        ));
        assert_eq!(
            clicks.get(),
            1,
            "the section opened once, not again through the selector"
        );
        window.destroy();
    });
}

/// A section opened after a long one scrolled to its end shows its own top: the pages share one
/// scroller, and its offset does not carry over to the next section.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_section_opened_after_a_scrolled_one_starts_at_its_top() {
    if !support::require_adwaita_display("a_section_opened_after_a_scrolled_one_starts_at_its_top")
    {
        return;
    }

    crate::support::synced(|| {
        let app = application("page-switch-scroll");
        let window = open_preferences(&app, adwaita_look()).open();
        let (_selector, list, _search, stack) = navigation_parts(&window);
        let scroller = stack
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("the section stack scrolls inside a scrolled window");
        // A short viewport on any screen, whatever height the window manager holds the window
        // at: both sections below are taller than it, so an offset carried over would show.
        scroller.set_valign(gtk4::Align::Start);
        scroller.set_propagate_natural_height(true);
        scroller.set_max_content_height(300);
        let open = |section: tessera_ui::SectionId| {
            let mut row = list.first_child();
            while let Some(widget) = row {
                if widget.widget_name() == section.id() {
                    widget
                        .downcast_ref::<gtk4::ListBoxRow>()
                        .expect("a sidebar row")
                        .emit_activate();
                    break;
                }
                row = widget.next_sibling();
            }
            assert!(wait_until(|| stack.visible_child_name().as_deref()
                == Some(section.id())
                && !stack.is_transition_running()));
            support::settle_layout();
        };

        open(tessera_ui::SectionId::Shortcuts);
        let adjustment = scroller.vadjustment();
        adjustment.set_value(adjustment.upper() - adjustment.page_size());
        support::settle_layout();
        assert!(
            adjustment.value() > adjustment.lower(),
            "the Shortcuts section is taller than the viewport and scrolls down (viewport {}, section {})",
            adjustment.page_size(),
            adjustment.upper()
        );

        open(tessera_ui::SectionId::Application);
        assert!(
            adjustment.upper() > adjustment.page_size(),
            "the Application section is taller than the viewport too"
        );
        assert_eq!(
            adjustment.value(),
            adjustment.lower(),
            "the Application section opens at its top"
        );
        window.destroy();
    });
}

/// Ending a search hides the results and the list highlights the open
/// section again; the selector mirrors it without clicking the button, which
/// would pull the focus out of the field and open the section a second time.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ending_a_search_keeps_the_focus_in_the_field_it_was_cleared_from() {
    if !support::require_adwaita_display(
        "ending_a_search_keeps_the_focus_in_the_field_it_was_cleared_from",
    ) {
        return;
    }

    crate::support::synced(|| {
        let app = application("compact-clear-focus");
        let window = open_preferences(&app, adwaita_look()).open();
        let (selector, _list, search, stack) = navigation_parts(&window);
        let localizer = tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE);
        let query = localizer.text("ui-tab-shortcuts");
        let section = build_search_index(&localizer)
            .search(&query)
            .into_iter()
            .next()
            .expect("the section term matches")
            .entry
            .section;
        let position = support::offered_sections()
            .iter()
            .position(|candidate| *candidate == section)
            .expect("a navigation section") as u32;
        let opened = support::offered_sections()
            .iter()
            .position(|candidate| *candidate == tessera_ui::SectionId::Session)
            .expect("a navigation section") as u32;
        assert_eq!(
            selector.selected(),
            opened,
            "the selector starts on Areas and windows"
        );
        assert_ne!(
            position, opened,
            "the result opens a section the selector does not show"
        );

        search.set_text(&query);
        let results = results_list(&window);
        assert!(wait_until(|| results_shown(&results)), "the results render");
        let result = results.row_at_index(0).expect("the first result row");
        let button = find_widget(result.upcast_ref(), &|w| w.is::<gtk4::Button>())
            .and_downcast::<gtk4::Button>()
            .expect("the result button");
        button.emit_clicked();
        assert!(wait_until(
            || stack.visible_child_name().as_deref() == Some(section.id())
        ));

        search.grab_focus();
        search.set_text("");
        support::settle();

        assert_eq!(
            selector.selected(),
            position,
            "the selector follows the section the result opened"
        );
        assert!(
            focus_is_inside(&window, &search),
            "the field the search was cleared from keeps the focus, got {:?}",
            gtk4::prelude::RootExt::focus(&window)
        );
        window.destroy();
    });
}

const PROBE_CHILD: &str = "TESSERA_PROBE_CHILD";
const PROBE_TEST: &str = "tests_probing_libadwaita_together_register_the_gtk_types_once";

/// Every test probes libadwaita first, all at once under the default thread count. The
/// probe registers GObject types, and GTK registers its own without a lock, so a probe off
/// the GTK thread, or before that thread has initialized GTK, can register `GtkWidget`
/// twice and crash the process. The crash is a race, so the test re-executes this binary
/// as a child and checks the cause: after probes from plain threads GTK is initialized,
/// which only the thread `test_synced` keeps does.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tests_probing_libadwaita_together_register_the_gtk_types_once() {
    if std::env::var_os(PROBE_CHILD).is_some() {
        let start = std::sync::Arc::new(std::sync::Barrier::new(32));
        let probes: Vec<_> = (0..32)
            .map(|_| {
                let start = std::sync::Arc::clone(&start);
                std::thread::spawn(move || {
                    start.wait();
                    support::libadwaita_or_unrun(PROBE_TEST)
                })
            })
            .collect();
        let answers: Vec<_> = probes
            .into_iter()
            .map(|probe| probe.join().expect("a probe ends without a panic"))
            .collect();
        assert!(answers.windows(2).all(|pair| pair[0] == pair[1]));
        assert!(
            gtk4::is_initialized(),
            "the probes ran before GTK was initialized, or off its thread"
        );
        return;
    }
    if !support::require_adwaita_display(PROBE_TEST) {
        return;
    }
    child::run_in_child(PROBE_TEST, &[(PROBE_CHILD, std::ffi::OsStr::new("1"))]);
}

/// The libadwaita sidebar draws the core's navigation rows: a caption header above the
/// first section of each titled group and a separator above the untitled last group.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_draws_the_navigation_rows_of_the_core() {
    use tessera_ui_test_support::conformance::{RealizedNavRow, assert_navigation_rows_match};
    if !support::require_adwaita_display("the_sidebar_draws_the_navigation_rows_of_the_core") {
        return;
    }

    crate::support::synced(|| {
        let app = application("navigation-rows");
        let window = open_preferences(&app, adwaita_look()).open();
        let (_selector, list, _search, _stack) = navigation_parts(&window);
        let sections = support::offered_sections();
        let mut realized = Vec::new();
        for (index, section) in sections.iter().enumerate() {
            let row = list.row_at_index(index as i32).expect("a row per section");
            if let Some(header) = row.header() {
                if header.is::<gtk4::Separator>() {
                    realized.push(RealizedNavRow::Separator);
                } else if let Some(label) =
                    find_widget(&header, &|w| w.is::<gtk4::Label>()).and_downcast::<gtk4::Label>()
                {
                    realized.push(RealizedNavRow::Caption(label.text().to_string()));
                }
            }
            realized.push(RealizedNavRow::Item(*section));
        }
        assert_navigation_rows_match(
            &sections,
            &tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE),
            &realized,
        );
        window.destroy();
    });
}
