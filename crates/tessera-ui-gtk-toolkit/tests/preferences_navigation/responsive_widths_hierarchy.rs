// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::SectionId;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};

const HEIGHT: i32 = 600;
const COMPACT_WIDTH: i32 = WindowSpec::PREFERENCES.compact_width() as i32;
const MEDIUM_WIDTH: i32 = COMPACT_WIDTH * 2;
const WIDE_WIDTH: i32 = COMPACT_WIDTH * 3;
const LOCALES: [&str; 2] = ["en", "pt-BR"];
fn application(name: &str) -> gtk4::Application {
    gtk4::init().expect("GTK display is available");
    support::application(format!("app.tesseratiling.test.widths.{name}"))
}

use support::{find_typed, find_widget, sidebar_rows, wait_until};

/// The preferences window of the plain look in `locale`, presented at `width` px.
fn open_at(app: &gtk4::Application, locale: &str, width: i32) -> gtk4::ApplicationWindow {
    let contributions = tessera_ui_test_support::test_support::extension::register_fake_extension();
    let model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale(locale),
    );
    let snapshot = model.clone();
    let look: Rc<dyn GtkLook> = Rc::new(PlainLook);
    configure_application_with_look(
        app,
        look,
        model,
        PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(())))
            .with_sections(contributions),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    let window = app.windows()[0]
        .clone()
        .downcast::<gtk4::ApplicationWindow>()
        .unwrap();
    window.set_default_size(width, HEIGHT);
    tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
    window.present();
    assert!(
        wait_until(|| window.surface().is_some_and(|s| s.width() > 0)),
        "window surface is realized"
    );
    window
}

/// Section navigation, accessible roles/names, keyboard operation and
/// non-zero geometry at `width` px in `locale`.
fn check(width: i32, locale: &str) {
    let id_suffix = locale.replace('-', "");
    let app = application(&format!("w{width}{id_suffix}"));
    let window = open_at(&app, locale, width);
    let root = window.clone().upcast::<gtk4::Widget>();
    let localizer = Localizer::with_locale(locale);
    let tag = format!("{locale} @ {width} px");
    // The sidebar leads with Application, but the window opens on the model's active tab.
    let model = PreferencesModel::from_config(tessera_settings::Settings::default(), &localizer);
    let opens_on = model.active_tab;
    // The window lists only the sections its model offers, in table order.
    let sections: Vec<_> = SectionId::all()
        .iter()
        .copied()
        .filter(|section| section.offered(&model))
        .collect();

    assert_eq!(
        window.title().unwrap_or_default().as_str(),
        localizer.text("ui-preferences-title"),
        "{tag}: window title"
    );

    let list = find_widget(&root, &|w| w.has_css_class("navigation-sidebar"))
        .expect("navigation list exists")
        .downcast::<gtk4::ListBox>()
        .unwrap();
    let stack = find_widget(&root, &|w| {
        w.downcast_ref::<gtk4::Stack>()
            .is_some_and(|stack| stack.child_by_name("spacing").is_some())
    })
    .expect("section stack exists")
    .downcast::<gtk4::Stack>()
    .unwrap();

    // In a narrow window the compact drop-down takes the sidebar's place and opens the same
    // sections; the list stays behind it and follows the selection.
    let narrow = width
        <= i32::try_from(WindowSpec::PREFERENCES.compact_width()).expect("compact width fits i32");
    let selector = narrow.then(|| {
        assert!(
            wait_until(
                || find_widget(&root, &|w| w.widget_name() == "compact-section-selector").is_some()
            ),
            "{tag}: the compact selector replaces the sidebar"
        );
        find_widget(&root, &|w| w.widget_name() == "compact-section-selector")
            .and_then(|w| w.downcast::<gtk4::DropDown>().ok())
            .expect("the selector is a drop-down")
    });
    // No zero-width collapse.
    assert!(
        wait_until(|| window.width() > 0 && stack.width() > 0),
        "{tag}: the sections are allocated"
    );
    match &selector {
        Some(selector) => {
            assert!(
                wait_until(|| selector.width() > 0),
                "{tag}: the selector is allocated"
            );
            assert!(!list.is_visible(), "{tag}: the sidebar gave way");
            // The window opens with the keyboard on the navigation it shows, not on the hidden
            // sidebar (WCAG 2.4.3).
            assert!(
                wait_until(
                    || gtk4::prelude::RootExt::focus(&window).is_some_and(|focus| {
                        focus == *selector.upcast_ref::<gtk4::Widget>()
                            || focus.is_ancestor(selector)
                    })
                ),
                "{tag}: the initial focus is on the compact selector"
            );
        }
        None => {
            assert!(
                wait_until(|| list.width() > 0),
                "{tag}: navigation is allocated"
            );
            assert!(list.height() > 0, "{tag}: navigation has height");
        }
    }

    // Every section has an entry: a button named after it, in this locale.
    let rows = sidebar_rows(&list);
    assert_eq!(
        rows.len(),
        sections.len(),
        "{tag}: one navigation entry per offered section"
    );
    for (row, section) in rows.iter().zip(&sections) {
        let title = section.title(&localizer);
        assert!(!title.is_empty(), "{tag}: section has a title");
        // The row is the one focus stop and the activation target: no button inside.
        assert!(
            row.is_focusable()
                && row.is_activatable()
                && find_typed::<gtk4::Button>(row.upcast_ref()).is_none(),
            "{tag}: entry is a single focusable, activatable row"
        );
        let name = find_widget(row.upcast_ref(), &|w| {
            w.downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text().as_str() == title)
        });
        assert!(name.is_some(), "{tag}: entry is named {title:?}");
        assert!(
            selector.is_some() || row.width() > 0,
            "{tag}: entry {title:?} is allocated"
        );
        let page = stack.child_by_name(section.id()).expect("section page");
        if section.id() == opens_on.id() {
            assert_eq!(
                stack.visible_child_name().as_deref(),
                Some(section.id()),
                "{tag}: the section the window opens on is the visible page"
            );
        }
        assert!(
            page.width() > 0 || section.id() != opens_on.id(),
            "{tag}: the section the window opens on is allocated"
        );
        assert_eq!(
            stack.page(&page).title().map(|t| t.to_string()),
            Some(title.clone()),
            "{tag}: stack page is titled {title:?}"
        );
    }

    // Navigation dispatch: activate each entry via button click or row activation;
    // verify stack visibility, list selection, and clean section change.
    for (index, section) in sections.iter().enumerate().rev() {
        let row = &rows[index];
        match &selector {
            // Another choice first: picking the one already shown opens nothing.
            Some(selector) => selector.set_selected(index as u32),
            None => row.emit_activate(),
        }
        assert!(
            wait_until(|| stack.visible_child_name().as_deref() == Some(section.id())),
            "{tag}: section {} opens",
            section.id()
        );
        assert_eq!(
            list.selected_row().map(|row| row.index()),
            Some(index as i32),
            "{tag}: list selection follows section {}",
            section.id()
        );
        let start: &gtk4::Widget = selector
            .as_ref()
            .map_or(row.upcast_ref(), |s| s.upcast_ref());
        walk(&window, &stack, start, section.id());
    }

    if let Some(selector) = &selector {
        // The drop-down is named for the reader, not by GTK's internal label (WCAG 4.1.2).
        assert!(
            support::accessible_label_is(selector, &localizer.text("ui-nav-sections-label")),
            "{tag}: the selector is named by the sections label"
        );
        // Keys alone choose a section: focus the selector, open it, move down, choose.
        let first = sections[0].id();
        let second = sections[1].id();
        selector.set_selected(0);
        assert!(
            wait_until(|| stack.visible_child_name().as_deref() == Some(first)),
            "{tag}: the first section is open before the keys"
        );
        // Choosing a section through the selector leaves the focus on it, not on a hidden row.
        assert!(
            gtk4::prelude::RootExt::focus(&window).is_some_and(|focus| {
                focus == selector.clone().upcast::<gtk4::Widget>() || focus.is_ancestor(selector)
            }),
            "{tag}: the focus stays on the selector after a choice"
        );
        support::press_keys(&window, &["Return"]);
        support::press_keys(&window, &["Down"]);
        support::press_keys(&window, &["Return"]);
        assert!(
            wait_until(|| stack.visible_child_name().as_deref() == Some(second)),
            "{tag}: Return, Down and Return in the selector open the second section"
        );
        assert_eq!(
            selector.selected(),
            1,
            "{tag}: the selector shows the choice"
        );
    }

    window.destroy();
}

fn check_width(width: i32) {
    gtk4::test_synced(move || {
        for locale in LOCALES {
            check(width, locale);
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_wide_width_the_sidebar_navigation_works_in_both_languages() {
    check_width(WIDE_WIDTH);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_medium_width_the_sidebar_navigation_works_in_both_languages() {
    check_width(MEDIUM_WIDTH);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn at_compact_width_the_section_selector_navigates_by_keyboard_in_both_languages() {
    check_width(COMPACT_WIDTH);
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
