// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
#[path = "../narrow_width/room.rs"]
mod room;
#[path = "../support/chrome.rs"]
mod support;

mod accent_row;
mod appearance;
mod baseline_warnings;
mod custom_card;
mod cycle_separators;
mod dialog_closed_once;
mod dialog_escape;
mod error_banner;
mod fixed_width;
mod fold_header;
mod fold_height;
mod fold_open;
mod gallery_grid;
mod header;
mod matrix;
mod narrow_layout;
mod narrow_minimum;
mod narrow_no_truncation;
mod not_above;
mod number_box;
mod rejection_opens_fold;
mod responsive_widths;
mod restore_foot;
mod row_padding;
mod row_titles;
mod saved_toast;
mod search_layout;
mod secondary_surfaces;
mod section_heading;
mod shortcuts_search_width;
mod slider_accent;
mod verdict_role;
mod wide_minimum;
mod work_area_height;

use support::DISPLAY_PROFILES;
use support::test_env;

use support::{adwaita_look, find_stack, find_widget, open_preferences, texts_under};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::DecorationsSupport;
use tessera_ui::preferences::PreferenceTab;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId, build_search_index};
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::{ChromeParts, GtkLook, PlainLook};

/// Overrides the initial size while retaining the real look and its chrome.
struct InitiallySizedLook {
    inner: Rc<dyn GtkLook>,
    size: (i32, i32),
}

impl GtkLook for InitiallySizedLook {
    fn chrome(&self) -> Rc<dyn tessera_ui_gtk_toolkit::preferences::WindowChrome> {
        Rc::new(InitiallySizedChrome(self.inner.chrome(), self.size))
    }
    fn page(&self) -> Box<dyn tessera_ui_gtk_toolkit::preferences::PageFrame> {
        self.inner.page()
    }
    fn dialogs(&self) -> Rc<dyn tessera_ui_gtk_toolkit::preferences::DialogHost> {
        self.inner.dialogs()
    }
    fn design(&self) -> tessera_ui::Design {
        self.inner.design()
    }
    fn draws_page_title(&self) -> bool {
        self.inner.draws_page_title()
    }
    fn realizer(
        &self,
        app: &gtk4::Application,
        localizer: Rc<Localizer>,
        sink: tessera_ui::toolkit::event::EventSink,
    ) -> Box<dyn tessera_ui_gtk_toolkit::preferences::TreeRealizer> {
        self.inner.realizer(app, localizer, sink)
    }
}

struct InitiallySizedChrome(
    Rc<dyn tessera_ui_gtk_toolkit::preferences::WindowChrome>,
    (i32, i32),
);

impl tessera_ui_gtk_toolkit::preferences::WindowChrome for InitiallySizedChrome {
    fn build(
        &self,
        app: &gtk4::Application,
        mut parts: ChromeParts,
    ) -> tessera_ui_gtk_toolkit::preferences::ChromeWindow {
        parts.size = self.1;
        self.0.build(app, parts)
    }
}

fn wayland() -> bool {
    gtk4::gdk::Display::default()
        .expect("display")
        .type_()
        .name()
        .contains("Wayland")
}

/// The fixed width of the preferences window.
const WIDTH: i32 = WindowSpec::PREFERENCES.width() as i32;

/// What the default and minimum sizes of `window` hold around its content: without a compositor
/// the surface is the default size and its resize-handle margin is inside it; with one the shadow
/// lies outside.
pub(crate) fn chrome(window: &impl IsA<gtk4::Window>) -> i32 {
    if gtk4::prelude::WidgetExt::display(window.upcast_ref::<gtk4::Window>()).is_composited() {
        0
    } else {
        2 * window.upcast_ref::<gtk4::Window>().surface_transform().0 as i32
    }
}

/// Asks `window` for content of `width` × `height` px.
pub(crate) fn set_content_size(
    window: &(impl IsA<gtk4::Window> + IsA<gtk4::Widget> + IsA<gtk4::Native>),
    width: i32,
    height: i32,
) {
    let chrome = chrome(window);
    window.set_default_size(width + chrome, height + chrome);
}

/// The content size of `window`: what its reader sees, inside the margin.
pub(crate) fn content_size(
    window: &(impl IsA<gtk4::Window> + IsA<gtk4::Widget> + IsA<gtk4::Native>),
) -> (i32, i32) {
    (window.width(), window.height())
}

fn application(name: &str) -> gtk4::Application {
    gtk4::init().expect("GTK display is available");
    support::application(format!("app.tesseratiling.AdwChrome.{name}"))
}

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::from_config(
        Settings::default(),
        &tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE),
    );
    model.general.ui_styles = support::offered_looks();
    model.active_tab = tessera_ui::SectionId::Application;
    model
}

use support::wait_until;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_finds_a_control_and_focuses_it() {
    if !test_env::require_profile(
        "the_search_finds_a_control_and_focuses_it",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_search_finds_a_control_and_focuses_it") {
        return;
    }
    crate::support::synced(|| {
        let app = application("search-focus");
        let look: Rc<dyn GtkLook> = adwaita_look();
        let window = open_preferences(&app, look).model(model()).open();
        let root = window.clone().upcast::<gtk4::Widget>();
        let localizer = tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE);
        let query = localizer.text("ui-search-entry-window-margins");
        let hit = build_search_index(&localizer)
            .search(&query)
            .into_iter()
            .next()
            .expect("window margins label matches a preference");
        // The closed popovers of the choice widgets carry their own search
        // entries, so the navigation field is picked by its placeholder.
        let placeholder = localizer.text("ui-nav-search-placeholder");
        let search = find_widget(&root, &|widget| {
            widget
                .downcast_ref::<gtk4::SearchEntry>()
                .is_some_and(|entry| {
                    entry.widget_name() == "navigation-search"
                        && entry.placeholder_text().as_deref() == Some(placeholder.as_str())
                })
        })
        .expect("preferences contain the navigation search entry")
        .downcast::<gtk4::SearchEntry>()
        .unwrap();
        let mut position = 0;
        assert!(wait_until(|| search.is_mapped()));
        search.insert_text(&query, &mut position);
        let sidebar = find_widget(&root, &|widget| widget.widget_name() == "search-results")
            .expect("preferences contain the search results list");
        assert!(
            wait_until(|| {
                find_widget(&sidebar, &|widget| {
                    widget
                        .downcast_ref::<gtk4::Label>()
                        .is_some_and(|label| label.text().as_str() == hit.entry.label)
                })
                .is_some()
            }),
            "search shows a matching result label"
        );
        let result_label = find_widget(&sidebar, &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text().as_str() == hit.entry.label)
        })
        .unwrap();
        let mut ancestor = result_label.parent();
        let result = loop {
            let widget = ancestor.expect("result label belongs to a button");
            if let Ok(button) = widget.clone().downcast::<gtk4::Button>() {
                break button;
            }
            ancestor = widget.parent();
        };
        assert!(result.grab_focus());
        assert!(
            result.has_focus() || result.is_focus(),
            "search result receives keyboard focus"
        );
        result.activate();
        assert!(
            wait_until(
                || find_widget(&root, &|widget| widget.widget_name() == hit.entry.anchor).is_some()
            ),
            "search result targets {}",
            hit.entry.anchor
        );
        let target = find_widget(&root, &|widget| widget.widget_name() == hit.entry.anchor)
            .unwrap_or_else(|| panic!("search result targets {}", hit.entry.anchor));
        assert!(
            wait_until(|| target.has_focus() || target.is_focus()),
            "activating result focuses {} ({}) ; focus is {:?}",
            hit.entry.anchor,
            target.type_().name(),
            gtk4::prelude::RootExt::focus(&window).map(|focus| focus.widget_name())
        );
        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_keeps_its_size_and_focus_across_a_language_rebuild() {
    if !test_env::require_profile(
        "the_window_keeps_its_size_and_focus_across_a_language_rebuild",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun(
        "the_window_keeps_its_size_and_focus_across_a_language_rebuild",
    ) {
        return;
    }
    crate::support::synced(|| {
        let app = application("language-rebuild");
        let config = Settings::default();
        let stored: Rc<Cell<Option<&'static str>>> = Rc::new(Cell::new(None));
        let snapshot_config = config.clone();
        let snapshot_stored = Rc::clone(&stored);
        let snapshot = move || {
            let mut model = PreferencesModel::from_config(
                snapshot_config.clone(),
                &Localizer::with_locale(snapshot_stored.get().unwrap_or("en")),
            );
            model.general.language = snapshot_stored.get();
            model.active_tab = tessera_ui::SectionId::Application;
            model
        };
        let initial = snapshot();
        crate::support::configure_with_snapshot(&app, adwaita_look(), initial, snapshot, {
            move |change| {
                if let PreferencesChange::SetLanguage(choice) = change {
                    stored.set(choice);
                }
                Ok(())
            }
        });
        app.activate_action("preferences", None);
        assert!(wait_until(|| app.windows().len() == 1));
        let opened = app.windows()[0].clone();
        // Only the height is the reader's: the width is fixed.
        set_content_size(&opened, WIDTH, 600);
        assert!(
            wait_until(|| content_size(&opened) == (WIDTH, 600)),
            "window content reaches requested size"
        );
        let size = content_size(&opened);
        let root = opened.clone().upcast::<gtk4::Widget>();
        let language = find_widget(&root, &|widget| {
            widget.widget_name() == ControlId::Language.id()
        })
        .expect("language selector exists");
        language.grab_focus();
        let position = tessera_i18n::shipped_locales()
            .iter()
            .position(|locale| *locale == "pt-BR")
            .expect("pt-BR is shipped")
            + 1;
        language.set_property("selected", u32::try_from(position).unwrap());
        assert!(wait_until(|| app
            .windows()
            .iter()
            .any(|window| window != &opened)));
        let rebuilt = app.windows()[0].clone();
        assert!(
            wait_until(|| content_size(&rebuilt) == size),
            "the rebuilt window keeps the content size {size:?}, has {:?}",
            content_size(&rebuilt)
        );
        let rebuilt_language = find_widget(&rebuilt.clone().upcast::<gtk4::Widget>(), &|widget| {
            widget.widget_name() == ControlId::Language.id()
        })
        .expect("language selector remains present");
        assert!(
            wait_until(|| {
                rebuilt_language.has_focus()
                    || gtk4::prelude::RootExt::focus(&rebuilt).is_some_and(|focus| {
                        focus == rebuilt_language || focus.is_ancestor(&rebuilt_language)
                    })
            }),
            "language row regains focus after rebuild"
        );
        for window in app.windows() {
            window.destroy();
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_window_is_a_gtk_application_window() {
    if !test_env::require_profile(
        "the_adwaita_window_is_a_gtk_application_window",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_adwaita_window_is_a_gtk_application_window") {
        return;
    }
    crate::support::synced(|| {
        let app = application("window-type");
        let window = open_preferences(&app, adwaita_look()).model(model()).open();
        assert!(window.is::<gtk4::ApplicationWindow>());
        assert_eq!(window.type_().name(), "AdwApplicationWindow");
        // The width is fixed; only the height may shrink.
        let chrome = chrome(&window);
        assert_eq!(window.width_request(), WIDTH + chrome);
        assert_eq!(
            window.height_request(),
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.min_height() as i32 + chrome
        );
        window.destroy();
    })
}

/// The description of the page rolls away with the page: it sits in the
/// one scroller of the section, and no page keeps a vertical scroller of its own.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_description_scrolls_with_the_page() {
    if !test_env::require_profile(
        "the_page_description_scrolls_with_the_page",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_page_description_scrolls_with_the_page") {
        return;
    }
    crate::support::synced(|| {
        let app = application("description-scrolls");
        let window = open_preferences(&app, adwaita_look()).model(model()).open();
        let root = window.clone().upcast::<gtk4::Widget>();
        // The description is the one the core declares at the head of the page shown.
        let model = model();
        let text = Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE).text(
            tessera_ui::preferences::sections::page_description_id(model.active_tab, &model),
        );
        let description = find_widget(&root, &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text() == text && label.is_mapped())
        })
        .expect("the page has its description");
        let stack = find_stack(&root).expect("the section stack");
        let scroller = stack
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("the pages are inside a scrolled window");
        assert!(
            description.is_ancestor(&scroller),
            "the description scrolls with the page, in the scroller of the pages"
        );
        // The scroller `AdwPreferencesPage` builds is the first one under it: the factory turns
        // its vertical policy off.
        let mut inner = Vec::new();
        support::walk(stack.upcast_ref(), &mut |page| {
            if page.type_().name() == "AdwPreferencesPage" {
                let own = find_widget(page, &|widget| widget.is::<gtk4::ScrolledWindow>())
                    .and_downcast::<gtk4::ScrolledWindow>()
                    .expect("a page has its scroller");
                inner.push(own.vscrollbar_policy());
            }
        });
        assert!(!inner.is_empty(), "the stack holds pages");
        assert!(
            inner
                .iter()
                .all(|policy| *policy == gtk4::PolicyType::Never),
            "a page scrolls only through the section scroller: {inner:?}"
        );
        window.destroy();
    })
}

/// The libadwaita window has no status bar with the autosave notice: the look has no
/// footer. The notice stays in the catalog for the other looks.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_window_has_no_autosave_footer() {
    if !test_env::require_profile(
        "the_adwaita_window_has_no_autosave_footer",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_adwaita_window_has_no_autosave_footer") {
        return;
    }
    crate::support::synced(|| {
        let app = application("no-footer");
        let window = open_preferences(&app, adwaita_look()).model(model()).open();
        let root = window.clone().upcast::<gtk4::Widget>();
        assert!(
            find_widget(&root, &|widget| widget.has_css_class("tessera-statusbar")).is_none(),
            "the window has no status bar"
        );
        let notice = tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE)
            .text("ui-footer-autosave-notice");
        let mut labels = Vec::new();
        support::collect_labels(&root, &mut labels);
        assert!(
            labels.iter().all(|label| label.text() != notice),
            "the autosave notice is not drawn"
        );
        window.destroy();
    })
}

/// The libadwaita header names the open section, so the page draws no big title of its own.
/// The level-1 heading stays in the tree for the reader, but the page does not show it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_page_draws_no_big_title() {
    if !test_env::require_profile("the_adwaita_page_draws_no_big_title", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("the_adwaita_page_draws_no_big_title") {
        return;
    }
    crate::support::synced(|| {
        let app = application("no-big-title");
        let window = open_preferences(&app, adwaita_look()).model(model()).open();
        let root = window.clone().upcast::<gtk4::Widget>();
        let title = find_widget(&root, &|widget| {
            widget.is::<gtk4::Label>()
                && widget.accessible_role() == gtk4::AccessibleRole::Heading
                && support::accessible_level_is(widget, 1)
        })
        .and_downcast::<gtk4::Label>()
        .expect("the page title is a level-1 heading for the reader");
        assert!(
            !title.is_visible(),
            "the page draws no big title of its own"
        );
        window.destroy();
    })
}

/// The description of the page is body text: the caption class of a
/// note would shrink it below the body size the core declares.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_description_is_body_text_not_caption() {
    if !test_env::require_profile(
        "the_page_description_is_body_text_not_caption",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_page_description_is_body_text_not_caption") {
        return;
    }
    crate::support::synced(|| {
        let app = application("description-body");
        let window = open_preferences(&app, adwaita_look()).model(model()).open();
        let root = window.clone().upcast::<gtk4::Widget>();
        let model = model();
        let text = Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE).text(
            tessera_ui::preferences::sections::page_description_id(model.active_tab, &model),
        );
        let description = find_widget(&root, &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text() == text && label.is_mapped())
        })
        .expect("the page has its description");
        assert!(
            description.has_css_class("body"),
            "the description is set in the body scale"
        );
        window.destroy();
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowForm {
    Expanded,
    Compact,
}

impl From<bool> for WindowForm {
    fn from(narrow: bool) -> Self {
        if narrow {
            Self::Compact
        } else {
            Self::Expanded
        }
    }
}

fn chrome_test_parts(size: (i32, i32), report_width: Rc<dyn Fn(u32) -> bool>) -> ChromeParts {
    let body = gtk4::Stack::new();
    body.set_widget_name("body");
    let navigation = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    navigation.set_widget_name("navigation");
    let list = gtk4::ListBox::new();
    navigation.append(&list);
    let label = |name: &str| {
        let l = gtk4::Label::new(Some(name));
        l.set_widget_name(name);
        l.upcast::<gtk4::Widget>()
    };
    ChromeParts {
        tiling: None,
        title: "Tessera Preferences".to_owned(),
        localizer: Rc::new(support::en_localizer()),
        size,
        modal: true,
        forward: true,
        navigation: navigation.upcast(),
        search: label("search"),
        section_header: label("header"),
        section_title: gtk4::Label::new(Some("Layouts")),
        body: body.upcast(),
        drawn: tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        report_width,
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn switching_the_injected_look_replaces_the_window_chrome_over_the_same_model() {
    if !test_env::require_profile(
        "switching_the_injected_look_replaces_the_window_chrome_over_the_same_model",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun(
        "switching_the_injected_look_replaces_the_window_chrome_over_the_same_model",
    ) {
        return;
    }
    crate::support::synced(|| {
        let shared_model = model();

        // 1. Build preferences from the same PreferencesModel: first GTK look, then Adwaita look.
        let gtk_app = application("look-switch-gtk");
        let gtk_look: Rc<dyn GtkLook> = Rc::new(PlainLook);
        let gtk_window = open_preferences(&gtk_app, Rc::clone(&gtk_look))
            .model(shared_model.clone())
            .open();

        let adw_app = application("look-switch-adw");
        let adw_look = adwaita_look();
        let adw_window = open_preferences(&adw_app, Rc::clone(&adw_look))
            .model(shared_model.clone())
            .open();

        // 2. Assert distinct concrete widget type names (GtkWindow / GtkApplicationWindow vs AdwPreferencesWindow / AdwApplicationWindow).
        assert_ne!(
            gtk_window.type_().name(),
            adw_window.type_().name(),
            "switching injected look must swap window chrome concrete type"
        );
        assert!(gtk_window.is::<gtk4::Window>());
        assert!(adw_window.is::<gtk4::Window>());
        assert_eq!(gtk_window.type_().name(), "GtkApplicationWindow");
        assert_eq!(adw_window.type_().name(), "AdwApplicationWindow");

        // 3. Assert both expose the same section count and titles, and neither exposes ui-style / look-selection control.
        let extract_sections = |window: &gtk4::ApplicationWindow| -> Vec<String> {
            let mut all_stacks = Vec::new();
            let mut queue = vec![window.clone().upcast::<gtk4::Widget>()];
            while let Some(w) = queue.pop() {
                if let Some(s) = w.downcast_ref::<gtk4::Stack>() {
                    all_stacks.push(s.clone());
                }
                let mut child = w.first_child();
                while let Some(c) = child {
                    queue.push(c.clone());
                    child = c.next_sibling();
                }
            }

            let stack = all_stacks
                .into_iter()
                .find(|s| s.pages().n_items() > 0)
                .expect("preferences window contains Stack body with pages");
            let pages = stack.pages();
            let mut titles = Vec::new();
            for i in 0..pages.n_items() {
                let item = pages.item(i).expect("stack page exists");
                let page = item.downcast::<gtk4::StackPage>().expect("is StackPage");
                if let Some(title) = page.title() {
                    titles.push(title.to_string());
                }
            }
            titles
        };

        let gtk_sections = extract_sections(&gtk_window);
        let adw_sections = extract_sections(&adw_window);
        assert_eq!(
            gtk_sections.len(),
            SectionId::all().len(),
            "model defines {} sections",
            SectionId::all().len()
        );
        assert_eq!(
            gtk_sections, adw_sections,
            "both chromes expose identical section titles over the same model"
        );

        for (name, window) in [("gtk", &gtk_window), ("adw", &adw_window)] {
            assert!(
                find_widget(window.upcast_ref(), &|w| {
                    w.widget_name() == ControlId::UiStyle.id()
                })
                .is_some(),
                "{name}: preferences window must expose the ui-style look selection control"
            );
            assert!(
                find_widget(window.upcast_ref(), &|w| w.widget_name()
                    == ControlId::Language.id())
                .is_some(),
                "{name}: preferences window preserves controls"
            );
        }

        gtk_window.destroy();
        adw_window.destroy();

        // 4. Assert both report the width of the window, and the form the core answers for it (Expanded at wide width, Compact at narrow width), through the report_width seam.
        for (name, look) in [("gtk", gtk_look), ("adwaita", adw_look)] {
            // The narrow width the core names -> Compact
            let narrow_app = application(&format!("look-seam-narrow-{name}"));
            let reported_narrow = Rc::new(RefCell::new(Vec::new()));
            let cb_narrow = {
                let reported = Rc::clone(&reported_narrow);
                Rc::new(move |width: u32| {
                    let narrow = WindowSpec::PREFERENCES.is_compact(width);
                    reported.borrow_mut().push(WindowForm::from(narrow));
                    narrow
                })
            };
            let parts_narrow = chrome_test_parts(
                (WindowSpec::PREFERENCES.narrow_width() as i32, 600),
                cb_narrow,
            );
            let win_narrow = look.chrome().build(&narrow_app, parts_narrow).window;
            assert!(
                wait_until(|| reported_narrow.borrow().last() == Some(&WindowForm::Compact)),
                "{name}: initial form must be Compact at narrow width, got {:?}",
                reported_narrow.borrow()
            );
            win_narrow.destroy();

            // The width the window opens with -> Expanded
            let wide_app = application(&format!("look-seam-wide-{name}"));
            let reported_wide = Rc::new(RefCell::new(Vec::new()));
            let cb_wide = {
                let reported = Rc::clone(&reported_wide);
                Rc::new(move |width: u32| {
                    let narrow = WindowSpec::PREFERENCES.is_compact(width);
                    reported.borrow_mut().push(WindowForm::from(narrow));
                    narrow
                })
            };
            let parts_wide = chrome_test_parts((WIDTH, 760), cb_wide);
            let win_wide = look.chrome().build(&wide_app, parts_wide).window;
            win_wide.set_size_request(WIDTH, 200);
            assert!(
                wait_until(|| reported_wide.borrow().last() == Some(&WindowForm::Expanded)),
                "{name}: initial form must settle to Expanded at wide width, got {:?}",
                reported_wide.borrow()
            );
            win_wide.destroy();
        }
    })
}

/// What the reader sees of an opened preferences window and keeps across a
/// look switch at the next start: window title, icon, default size, the
/// section on screen and the header that names it.
#[derive(Debug, PartialEq, Eq)]
struct WindowIdentity {
    title: Option<String>,
    icon: Option<String>,
    content_size: (i32, i32),
    visible_section: Option<String>,
    header_title: String,
}

fn window_identity(window: &gtk4::ApplicationWindow) -> WindowIdentity {
    let root = window.clone().upcast::<gtk4::Widget>();
    // The page title is the page's level-1 heading; the sidebar's group headers are
    // headings too, of a lower level, and come first in tree order.
    let header = find_widget(&root, &|widget| {
        widget.is::<gtk4::Label>()
            && widget.accessible_role() == gtk4::AccessibleRole::Heading
            && support::accessible_level_is(widget, 1)
    })
    .and_downcast::<gtk4::Label>()
    .expect("the content header names the section");
    WindowIdentity {
        title: window.title().map(|title| title.to_string()),
        icon: window.icon_name().map(|icon| icon.to_string()),
        content_size: {
            // The window is not mapped yet: its content is its default size inside the chrome.
            let chrome = crate::chrome(window);
            let (width, height) = window.default_size();
            (width - chrome, height - chrome)
        },
        visible_section: support::find_stack(&root)
            .expect("preferences window holds the section stack")
            .visible_child_name()
            .map(|name| name.to_string()),
        header_title: header.text().to_string(),
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_look_switch_keeps_section_title_icon_and_size_over_the_same_model() {
    if !test_env::require_profile(
        "the_look_switch_keeps_section_title_icon_and_size_over_the_same_model",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun(
        "the_look_switch_keeps_section_title_icon_and_size_over_the_same_model",
    ) {
        return;
    }
    crate::support::synced(|| {
        // The model carries a section other than the default one, so a window
        // that ignored it would show General instead.
        let mut shared_model = model();
        shared_model.active_tab = PreferenceTab::Layouts;
        let layouts_slug = SECTIONS
            .iter()
            .find(|section| section.id == PreferenceTab::Layouts)
            .expect("Layouts is a section")
            .slug;

        // The look switch takes effect at the next start: the first run opens
        // with the GTK look and is gone before the second run opens with libadwaita.
        let gtk_app = application("identity-gtk");
        let gtk_window = open_preferences(&gtk_app, Rc::new(PlainLook))
            .model(shared_model.clone())
            .open();
        let before = window_identity(&gtk_window);
        gtk_window.destroy();

        let adw_app = application("identity-adw");
        let adw_window = open_preferences(&adw_app, adwaita_look())
            .model(shared_model.clone())
            .open();
        let after = window_identity(&adw_window);
        adw_window.destroy();

        assert_eq!(
            before.visible_section.as_deref(),
            Some(layouts_slug),
            "the GTK look opens the section the model names"
        );
        assert_eq!(
            before.icon.as_deref(),
            Some(tessera_ui::WINDOW_ICON_NAME),
            "the window carries the application icon"
        );
        assert_eq!(
            before.content_size.0, WIDTH,
            "the GTK look opens at the width of the spec, as its content"
        );
        assert_eq!(
            before, after,
            "section, header, title, icon and default size survive the look switch"
        );
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn adwaita_preferences_operate_and_change_language_without_autostart_while_preserving_selection_and_size()
 {
    if !test_env::require_profile(
        "adwaita_preferences_operate_and_change_language_without_autostart_while_preserving_selection_and_size",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun(
        "adwaita_preferences_operate_and_change_language_without_autostart_while_preserving_selection_and_size",
    ) {
        return;
    }
    crate::support::synced(|| {
        let english = support::en_localizer();
        let portuguese = Localizer::with_locale("pt-BR");

        let app = application("adw-no-autostart-lang-switch");
        let look = adwaita_look();
        let stored: Rc<Cell<Option<&'static str>>> = Rc::new(Cell::new(Some("en")));
        let reported_changes: Rc<RefCell<Vec<PreferencesChange>>> =
            Rc::new(RefCell::new(Vec::new()));

        // The smart margins row waits for the margins switch, and the core leaves a disabled row
        // alone: the page opens with the margins on.
        let config = Settings {
            window_margins: true,
            ..Settings::default()
        };
        let snapshot_config = config.clone();
        let snapshot_stored = Rc::clone(&stored);
        let snapshot = {
            let config = snapshot_config.clone();
            let stored = Rc::clone(&snapshot_stored);
            move || {
                let lang = stored.get().unwrap_or("en");
                let mut model =
                    PreferencesModel::from_config(config.clone(), &Localizer::with_locale(lang));
                model.general.language = stored.get();
                model.general.decorations_support = DecorationsSupport::Unsupported;
                // The session cannot back autostart in this run, so the tree leaves its row
                // out (`GeneralPaneModel::unavailable`) instead of showing it disabled.
                model.general.unavailable.insert(
                    ControlId::Autostart.id().to_owned(),
                    "unsupported".to_owned(),
                );
                model.active_tab = tessera_ui::SectionId::Application;
                model
            }
        };

        crate::support::configure_with_snapshot(
            &app,
            Rc::clone(&look),
            snapshot(),
            snapshot.clone(),
            {
                let stored = Rc::clone(&stored);
                let reported = Rc::clone(&reported_changes);
                move |change| {
                    reported.borrow_mut().push(change.clone());
                    if let PreferencesChange::SetLanguage(choice) = change {
                        stored.set(choice);
                    }
                    Ok(())
                }
            },
        );

        app.activate_action("preferences", None);
        assert!(wait_until(|| app.windows().len() == 1));
        let opened = app.windows()[0]
            .clone()
            .downcast::<gtk4::ApplicationWindow>()
            .expect("preferences window is an ApplicationWindow");

        // 1. Builds cleanly under AdwLook in English.
        assert_eq!(opened.type_().name(), "AdwApplicationWindow");
        assert_eq!(
            opened.title().as_deref(),
            Some(english.text("ui-preferences-title").as_str()),
            "AdwPreferencesWindow opens with localized English title"
        );

        let root = opened.clone().upcast::<gtk4::Widget>();

        // 2. Operates without autostart/tray background services: the session cannot back the
        // switch, so the tree leaves its row out (the real anchor is `application.autostart`).
        assert!(
            find_widget(&root, &|widget| widget.widget_name()
                == ControlId::Autostart.id())
            .is_none(),
            "no autostart switch exists in preferences (operates cleanly without autostart/tray)"
        );

        // 3. A capability the adapter lacks leaves its whole section out: no note, no heading.
        assert!(
            tessera_ui_gtk_toolkit::preferences::show_section(
                &opened,
                tessera_ui::SectionId::Spacing
            ),
            "spacing section is shown"
        );
        support::settle();
        assert!(
            find_widget(&root, &|widget| {
                widget.widget_name() == "spacing.window-decorations-unsupported"
            })
            .is_none(),
            "no explanation note for the omitted title-bars section"
        );
        let mut en_texts = Vec::new();
        texts_under(&root, &mut en_texts);
        assert!(
            !en_texts.contains(&english.text("ui-section-spacing-title-bars")),
            "the title-bars heading is not shown"
        );

        // 4. Still dispatches changes on other controls (e.g. smart-margins).
        let margins_switch = find_widget(&root, &|widget| {
            widget.widget_name() == ControlId::SmartMargins.id()
        })
        .expect("smart margins switch exists");
        margins_switch.set_property("active", true);
        assert!(
            wait_until(|| {
                reported_changes
                    .borrow()
                    .contains(&PreferencesChange::SetSmartWindowMargins(true))
            }),
            "smart margins change is dispatched"
        );
        assert!(
            tessera_ui_gtk_toolkit::preferences::show_section(
                &opened,
                tessera_ui::SectionId::Application
            ),
            "application section is restored"
        );
        support::settle();

        // 5. Set custom window size and check active section selection before rebuild.
        let target_size = (WIDTH, 620);
        set_content_size(&opened, target_size.0, target_size.1);
        assert!(
            wait_until(|| content_size(&opened) == target_size),
            "window content reaches requested size"
        );
        let stack = find_stack(&root).expect("preferences section stack exists");
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some("application"),
            "initial active section is Application"
        );

        // 6. Switch language en -> pt-BR.
        let language = find_widget(&root, &|widget| {
            widget.widget_name() == ControlId::Language.id()
        })
        .expect("language selector exists");
        language.grab_focus();
        let pt_position = tessera_i18n::shipped_locales()
            .iter()
            .position(|locale| *locale == "pt-BR")
            .expect("pt-BR is shipped")
            + 1;
        language.set_property("selected", u32::try_from(pt_position).unwrap());
        assert!(wait_until(|| app
            .windows()
            .iter()
            .any(|window| window != &opened)));
        let pt_window = app.windows()[0]
            .clone()
            .downcast::<gtk4::ApplicationWindow>()
            .expect("rebuilt window is ApplicationWindow");
        assert_ne!(pt_window, opened, "window rebuilt on language switch");

        // 7. Verify rebuilt window in pt-BR:
        assert!(
            wait_until(|| content_size(&pt_window) == target_size),
            "window size preserved across en -> pt-BR: {:?}",
            content_size(&pt_window)
        );
        let pt_root = pt_window.clone().upcast::<gtk4::Widget>();
        let pt_stack = find_stack(&pt_root).expect("rebuilt section stack exists");
        assert_eq!(
            pt_stack.visible_child_name().as_deref(),
            Some("application"),
            "active section selection preserved on en -> pt-BR"
        );
        assert_eq!(
            pt_window.title().as_deref(),
            Some(portuguese.text("ui-preferences-title").as_str()),
            "rebuilt window title is in Portuguese"
        );
        let pt_language = find_widget(&pt_root, &|widget| {
            widget.widget_name() == ControlId::Language.id()
        })
        .expect("language selector exists on rebuilt window");
        assert!(
            wait_until(|| {
                pt_language.has_focus()
                    || gtk4::prelude::RootExt::focus(&pt_window).is_some_and(|focus| {
                        focus == pt_language || focus.is_ancestor(&pt_language)
                    })
            }),
            "language selector regains focus after rebuild in pt-BR"
        );
        assert!(
            tessera_ui_gtk_toolkit::preferences::show_section(
                &pt_window,
                tessera_ui::SectionId::Spacing
            ),
            "spacing section is shown in pt-BR"
        );
        support::settle();
        let mut pt_texts = Vec::new();
        texts_under(&pt_root, &mut pt_texts);
        assert!(
            !pt_texts.contains(&portuguese.text("ui-section-spacing-title-bars")),
            "the title-bars heading stays omitted in the pt-BR window"
        );
        assert!(
            tessera_ui_gtk_toolkit::preferences::show_section(
                &pt_window,
                tessera_ui::SectionId::Application
            ),
            "application section is restored in pt-BR"
        );
        support::settle();

        // 8. Switch language back pt-BR -> en.
        let en_position = tessera_i18n::shipped_locales()
            .iter()
            .position(|locale| *locale == "en")
            .expect("en is shipped")
            + 1;
        pt_language.set_property("selected", u32::try_from(en_position).unwrap());
        assert!(wait_until(|| app
            .windows()
            .iter()
            .any(|window| window != &pt_window)));
        let en_window = app.windows()[0]
            .clone()
            .downcast::<gtk4::ApplicationWindow>()
            .expect("restored window is ApplicationWindow");
        assert_ne!(en_window, pt_window, "window rebuilt on switch back to en");
        assert!(
            wait_until(|| content_size(&en_window) == target_size),
            "window size preserved across pt-BR -> en: {:?}",
            content_size(&en_window)
        );
        let en_root = en_window.clone().upcast::<gtk4::Widget>();
        let en_stack = find_stack(&en_root).expect("restored section stack exists");
        assert_eq!(
            en_stack.visible_child_name().as_deref(),
            Some("application"),
            "active section selection preserved on pt-BR -> en"
        );
        assert_eq!(
            en_window.title().as_deref(),
            Some(english.text("ui-preferences-title").as_str()),
            "restored window title is English"
        );

        // Cleanup
        for window in app.windows() {
            window.destroy();
        }
    })
}
