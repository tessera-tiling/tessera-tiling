// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId};
use tessera_ui::preferences::{ScopeChoice, WorkspaceAssignmentRow, WorkspaceLayoutRow};
use tessera_ui_gtk_toolkit::PreferencesServices;

use super::helpers::adw_type;
use super::walk;
use super::walker::find_where;
use crate::provider::AdwLook;

/// The libadwaita look, initialized for the GTK display of the test, or `None` when the suite
/// runs without it (`widget_suite_look`).
fn initialized() -> Option<AdwLook> {
    gtk4::init().expect("GTK display is available");
    let look = crate::test_support::widget_suite_look_or_unrun("widgets tests")?;
    look.adw().init().expect("libadwaita initializes");
    Some(look)
}

/// Whether `widget` is of the libadwaita type `name`.
fn is(widget: &gtk4::Widget, name: &str) -> bool {
    widget.type_().is_a(adw_type(name))
}

/// A model that fills every optional part of every tab (the fixture of
/// the GTK factory's tests).
fn model_with_everything(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::from_config(tessera_settings::Settings::default(), localizer);
    model.outputs = vec!["DP-1".into(), "HDMI-1".into()];
    model.scope = ScopeChoice::Output("HDMI-1".into());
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
    model.workspace_assignment_rows = vec![WorkspaceAssignmentRow {
        enabled: true,
        id: "Browser".into(),
        window_titles: vec!["Invoice *".into()],
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(1),
        ),
    }];
    model.floating.add_application("org.example.App");
    model
        .floating
        .set_rule_titles(0, vec!["Popup".into()])
        .expect("rule exists");

    model
}

fn named(root: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
    let mut found = None;
    walk(root, &mut |widget| {
        if found.is_none() && widget.widget_name() == name {
            found = Some(widget.clone());
        }
    });
    found
}

/// The preferences window of `look` over `model`, presented and settled.
fn open(
    look: &AdwLook,
    model: &PreferencesModel,
    id: &str,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    let app = gtk4::Application::builder().application_id(id).build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the application registers");
    let snapshot = model.clone();
    let services = PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(())));
    let window = tessera_ui_gtk_toolkit::present_preferences_with_services(&app, look, &services);
    window.present();
    let main_context = gtk4::glib::MainContext::default();
    while main_context.pending() {
        main_context.iteration(false);
    }
    (app, window)
}

/// The stack that holds the pages of the sections.
fn section_stack(window: &gtk4::ApplicationWindow) -> gtk4::Stack {
    find_where::<gtk4::Stack>(window.upcast_ref(), &|stack| {
        stack.child_by_name(SECTIONS[0].id.id()).is_some()
    })
    .expect("the window has a stack of sections")
}

/// Lets the main loop run until it has nothing left to do.
fn settle() {
    let main_context = gtk4::glib::MainContext::default();
    while main_context.pending() {
        main_context.iteration(false);
    }
}

/// Opens every fold of `page`, the ones its folds hold too: a control inside a closed fold is
/// not on the page until the fold opens (a search opens it on the way to the control).
fn open_folds(page: &gtk4::Widget) {
    let mut opened = std::collections::HashSet::new();
    loop {
        let mut closed = Vec::new();
        walk(page, &mut |widget| {
            if let Some(toggle) = widget.downcast_ref::<gtk4::ToggleButton>()
                && toggle.has_css_class("tessera-fold")
                && !toggle.is_active()
                && !opened.contains(&toggle.as_ptr())
            {
                closed.push(toggle.clone());
            }
        });
        if closed.is_empty() {
            return;
        }
        for toggle in closed {
            opened.insert(toggle.as_ptr());
            toggle.emit_clicked();
        }
        settle();
    }
}

/// The page of `section`, once the window shows it.
fn shown_page(window: &gtk4::ApplicationWindow, section: SectionId) -> gtk4::Widget {
    let stack = section_stack(window);
    stack.set_visible_child_name(section.id());
    let page = stack
        .child_by_name(section.id())
        .expect("the stack has the page");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !(page.is_mapped() && page.width() > 0) && std::time::Instant::now() < deadline {
        gtk4::glib::MainContext::default().iteration(false);
    }
    settle();
    page
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_look_builds_every_tab_as_a_page() {
    if !crate::test_env::require_profile(
        "the_adwaita_look_builds_every_tab_as_a_page",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = initialized() else {
            return;
        };

        let localizer = Localizer::with_locale("en");
        let model = model_with_everything(&localizer);
        let (_app, window) = open(&look, &model, "app.tesseratiling.AdwTabs");

        let pages: Vec<_> = SECTIONS
            .iter()
            .map(|section| {
                let page = shown_page(&window, section.id);
                open_folds(&page);
                page
            })
            .collect();
        for (section, page) in SECTIONS.iter().zip(&pages) {
            assert!(
                is(page, "AdwPreferencesPage"),
                "the {} tab is a libadwaita page, not a {}",
                section.slug,
                page.type_().name()
            );
        }

        // Every libadwaita row sits in a boxed list, the only place it is drawn as a row.
        for page in &pages {
            walk(page, &mut |widget| {
                if is(widget, "AdwPreferencesRow") {
                    assert!(!widget.property::<bool>("use-markup"));
                    assert!(
                        widget
                            .parent()
                            .is_some_and(|parent| parent.is::<gtk4::ListBox>()),
                        "a {} ({}) outside a list, in a {}",
                        widget.type_().name(),
                        widget.widget_name(),
                        widget
                            .parent()
                            .map_or_else(String::new, |parent| parent.type_().name().to_string())
                    );
                }
            });
        }

        // The search reaches every control it names. The monitor switch is on the page, so in
        // the search, only while the page moves windows to monitors (`SearchIndex::offered`).
        let offered = tessera_ui::build_search_index(&localizer).offered(&model);
        let mut missing = Vec::new();
        for section in SECTIONS {
            for entry in section
                .search_entries(&localizer)
                .into_iter()
                .filter(|entry| {
                    offered
                        .entries()
                        .iter()
                        .any(|offered| offered.key == entry.key)
                })
            {
                // The organization switch is in the window header.
                if entry.anchor == tessera_ui::preferences::edit::ControlId::Tiling.id() {
                    continue;
                }
                // The page names a control by its id or by the anchor itself.
                let control = &entry.anchor;
                if !pages.iter().any(|page| {
                    named(page, &entry.anchor)
                        .or_else(|| named(page, control))
                        .is_some()
                }) {
                    missing.push(entry.anchor.clone());
                }
            }
        }
        assert!(missing.is_empty(), "no control named {missing:?}");
        window.destroy();
    })
}

/// A wide window keeps the Layouts section readable in this look.
///
/// A libadwaita page holds its groups in a column that is clamped, so a row beside another
/// column can be narrow; no text of a row may wrap letter by letter, and no scrolled column may
/// be squeezed below its minimum beside another one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_look_keeps_wide_sections_readable() {
    if !crate::test_env::require_profile(
        "the_adwaita_look_keeps_wide_sections_readable",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    /// The most lines a title or a note may take in a row.
    const MOST_LINES: i32 = 4;

    gtk4::test_synced(|| {
        let Some(look) = initialized() else {
            return;
        };

        let localizer = Localizer::with_locale("en");
        let model = model_with_everything(&localizer);
        let (_app, window) = open(&look, &model, "app.tesseratiling.AdwWide");
        let page = shown_page(&window, SectionId::Layouts);

        // A hidden control (a rejection, an empty state) is never allocated.
        let mut rows = 0;
        let mut labels = Vec::new();
        let mut columns = Vec::new();
        walk(&page, &mut |widget| {
            if !widget.is_visible() || widget.width() == 0 {
                return;
            }
            if widget.is::<gtk4::ListBoxRow>() {
                rows += 1;
            } else if widget.is::<gtk4::ScrolledWindow>() {
                columns.push(widget.clone());
            } else if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
                labels.push(label.clone());
            }
        });
        assert!(rows > 0, "layouts: no row was measured");
        for label in &labels {
            assert!(
                label.layout().line_count() <= MOST_LINES,
                "layouts: {:?} wraps on {} lines in {} px",
                label.text(),
                label.layout().line_count(),
                label.width()
            );
        }
        for column in &columns {
            // The cycle gallery is a column of its own beside the detail: it may be narrow,
            // but never narrower than its content asks for.
            let (least, _, _, _) = column.measure(gtk4::Orientation::Horizontal, -1);
            assert!(
                column.width() >= least.max(1),
                "layouts: a column is {} px wide, below its minimum of {least} px",
                column.width()
            );
        }
        window.destroy();
    })
}

/// A titled group shows its title once, as a level-2 heading, and names its list by it (WCAG
/// 1.3.1); libadwaita's own private title label is not drawn.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_titled_group_shows_one_level_two_heading_that_labels_its_list() {
    if !crate::test_env::require_profile(
        "a_titled_group_shows_one_level_two_heading_that_labels_its_list",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = initialized() else {
            return;
        };
        let localizer = Localizer::with_locale("en");
        let model = model_with_everything(&localizer);
        let (_app, window) = open(&look, &model, "app.tesseratiling.AdwGroup");

        let mut groups = Vec::new();
        for section in SECTIONS {
            let page = shown_page(&window, section.id);
            walk(&page, &mut |widget| {
                if is(widget, "AdwPreferencesGroup") {
                    groups.push(widget.clone());
                }
            });
        }
        let mut titled = 0;
        for group in &groups {
            // The core-declared heading sits right above the group, in the frame that holds both
            // (`preferences_group`); the group that wraps the content of a page has none.
            let Some(heading) = group
                .prev_sibling()
                .and_downcast::<gtk4::Label>()
                .filter(|heading| !heading.text().is_empty())
            else {
                continue;
            };
            let frame = group
                .parent()
                .expect("the heading and its group share a frame");
            titled += 1;
            let mut drawn = 0;
            walk(&frame, &mut |widget| {
                if let Some(label) = widget.downcast_ref::<gtk4::Label>()
                    && label.is_visible()
                    && label.text() == heading.text()
                {
                    drawn += 1;
                }
            });
            assert_eq!(
                drawn,
                1,
                "the title {:?} is drawn exactly once",
                heading.text()
            );
            assert_eq!(group.property::<String>("title"), "", "no second title");
            assert!(
                gtk4::test_accessible_has_property(&heading, gtk4::AccessibleProperty::Level),
                "the heading carries its level"
            );
            let list =
                find_where::<gtk4::ListBox>(group, &|_| true).expect("the group holds its list");
            assert!(
                gtk4::test_accessible_has_relation(&list, gtk4::AccessibleRelation::LabelledBy),
                "the list of {:?} is labelled by the heading",
                heading.text()
            );
        }
        assert!(titled > 0, "the window has a titled group");
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn pro_pages_follow_the_license_in_an_open_window() {
    if !crate::test_env::require_profile(
        "pro_pages_follow_the_license_in_an_open_window",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        use tessera_ui_test_support::test_support::extension::navigation_fixture::{
            register, update,
        };
        let pages = register();
        let words = tessera_i18n::Localizer::with_locale("en");
        let mut model = tessera_ui::PreferencesModel::new(&words);

        let Some(look) = initialized() else { return };
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.AdwNavigation")
            .build();
        app.register(None::<&gtk4::gio::Cancellable>).unwrap();
        let state = Rc::new(std::cell::RefCell::new(model.clone()));
        let snapshot = state.clone();
        let services = PreferencesServices::new(
            Rc::new(move || snapshot.borrow().clone()),
            Rc::new(|_| Ok(())),
        )
        .with_sections(pages);
        let window =
            tessera_ui_gtk_toolkit::present_preferences_with_services(&app, &look, &services);
        for active in [false, true, false, true] {
            let expected = update(&mut model, active);
            state.replace(model.clone());
            assert!(tessera_ui_gtk_toolkit::preferences::show_section(
                &window,
                if active {
                    SectionId::Layouts
                } else {
                    SectionId::Session
                }
            ));
            settle();
            let entry = named(window.upcast_ref(), "navigation-search")
                .unwrap()
                .downcast::<gtk4::SearchEntry>()
                .unwrap();
            let results = named(window.upcast_ref(), "search-results").unwrap();
            for (section, visible) in expected {
                entry.set_text(&section.title(&words));
                entry.emit_by_name::<()>("search-changed", &[]);
                assert_eq!(
                    results
                        .first_child()
                        .and_then(|row| row.first_child())
                        .is_some_and(|child| child.is::<gtk4::Button>()),
                    visible
                );
                assert_eq!(named(window.upcast_ref(), section.id()).is_some(), visible);
            }
        }
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn pro_pages_follow_without_moving_the_open_page() {
    if !crate::test_env::require_profile(
        "pro_pages_follow_without_moving_the_open_page",
        // Another application comes forward only through a window manager, and only X11 says so.
        &["x11", "all", "xfce"],
    ) {
        return;
    }
    pro_pages("pro_pages_follow_without_moving_the_open_page", true);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_page_stays_open_while_pro_pages_come_and_go() {
    if !crate::test_env::require_profile(
        "every_page_stays_open_while_pro_pages_come_and_go",
        &["x11-bare", "x11", "gnome-wayland", "all"],
    ) {
        return;
    }
    pro_pages("every_page_stays_open_while_pro_pages_come_and_go", false);
}

/// Pro pages come and go: behind another application on the open Pro page, or in the compact window on
/// each page.
fn pro_pages(test: &'static str, behind_another_application: bool) {
    gtk4::test_synced(move || {
        use tessera_ui_test_support::test_support::extension::navigation_fixture::{
            register, update,
        };
        let pages = register();
        let words = tessera_i18n::Localizer::with_locale("en");
        let mut model = tessera_ui::PreferencesModel::new(&words);

        let Some(look) = initialized() else { return };
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.AdwSelection")
            .build();
        app.register(None::<&gtk4::gio::Cancellable>).unwrap();
        let state = Rc::new(std::cell::RefCell::new(model.clone()));
        let snapshot = state.clone();
        let services = PreferencesServices::new(
            Rc::new(move || snapshot.borrow().clone()),
            Rc::new(|_| Ok(())),
        )
        .with_sections(pages);
        let native =
            tessera_ui_gtk_toolkit::preferences::NativeWindow::new(&app, Rc::new(look), &services);
        use tessera_ui::preferences::window_controller::WindowInput;
        let activate = update(&mut model, false)[0].0;
        state.replace(model.clone());
        native.open(Some(activate.id()));
        settle();
        let window = native.window().unwrap();
        if behind_another_application {
            let sync = update(&mut model, true)[1].0;
            state.replace(model.clone());
            native.post(WindowInput::ModelChanged);
            native.post(WindowInput::SectionPicked(sync));
            settle();
            assert_eq!(native.section(), Some(sync));
            let other = tessera_ui_linux_test_support::gtk::OtherApplication::in_front(test);
            assert!(tessera_ui_linux_test_support::gtk::wait_until(
                || !window.is_active()
            ));
            tessera_ui_test_support::conformance::assert_pro_withdrawal_in_background(
                activate,
                sync,
                || tessera_ui_test_support::conformance::BackgroundProjection {
                    section: native.section(),
                    focused: native.focused(),
                    preferences_active: window.is_active(),
                    other_active: other.is_active(),
                },
                || {
                    update(&mut model, false);
                    state.replace(model.clone());
                    native.post(WindowInput::ModelChanged);
                    // Long enough for the window manager to answer a window that asks to come
                    // forward.
                    tessera_ui_linux_test_support::gtk::settle_layout();
                },
            );
            drop(other);
            window.close();
            return;
        }
        let spec = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES;
        let width = i32::try_from(spec.compact_width() / 2).unwrap();
        window.set_default_size(width, i32::try_from(spec.height()).unwrap());
        tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
        window.present();
        let selector = named(window.upcast_ref(), "compact-section-selector")
            .unwrap()
            .downcast::<gtk4::DropDown>()
            .unwrap();
        assert!(tessera_ui_linux_test_support::gtk::wait_until(
            || selector.is_mapped()
        ));
        for page in [
            activate,
            SectionId::Layouts,
            SectionId::Spacing,
            SectionId::Mouse,
            SectionId::About,
        ] {
            for active in [true, false] {
                native.post(WindowInput::SectionPicked(page));
                settle();
                assert_eq!(native.section(), Some(page));
                let expected = update(&mut model, active);
                state.replace(model.clone());
                native.post(WindowInput::ModelChanged);
                settle();
                assert_eq!(native.section(), Some(page));
                let order = native.sidebar_order();
                for (id, offered) in expected {
                    assert_eq!(order.contains(&id), offered);
                }
                assert_eq!(selector.model().unwrap().n_items() as usize, order.len());
                assert_eq!(order[selector.selected() as usize], page);
                for (index, id) in order.into_iter().enumerate() {
                    selector.set_selected(u32::try_from(index).unwrap());
                    settle();
                    assert_eq!(native.section(), Some(id));
                }
            }
        }
        window.close();
    });
}
