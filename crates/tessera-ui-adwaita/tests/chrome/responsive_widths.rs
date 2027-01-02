// SPDX-License-Identifier: GPL-3.0-or-later
//! The window's content/titlebar attribution stays in the libadwaita frame
//! (`AdwToolbarView` + `AdwHeaderBar` around an `AdwOverlaySplitView`), never an
//! `AdwNavigationSplitView`; the hierarchy is validated by behavior at 1400,
//! 1000, 600 and 400 px: section navigation, accessible roles/names and keyboard
//! traversal. Needs a display (the `x11` live session).

#[path = "../narrow_width/fixture.rs"]
mod fixture;
use crate::support;

use crate::support::{accessible_label_is, en, find_widget, focus_is_inside, wait_until};
use fixture::open_at;

use gtk4::prelude::*;

const HEIGHT: i32 = 600;
/// The narrowest width the window must fit in (the core's `WindowSpec::narrow_width`).
const NARROW: i32 = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.narrow_width() as i32;

fn has_type(root: &gtk4::Widget, name: &str) -> bool {
    find_widget(root, &|widget| widget.type_().name() == name).is_some()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_chrome_uses_toolbar_view_and_header_bar_without_navigation_split_view() {
    if !support::require_adwaita_display(
        "the_chrome_uses_toolbar_view_and_header_bar_without_navigation_split_view",
    ) {
        return;
    }
    crate::support::synced(|| {
        let opened = open_at("AdwWidths.hierarchy", "en", 1000, HEIGHT);
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        assert!(
            has_type(&root, "AdwToolbarView"),
            "AdwToolbarView frames the window"
        );
        assert!(
            has_type(&root, "AdwHeaderBar"),
            "AdwHeaderBar is the titlebar (one for the sidebar, one for the content)"
        );
        assert!(
            has_type(&root, "AdwOverlaySplitView"),
            "sidebar sits in an overlay split view"
        );
        assert!(
            !has_type(&root, "AdwNavigationSplitView"),
            "the window never uses AdwNavigationSplitView"
        );
        window.destroy();
    })
}

/// Section navigation, accessible names/roles, focus traversal and non-zero
/// geometry of the preferences window at `width` px.
fn check_width(width: i32) {
    crate::support::synced(move || {
        let opened = fixture::open_with_sections(
            &format!("AdwWidths.width-{width}"),
            "en",
            tessera_ui::SectionId::Application,
            width,
            HEIGHT,
            true,
        );
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        // The core's compact breakpoint (`WindowSpec::compact_width`) is the compact form.
        let compact =
            width <= tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width() as i32;

        assert!(
            !window.title().unwrap_or_default().is_empty(),
            "window has a title"
        );
        let split = find_widget(&root, &|w| w.type_().name() == "AdwOverlaySplitView")
            .expect("overlay split view");
        let selector = find_widget(&root, &|w| w.downcast_ref::<gtk4::DropDown>().is_some())
            .expect("compact selector exists")
            .downcast::<gtk4::DropDown>()
            .unwrap();
        let sidebar = find_widget(&root, &|w| w.has_css_class("navigation-sidebar"))
            .expect("navigation sidebar exists");
        let list = find_widget(&sidebar, &|w| w.downcast_ref::<gtk4::ListBox>().is_some())
            .expect("navigation list")
            .downcast::<gtk4::ListBox>()
            .unwrap();
        let stack = find_widget(&root, &|w| {
            w.downcast_ref::<gtk4::Stack>()
                .is_some_and(|stack| stack.child_by_name("spacing").is_some())
        })
        .expect("section stack")
        .downcast::<gtk4::Stack>()
        .unwrap();

        assert!(
            wait_until(|| {
                selector.is_mapped() == compact
                    && split.property::<bool>("collapsed") == compact
                    && split.property::<bool>("show-sidebar") != compact
            }),
            "{width} px: compact form is {compact}"
        );

        // No zero-width collapse.
        let content = stack.clone().upcast::<gtk4::Widget>();
        assert!(wait_until(|| content.width() > 0 && split.width() > 0));
        assert!(
            content.width() <= width,
            "{width} px: section fits the window"
        );
        if compact {
            assert!(
                selector.width() > 0,
                "{width} px: compact selector has width"
            );
            assert_eq!(
                selector.accessible_role(),
                gtk4::AccessibleRole::ComboBox,
                "compact selector announces a combo box"
            );
            let expected_label = en("ui-nav-sections-label");
            assert!(
                accessible_label_is(&selector, &expected_label),
                "compact selector is named {expected_label:?}"
            );
        } else {
            assert!(sidebar.width() > 0, "{width} px: sidebar has width");
        }

        // Accessible roles and names of the navigation entries.
        let rows = support::sidebar_rows(&list);
        for row in &rows {
            assert!(row.is_focusable(), "a navigation row is a focus stop");
            let name = find_widget(row.upcast_ref(), &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| !label.text().is_empty())
            })
            .expect("navigation entry has a text name");
            assert!(
                !name
                    .downcast_ref::<gtk4::Label>()
                    .unwrap()
                    .text()
                    .is_empty()
            );
        }
        assert!(rows.len() >= 2, "navigation lists several sections");

        // Navigation keeps working: every section opens, from the sidebar when
        // wide and from the compact selector when narrow.
        let mut seen = std::collections::BTreeSet::new();
        seen.insert(
            stack
                .visible_child_name()
                .expect("a section is visible")
                .to_string(),
        );
        let model = tessera_ui::PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        let sections: Vec<_> = tessera_ui::SectionId::all()
            .iter()
            .filter(|id| id.offered(&model))
            .collect();
        assert_eq!(sections.len(), rows.len());
        for index in (0..rows.len()).rev() {
            let previous = stack.visible_child_name();
            if compact {
                selector.set_selected(index as u32);
            } else {
                rows[index].grab_focus();
                rows[index].emit_activate();
            }
            if index != 0 || previous.as_deref() != stack.visible_child_name().as_deref() {
                assert!(
                    wait_until(|| stack.visible_child_name() != previous),
                    "{width} px: section {index} opens"
                );
            }
            let start: &gtk4::Widget = if compact {
                selector.upcast_ref()
            } else {
                rows[index].upcast_ref()
            };
            walk(&window, &stack, start, sections[index].id());
            seen.insert(stack.visible_child_name().unwrap().to_string());
        }
        assert_eq!(
            seen.len(),
            rows.len(),
            "{width} px: each entry opens its own section"
        );

        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_1400_px_the_sidebar_navigation_works() {
    if !support::require_adwaita_display("at_1400_px_the_sidebar_navigation_works") {
        return;
    }
    check_width(1400);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_1000_px_the_sidebar_navigation_works() {
    if !support::require_adwaita_display("at_1000_px_the_sidebar_navigation_works") {
        return;
    }
    check_width(1000);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_400_px_the_compact_selector_replaces_the_sidebar() {
    if !support::require_adwaita_display("at_400_px_the_compact_selector_replaces_the_sidebar") {
        return;
    }
    check_width(NARROW);
}

/// The compact selector sits under a "Section" label, in one band with it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_400_px_the_section_selector_has_its_label() {
    if !support::require_adwaita_display("at_400_px_the_section_selector_has_its_label") {
        return;
    }
    crate::support::synced(|| {
        let opened = open_at("AdwWidths.section-label", "en", NARROW, HEIGHT);
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        let text = en("ui-nav-section-label");
        let label = find_widget(&root, &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text() == text.as_str())
        })
        .and_downcast::<gtk4::Label>()
        .expect("the band has the label");
        let selector = find_widget(&root, &|w| w.downcast_ref::<gtk4::DropDown>().is_some())
            .expect("compact selector exists");
        assert!(
            wait_until(|| label.is_mapped() && selector.is_mapped()),
            "the label and the selector are shown"
        );
        assert_eq!(
            selector.prev_sibling().as_ref(),
            Some(label.upcast_ref::<gtk4::Widget>()),
            "the label is right above the selector"
        );
        window.destroy();
    })
}

// Between the narrow width and the compact breakpoint (`WindowSpec`): fails if chrome.ui regresses.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_600_px_the_compact_selector_replaces_the_sidebar() {
    if !support::require_adwaita_display("at_600_px_the_compact_selector_replaces_the_sidebar") {
        return;
    }
    check_width(600);
}

/// The placeholder text of the navigation search field.
fn search_placeholder() -> String {
    en("ui-nav-search-placeholder")
}

/// Presses Ctrl+K as the controllers of `window` see it; whether one claimed it.
fn press_ctrl_k(window: &gtk4::ApplicationWindow) -> bool {
    let controllers = window.observe_controllers();
    let mut claimed = false;
    for index in 0..controllers.n_items() {
        let Some(controller) = controllers
            .item(index)
            .and_then(|object| object.downcast::<gtk4::EventControllerKey>().ok())
        else {
            continue;
        };
        claimed |= controller.emit_by_name::<bool>(
            "key-pressed",
            &[
                &gtk4::gdk::Key::k,
                &0u32,
                &gtk4::gdk::ModifierType::CONTROL_MASK,
            ],
        );
    }
    claimed
}

fn split_view(root: &gtk4::Widget) -> gtk4::Widget {
    find_widget(root, &|w| w.type_().name() == "AdwOverlaySplitView").expect("overlay split view")
}

/// Ctrl+K reaches the field in both forms: where the sidebar is on screen it focuses the field,
/// and where it is collapsed it reopens the sidebar first.
fn check_ctrl_k(width: i32, sidebar_on_screen: bool) {
    crate::support::synced(move || {
        let opened = open_at(&format!("AdwWidths.ctrl-k-{width}"), "en", width, HEIGHT);
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        let search = support::navigation_search(&root, &search_placeholder());
        let split = split_view(&root);
        assert!(
            wait_until(|| split.property::<bool>("collapsed") != sidebar_on_screen
                && search.is_mapped() == sidebar_on_screen),
            "{width} px: the field is on screen only with the sidebar"
        );

        assert_eq!(press_ctrl_k(&window), sidebar_on_screen);
        assert!(
            wait_until(|| focus_is_inside(&window, &search)),
            "{width} px: Ctrl+K focuses the field, got {:?}",
            gtk4::prelude::RootExt::focus(&window)
        );
        assert!(
            split.property::<bool>("show-sidebar"),
            "{width} px: Ctrl+K leaves the sidebar open"
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_1000_px_ctrl_k_reaches_the_search_field() {
    if !support::require_adwaita_display("at_1000_px_ctrl_k_reaches_the_search_field") {
        return;
    }
    check_ctrl_k(1000, true);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_400_px_ctrl_k_brings_the_sidebar_back_and_focuses_the_field() {
    if !support::require_adwaita_display(
        "at_400_px_ctrl_k_brings_the_sidebar_back_and_focuses_the_field",
    ) {
        return;
    }
    check_ctrl_k(NARROW, false);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_600_px_ctrl_k_brings_the_sidebar_back_and_focuses_the_field() {
    if !support::require_adwaita_display(
        "at_600_px_ctrl_k_brings_the_sidebar_back_and_focuses_the_field",
    ) {
        return;
    }
    check_ctrl_k(600, false);
}

/// The compact form has no header toggle either: the field goes with the sidebar in the
/// narrow window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_compact_form_has_no_search_toggle_in_the_header() {
    if !support::require_adwaita_display("the_compact_form_has_no_search_toggle_in_the_header") {
        return;
    }
    crate::support::synced(|| {
        let opened = open_at("AdwWidths.search-toggle", "en", NARROW, HEIGHT);
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        let search = support::navigation_search(&root, &search_placeholder());
        let header = find_widget(&root, &|w| w.widget_name() == "content-header")
            .expect("the window has a content header bar");
        assert!(
            find_widget(&header, &|w| w.is::<gtk4::ToggleButton>()).is_none(),
            "the header has no toggle that brings the search back"
        );
        assert!(
            wait_until(|| !search.is_mapped()),
            "the field leaves with the collapsed sidebar"
        );
        window.destroy();
    });
}

/// The search field is the top of the sidebar, above the section list and narrower than the
/// window, in the wide form.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn in_the_wide_form_the_search_field_tops_the_sidebar() {
    if !support::require_adwaita_display("in_the_wide_form_the_search_field_tops_the_sidebar") {
        return;
    }
    crate::support::synced(|| {
        let opened = open_at("AdwWidths.search-in-sidebar", "en", 1000, HEIGHT);
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        let search = support::navigation_search(&root, &search_placeholder());
        let sidebar = split_view(&root)
            .property::<Option<gtk4::Widget>>("sidebar")
            .expect("the split view has a sidebar");
        let list = support::sections_list(&root).expect("the section list");
        assert!(
            wait_until(|| search.is_mapped() && list.is_mapped()),
            "the field is on screen"
        );
        assert!(
            search.is_ancestor(&sidebar),
            "the field is inside the sidebar"
        );
        let search_bounds = search
            .compute_bounds(&window)
            .expect("the field has bounds in the window");
        let list_bounds = list
            .compute_bounds(&window)
            .expect("the list has bounds in the window");
        assert!(
            search_bounds.y() + search_bounds.height() <= list_bounds.y() + 1.0,
            "the field ({search_bounds:?}) is above the sections ({list_bounds:?})"
        );
        assert!(
            search_bounds.width() < 1000.0 / 2.0,
            "the field is a column wide, not the window: {}",
            search_bounds.width()
        );
        window.destroy();
    });
}

/// The content column fills the window beyond libadwaita's 600 px clamp and stops at the
/// look table's page column: at 1400 px the groups of the open page are wider than 600 px and
/// no wider than `Measure::PageColumnMaxWidth`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_column_is_capped_at_the_table_width_in_a_wide_window() {
    if !support::require_adwaita_display(
        "the_page_column_is_capped_at_the_table_width_in_a_wide_window",
    ) {
        return;
    }
    crate::support::synced(|| {
        use tessera_ui::toolkit::layout::TranslationTable;
        use tessera_ui::toolkit::names::Measure;
        let cap = i32::try_from(
            tessera_ui_tables::adwaita::Libadwaita.metric(Measure::PageColumnMaxWidth),
        )
        .expect("a width");
        let opened = open_at("AdwWidths.column", "en", 1400, HEIGHT);
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        let group = find_widget(&root, &|w| {
            w.type_().name() == "AdwPreferencesGroup" && w.is_mapped()
        })
        .expect("a group of the open page is on screen");
        assert!(
            group.width() > 600,
            "the page column is {} px wide in a 1400 px window: it fills past the clamp",
            group.width()
        );
        assert!(
            group.width() <= cap,
            "the page column is {} px wide in a 1400 px window: it is capped at {cap} px",
            group.width()
        );
        window.destroy();
    })
}

/// A dropdown row shows its whole value when the window is wide.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn no_dropdown_row_cuts_its_value_in_a_wide_window() {
    if !support::require_adwaita_display("no_dropdown_row_cuts_its_value_in_a_wide_window") {
        return;
    }
    crate::support::synced(|| {
        let opened = open_at("AdwWidths.dropdown-values", "en", 1400, HEIGHT);
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        let mut cut = Vec::new();
        let mut checked = 0;
        let mut stack = vec![root];
        while let Some(widget) = stack.pop() {
            let mut child = widget.first_child();
            while let Some(current) = child {
                stack.push(current.clone());
                child = current.next_sibling();
            }
            if widget.type_().name() != "AdwComboRow" || !widget.is_mapped() {
                continue;
            }
            let Some(item) = widget.property::<Option<gtk4::glib::Object>>("selected-item") else {
                continue;
            };
            let Some(value) = item
                .downcast_ref::<gtk4::StringObject>()
                .map(|item| item.string())
            else {
                continue;
            };
            let label = find_widget(&widget, &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.label() == value && label.is_mapped())
            });
            if let Some(label) = label.and_then(|w| w.downcast::<gtk4::Label>().ok()) {
                checked += 1;
                if label.layout().is_ellipsized() {
                    cut.push(value.to_string());
                }
            }
        }
        assert!(checked > 0, "a dropdown row with a value is on screen");
        assert!(cut.is_empty(), "dropdown values cut at 1400 px: {cut:?}");
        window.destroy();
    })
}

fn walk(window: &gtk4::ApplicationWindow, stack: &gtk4::Stack, start: &gtk4::Widget, slug: &str) {
    assert_eq!(stack.visible_child_name().as_deref(), Some(slug));
    let page = stack.visible_child().expect("open page");
    assert!(wait_until(|| window.is_active()
        && page.is_mapped()
        && page.width() > 0
        && !stack.is_transition_running()));
    assert!(start.grab_focus(), "{slug}: focus navigation");
    let keyboard = tessera_ui_linux_test_support::gtk::KeyboardInput::new(window);
    let mut forward = Vec::new();
    for key in ["Tab", "shift+Tab"] {
        let mut seen = Vec::new();
        let mut entered = false;
        loop {
            keyboard.press(key);
            let focus = gtk4::prelude::RootExt::focus(window).expect("lost keyboard focus");
            assert!(
                window.is_active() && focus.is_ancestor(window),
                "{slug}: {key} left window"
            );
            if focus == *start || focus.is_ancestor(start) {
                assert!(entered, "{slug}: {key} skipped page");
                eprintln!("{slug}: {key} presses={}", seen.len() + 1);
                break;
            }
            entered |= focus.is_ancestor(&page);
            assert!(!seen.contains(&focus), "{slug}: {key} repeated {focus:?}");
            seen.push(focus);
        }
        if key == "Tab" {
            forward = seen;
        } else {
            forward.reverse();
            assert_eq!(seen, forward, "{slug}: reverse focus order");
        }
    }
}
