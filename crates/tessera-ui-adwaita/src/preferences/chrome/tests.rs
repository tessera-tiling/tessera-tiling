// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;

use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::preferences::{ChromeParts, GtkLook, hold_width};

use crate::AdwLook;

/// The window's fixed opening size.
const OPENING: (i32, i32) = (
    WindowSpec::PREFERENCES.width() as i32,
    WindowSpec::PREFERENCES.height() as i32,
);

/// Holds the window at the Preferences width, wider than the compact breakpoint: the wide
/// form, whatever the width a narrow request held before. `hold_width` is the one setter: it
/// reapplies the held width on each surface layout, so a bare size request would be undone.
fn widen(window: &gtk4::ApplicationWindow) {
    hold_width(window, WindowSpec::PREFERENCES.width() as i32);
}

/// The libadwaita look, initialized for the GTK display of the test, or
/// `None` when the suite runs without it (`widget_suite_look`).
fn look() -> Option<AdwLook> {
    gtk4::init().expect("GTK display is available");
    let look = crate::test_support::widget_suite_look_or_unrun("chrome tests")?;
    look.adw().init().expect("libadwaita initializes");
    Some(look)
}

fn application(id: &str) -> gtk4::Application {
    let app = gtk4::Application::builder()
        .application_id(format!("app.tesseratiling.test.adwaita_chrome.{id}"))
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");
    app
}

fn named(text: &str) -> gtk4::Widget {
    let label = gtk4::Label::new(Some(text));
    label.set_widget_name(text);
    label.upcast()
}

/// The organization switch of the header, off, that nothing follows.
fn tiling() -> tessera_ui_gtk_toolkit::preferences::TilingState {
    tessera_ui_gtk_toolkit::preferences::TilingState {
        pause_reason: None,
        waiting_for_answer: Rc::new(|| false),
        integration_reason: Rc::new(|| None),
        enabled: false,
        toggle: Rc::new(|_| {}),
        follow: Rc::new(|_| {}),
        narrow: Rc::new(|_| {}),
    }
}

/// Whether a window `width` px wide is in the compact form, as the core answers it.
fn is_compact(width: u32) -> bool {
    WindowSpec::PREFERENCES.is_compact(width)
}

/// Whether the last width reported is a compact one.
fn last_is_compact(reported: &Rc<RefCell<Vec<u32>>>) -> bool {
    reported
        .borrow()
        .last()
        .is_some_and(|width| is_compact(*width))
}

/// The parts of a window `size` wide, each named after its role; the
/// widths the chrome reports land in `reported`.
fn parts(size: (i32, i32), reported: &Rc<RefCell<Vec<u32>>>) -> ChromeParts {
    let body = gtk4::Stack::new();
    body.set_widget_name("body");
    let navigation = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    navigation.set_widget_name("navigation");
    let list = gtk4::ListBox::new();
    let sections = [
        ("Application", "application"),
        ("Layouts", "layouts"),
        ("Shortcuts", "shortcuts"),
        ("Rules", "rules"),
        ("Mouse", "mouse"),
        ("Diagnostics", "debug"),
    ];
    for (title, slug) in sections {
        let page = gtk4::Label::new(Some(slug));
        body.add_named(&page, Some(slug));
        // Like the navigation: an activatable row holding a label, named after its `SectionId`.
        let row = gtk4::ListBoxRow::builder()
            .child(&gtk4::Label::new(Some(title)))
            .name(slug)
            .activatable(true)
            .focusable(true)
            .build();
        let body = body.clone();
        row.connect_activate(move |_| body.set_visible_child_name(slug));
        list.append(&row);
    }
    navigation.append(&list);
    ChromeParts {
        tiling: None,
        title: "Tessera Preferences".to_owned(),
        localizer: Rc::new(tessera_i18n::Localizer::with_locale("en")),
        size,
        modal: false,
        forward: true,
        navigation: navigation.upcast(),
        search: named("search"),
        section_header: named("header"),
        section_title: gtk4::Label::new(Some("Layouts")),
        body: body.upcast(),
        drawn: tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        report_width: {
            let reported = Rc::clone(reported);
            Rc::new(move |width| {
                reported.borrow_mut().push(width);
                is_compact(width)
            })
        },
    }
}

fn is(object: &impl IsA<glib::Object>, name: &str) -> bool {
    glib::Type::from_name(name).is_some_and(|type_| object.as_ref().type_().is_a(type_))
}

fn find(widget: &gtk4::Widget, found: &impl Fn(&gtk4::Widget) -> bool) -> Option<gtk4::Widget> {
    if found(widget) {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(hit) = find(&current, found) {
            return Some(hit);
        }
        child = current.next_sibling();
    }
    None
}

fn within(ancestor: &gtk4::Widget, name: &str) -> bool {
    find(ancestor, &|widget| widget.widget_name() == name).is_some()
}

/// What the minimum size of `window` holds around its content: without a compositor the
/// resize-handle margin is inside the surface; with one the shadow lies outside.
fn chrome(window: &gtk4::ApplicationWindow) -> i32 {
    if gtk4::prelude::WidgetExt::display(window).is_composited() {
        0
    } else {
        2 * window.surface_transform().0 as i32
    }
}

/// Runs the main loop until `done` holds, for at most five seconds.
fn wait_until(done: impl Fn() -> bool) -> bool {
    let context = glib::MainContext::default();
    let timed_out = Rc::new(Cell::new(false));
    let flag = Rc::clone(&timed_out);
    let timer = glib::timeout_add_local_once(Duration::from_secs(5), move || {
        flag.set(true);
    });
    while !done() && !timed_out.get() {
        context.iteration(true);
    }
    if !timed_out.get() {
        timer.remove();
    }
    done()
}

/// The libadwaita look frames the window with libadwaita: a split view whose sidebar and
/// content each have a toolbar view with a header bar, and the search bar above the
/// navigation in the sidebar.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_window_is_framed_with_libadwaita() {
    if !crate::test_env::require_profile(
        "the_adwaita_window_is_framed_with_libadwaita",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("framed");
        let reported = Rc::default();
        let window = look.chrome().build(&app, parts(OPENING, &reported)).window;

        assert!(is(&window, "AdwApplicationWindow"));
        assert_eq!(window.title().as_deref(), Some("Tessera Preferences"));
        // The width is fixed and the height may shrink to the minimum, each with the margin
        // GTK keeps inside the surface without a compositor.
        let chrome = chrome(&window);
        assert_eq!(window.width_request(), OPENING.0 + chrome);
        assert_eq!(
            window.height_request(),
            WindowSpec::PREFERENCES.min_height() as i32 + chrome
        );
        let content = window
            .property::<Option<gtk4::Widget>>("content")
            .expect("the window has content");
        assert!(is(&content, "AdwToastOverlay"));

        let split = find(&content, &|widget| is(widget, "AdwOverlaySplitView"))
            .expect("the sections sit in a split view");
        let sidebar = split
            .property::<Option<gtk4::Widget>>("sidebar")
            .expect("the split view has a sidebar");
        let section = split
            .property::<Option<gtk4::Widget>>("content")
            .expect("the split view has content");
        // Each side has its own toolbar view and header bar, and the desktop draws the
        // window icon: neither bar paints a copy.
        for (side, bar) in [(&sidebar, "sidebar-header"), (&section, "content-header")] {
            assert!(is(side, "AdwToolbarView"));
            let header = find(side, &|widget| widget.widget_name() == bar)
                .unwrap_or_else(|| panic!("the toolbar view has the {bar} bar"));
            assert!(is(&header, "AdwHeaderBar"));
            assert!(
                find(&header, &|widget| widget
                    .downcast_ref::<gtk4::Image>()
                    .is_some_and(|image| image.paintable().is_some()))
                .is_none(),
                "the {bar} paints no copy of the window icon"
            );
        }

        assert!(within(&sidebar, "navigation"));
        assert!(within(&section, "header") && within(&section, "body"));
        // The search field is the top of the sidebar, above the navigation.
        assert!(
            within(&sidebar, "search") && !within(&section, "search"),
            "the search field is in the sidebar and not in the section"
        );
        let search = find(&sidebar, &|widget| widget.widget_name() == "search")
            .expect("the sidebar has the search field");
        let column = search.parent().expect("the search field has a column");
        assert!(
            column.first_child().as_ref() == Some(&search)
                && column
                    .last_child()
                    .is_some_and(|last| within(&last, "navigation")),
            "the search field sits above the navigation in the sidebar"
        );
        window.destroy();
    })
}

/// Two title bars: the sidebar's is titled with the product and carries
/// no window button at its end, the content's names the open section (following it), holds
/// the organization switch and carries no window button at its start.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_side_bar_is_titled_tessera_and_the_content_bar_follows_the_section() {
    if !crate::test_env::require_profile(
        "the_side_bar_is_titled_tessera_and_the_content_bar_follows_the_section",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("two-bars");
        let reported = Rc::default();
        let mut chrome_parts = parts(OPENING, &reported);
        chrome_parts.tiling = Some(tiling());
        let section_title = chrome_parts.section_title.clone();
        let window = look.chrome().build(&app, chrome_parts).window;
        let root = window.clone().upcast::<gtk4::Widget>();

        let side_bar = find(&root, &|widget| widget.widget_name() == "sidebar-header")
            .expect("the sidebar has a header bar");
        let content_bar = find(&root, &|widget| widget.widget_name() == "content-header")
            .expect("the content has a header bar");
        assert!(
            !within(&side_bar, "section-title") && !within(&content_bar, "brand-title"),
            "each bar holds its own title"
        );
        let title_of = |bar: &gtk4::Widget| {
            find(bar, &|widget| is(widget, "AdwWindowTitle"))
                .expect("the bar has a window title")
                .property::<String>("title")
        };
        assert_eq!(
            title_of(&side_bar),
            "Tessera",
            "the sidebar is titled Tessera"
        );
        assert_eq!(
            title_of(&content_bar),
            "Layouts",
            "the content names the section"
        );
        let heading = &find(&content_bar, &|widget| is(widget, "AdwWindowTitle")).expect("title");
        assert_eq!(heading.accessible_role(), gtk4::AccessibleRole::Heading);
        assert!(gtk4::test_accessible_has_property(
            heading,
            gtk4::AccessibleProperty::Level
        ));
        section_title.set_label("Rules");
        assert_eq!(
            title_of(&content_bar),
            "Rules",
            "the content bar follows the section"
        );
        assert_eq!(title_of(&side_bar), "Tessera", "the sidebar bar stays");

        assert!(
            within(&content_bar, "application.tiling") && !within(&side_bar, "application.tiling"),
            "the organization switch is on the content's bar"
        );
        // The window buttons are at the far end of the window, on the content's bar.
        assert!(!side_bar.property::<bool>("show-end-title-buttons"));
        assert!(!content_bar.property::<bool>("show-start-title-buttons"));
        assert!(content_bar.property::<bool>("show-end-title-buttons"));
        window.destroy();
    })
}

/// The window reports its width at once and again when its layout changes, and the form the
/// core answers for it is the one the width gives, both ways.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_window_reports_its_width_through_report_width() {
    if !crate::test_env::require_profile(
        "the_adwaita_window_reports_its_width_through_report_width",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("narrow");

        let reported = Rc::new(RefCell::new(Vec::new()));
        // Modal before the first map: a tiling session decides at map
        // time, and the breakpoint must read the width this test asked.
        let mut window_parts = parts((400, 600), &reported);
        window_parts.modal = true;
        let window = look.chrome().build(&app, window_parts).window;
        assert!(
            wait_until(|| last_is_compact(&reported)),
            "a 400 px window reports a compact width: {:?}",
            reported.borrow()
        );
        widen(&window);
        assert!(
            wait_until(|| !last_is_compact(&reported)),
            "the widened window reports a wide width: {:?}",
            reported.borrow()
        );
        window.destroy();

        let reported = Rc::new(RefCell::new(Vec::new()));
        let mut window_parts = parts(OPENING, &reported);
        window_parts.modal = true;
        let window = look.chrome().build(&app, window_parts).window;
        // The test screen may be narrower than the default size; a
        // minimum set before the first frame opens the window wide.
        widen(&window);
        assert!(
            wait_until(|| !last_is_compact(&reported)),
            "a window that opens wide reports a wide width: {:?}",
            reported.borrow()
        );
        window.destroy();
    })
}

/// Crossing only the core's tight width (`WindowSpec::tight_width`) swaps "narrow" for "tight"
/// (libadwaita unapplies the old breakpoint first): the window is narrow throughout, so no width
/// reported is a wide one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn crossing_only_the_tight_breakpoint_does_not_report_a_change() {
    if !crate::test_env::require_profile(
        "crossing_only_the_tight_breakpoint_does_not_report_a_change",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("tight");
        let reported = Rc::new(RefCell::new(Vec::new()));
        let mut window_parts = parts((600, 600), &reported);
        window_parts.modal = true;
        let window = look.chrome().build(&app, window_parts).window;
        assert!(
            wait_until(|| last_is_compact(&reported)),
            "a 600 px window reports a compact width: {:?}",
            reported.borrow()
        );
        let reported_before = reported.borrow().len();
        hold_width(&window, 400);
        assert!(
            wait_until(|| {
                window.width() <= WindowSpec::PREFERENCES.tight_width() as i32
                    && reported.borrow().len() > reported_before
            }),
            "the window crosses the tight width and reports it: {:?}, width {}, default width {}, state {:?}",
            reported.borrow(),
            window.width(),
            window.default_width(),
            window
                .surface()
                .and_downcast::<gtk4::gdk::Toplevel>()
                .map(|toplevel| toplevel.state())
        );
        tessera_ui_linux_test_support::gtk::pump_frames(&window, 6);
        assert!(
            reported.borrow().iter().all(|width| is_compact(*width)),
            "narrow to tight is one narrow form: {:?}",
            reported.borrow()
        );
        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_narrow_window_swaps_the_sidebar_for_the_compact_selector() {
    if !crate::test_env::require_profile(
        "a_narrow_window_swaps_the_sidebar_for_the_compact_selector",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("compact");
        let mut window_parts = parts((400, 600), &Rc::default());
        window_parts.modal = true;
        let window = look.chrome().build(&app, window_parts).window;
        let selector = find(&window.clone().upcast(), &|widget| {
            widget.downcast_ref::<gtk4::DropDown>().is_some()
        })
        .expect("the compact selector exists");
        let split = find(&window.clone().upcast(), &|widget| {
            is(widget, "AdwOverlaySplitView")
        })
        .expect("the sidebar is in an overlay split view");
        assert!(
            wait_until(|| {
                selector.is_mapped()
                    && split.property::<bool>("collapsed")
                    && !split.property::<bool>("show-sidebar")
            }),
            "400 px window hides sidebar and shows compact selector"
        );
        window.destroy();
    })
}

/// The window opens with the focus in the sidebar, as the preferences window leaves it right
/// after `build`; once the layout collapses the sidebar the focus is on the compact selector,
/// and it is back on the section list when the window widens.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_focus_follows_the_sidebar_to_the_compact_selector_and_back() {
    if !crate::test_env::require_profile(
        "the_focus_follows_the_sidebar_to_the_compact_selector_and_back",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("focus-handover");
        let mut window_parts = parts((400, 600), &Rc::default());
        window_parts.modal = true;
        let window = look.chrome().build(&app, window_parts).window;
        let root: gtk4::Widget = window.clone().upcast();
        let navigation = find(&root, &|widget| widget.widget_name() == "navigation")
            .expect("the navigation exists");
        let selector = find(&root, &|widget| {
            widget.downcast_ref::<gtk4::DropDown>().is_some()
        })
        .expect("the compact selector exists");
        let focus_in = |ancestor: &gtk4::Widget| {
            gtk4::prelude::RootExt::focus(&window)
                .is_some_and(|focus| focus == *ancestor || focus.is_ancestor(ancestor))
        };
        tessera_ui_gtk_toolkit::preferences::focus_section_row(&navigation);
        assert!(
            focus_in(&navigation),
            "the test starts with the focus on a sidebar row"
        );
        assert!(
            wait_until(|| selector.is_mapped() && focus_in(&selector)),
            "a window opened narrow ends with the focus on the compact selector"
        );
        widen(&window);
        assert!(
            wait_until(|| focus_in(&navigation)),
            "the widened window puts the focus back on the section list"
        );
        hold_width(&window, 400);
        assert!(
            wait_until(|| selector.is_mapped() && focus_in(&selector)),
            "narrowing again hands the focus to the selector"
        );
        window.destroy();
    })
}

/// X11 keysym of Return, which opens the dropdown's popup.
#[cfg(target_os = "linux")]
const KEY_RETURN: u32 = 0xff0d;
/// X11 keysym of the Down arrow key.
#[cfg(target_os = "linux")]
const KEY_DOWN: u32 = 0xff54;

/// Presses and releases the key that carries `keysym` on the X11 server `display` names.
#[cfg(target_os = "linux")]
fn press_keysym(display: &str, keysym: u32) -> Result<(), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};
    use x11rb::protocol::xtest::ConnectionExt as _;

    let (connection, screen_number) =
        x11rb::connect(Some(display)).map_err(|error| format!("connect: {error}"))?;
    let root = connection.setup().roots[screen_number].root;
    let min_keycode = connection.setup().min_keycode;
    let count = connection.setup().max_keycode - min_keycode + 1;
    let mapping = connection
        .get_keyboard_mapping(min_keycode, count)
        .map_err(|error| format!("get_keyboard_mapping: {error}"))?
        .reply()
        .map_err(|error| format!("get_keyboard_mapping reply: {error}"))?;
    let per = usize::from(mapping.keysyms_per_keycode);
    let keycode = (per > 0)
        .then(|| {
            mapping
                .keysyms
                .chunks_exact(per)
                .enumerate()
                .find_map(|(offset, syms)| {
                    syms.contains(&keysym)
                        .then(|| min_keycode.saturating_add(offset as u8))
                })
        })
        .flatten()
        .ok_or_else(|| format!("keysym {keysym:#x} missing from server keymap"))?;
    for (op, kind) in [
        ("XTEST key press", xproto::KEY_PRESS_EVENT),
        ("XTEST key release", xproto::KEY_RELEASE_EVENT),
    ] {
        connection
            .xtest_fake_input(kind, keycode, 0, root, 0, 0, 0)
            .map_err(|error| format!("{op}: {error}"))?
            .check()
            .map_err(|error| format!("{op}: {error}"))?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_compact_selector_opens_the_section_after_xtest_down_key() {
    if !crate::test_env::require_profile(
        "the_compact_selector_opens_the_section_after_xtest_down_key",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("compact-xtest-keyboard");
        let mut window_parts = parts((400, 600), &Rc::default());
        window_parts.modal = true;
        let window = look.chrome().build(&app, window_parts).window;
        let selector = find(&window.clone().upcast(), &|widget| {
            widget.downcast_ref::<gtk4::DropDown>().is_some()
        })
        .expect("the compact selector exists")
        .downcast::<gtk4::DropDown>()
        .unwrap();
        let body = find(&window.clone().upcast(), &|widget| {
            widget.widget_name() == "body"
        })
        .expect("the section stack exists")
        .downcast::<gtk4::Stack>()
        .unwrap();

        window.present();
        selector.grab_focus();
        assert!(
            wait_until(|| {
                window.is_active()
                    // The breakpoint shows the compact form after the first allocation; a key
                    // that arrives before stops at its hidden band.
                    && selector.is_mapped()
                    && gtk4::prelude::RootExt::focus(&window).is_some_and(|focus| {
                        // grab_focus() lands on the dropdown's internal
                        // button: a descendant, never the dropdown itself.
                        focus == selector.clone().upcast::<gtk4::Widget>()
                            || focus.is_ancestor(&selector)
                    })
            }),
            "the mapped window shows the compact selector and has real keyboard focus inside it"
        );
        assert_eq!(selector.selected(), 0, "selector starts on Application");
        assert_eq!(
            body.visible_child_name().as_deref(),
            Some("application"),
            "selector initially shows Application"
        );

        let display = gtk4::gdk::Display::default().expect("GTK has a default display");
        assert!(
            display.backend().is_x11(),
            "XTEST test requires GTK's X11 backend; run under Xvfb"
        );
        // GtkDropDown ignores a bare arrow: Return opens its popup, Down
        // moves the highlight inside it, Return commits the highlighted row.
        for (keysym, what) in [
            (KEY_RETURN, "Return"),
            (KEY_DOWN, "Down"),
            (KEY_RETURN, "Return"),
        ] {
            press_keysym(display.name().as_str(), keysym)
                .unwrap_or_else(|error| panic!("XTEST {what} key: {error}"));
        }
        assert!(
            wait_until(|| {
                selector.selected() == 1 && body.visible_child_name().as_deref() == Some("layouts")
            }),
            "XTEST Return/Down/Return selects Layouts and opens its page; \
                 selected={} page={:?}",
            selector.selected(),
            body.visible_child_name(),
        );
        window.destroy();
    })
}

/// Keyboard delivery alone walks the compact selector to a section:
/// Return opens the popup, each Down moves the highlight one row, and
/// Return commits the highlighted row.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_compact_selector_opens_the_section_by_keyboard() {
    if !crate::test_env::require_profile(
        "the_compact_selector_opens_the_section_by_keyboard",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("compact-keyboard-section");
        let mut window_parts = parts((400, 600), &Rc::default());
        window_parts.modal = true;
        let window = look.chrome().build(&app, window_parts).window;
        let selector = find(&window.clone().upcast(), &|widget| {
            widget.downcast_ref::<gtk4::DropDown>().is_some()
        })
        .expect("the compact selector exists")
        .downcast::<gtk4::DropDown>()
        .unwrap();
        let body = find(&window.clone().upcast(), &|widget| {
            widget.widget_name() == "body"
        })
        .expect("the section stack exists")
        .downcast::<gtk4::Stack>()
        .unwrap();

        window.present();
        selector.grab_focus();
        assert!(
            wait_until(|| {
                window.is_active()
                    // The breakpoint shows the compact form after the first allocation; a key
                    // that arrives before stops at its hidden band.
                    && selector.is_mapped()
                    && gtk4::prelude::RootExt::focus(&window).is_some_and(|focus| {
                        // grab_focus() lands on the dropdown's internal
                        // button: a descendant, never the dropdown itself.
                        focus == selector.clone().upcast::<gtk4::Widget>()
                            || focus.is_ancestor(&selector)
                    })
            }),
            "the mapped window shows the compact selector and has real keyboard focus inside it"
        );
        assert_eq!(selector.selected(), 0, "selector starts on Application");
        assert_eq!(
            body.visible_child_name().as_deref(),
            Some("application"),
            "selector initially shows Application"
        );

        let display = gtk4::gdk::Display::default().expect("GTK has a default display");
        assert!(
            display.backend().is_x11(),
            "XTEST test requires GTK's X11 backend; run under Xvfb"
        );
        // Two Downs reach Shortcuts (row 2), past the row the xtest
        // down-key test commits, so the keyboard walk itself is proven.
        for (keysym, what) in [
            (KEY_RETURN, "Return"),
            (KEY_DOWN, "Down"),
            (KEY_DOWN, "Down"),
            (KEY_RETURN, "Return"),
        ] {
            press_keysym(display.name().as_str(), keysym)
                .unwrap_or_else(|error| panic!("XTEST {what} key: {error}"));
        }
        assert!(
            wait_until(|| {
                selector.selected() == 2
                    && body.visible_child_name().as_deref() == Some("shortcuts")
            }),
            "the keyboard opens the highlighted section; \
                 selected={} page={:?}",
            selector.selected(),
            body.visible_child_name(),
        );
        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_compact_selector_opens_the_section_when_selected() {
    if !crate::test_env::require_profile(
        "the_compact_selector_opens_the_section_when_selected",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("compact-keyboard");
        let window = look
            .chrome()
            .build(&app, parts((400, 600), &Rc::default()))
            .window;
        let selector = find(&window.clone().upcast(), &|widget| {
            widget.downcast_ref::<gtk4::DropDown>().is_some()
        })
        .expect("the compact selector exists")
        .downcast::<gtk4::DropDown>()
        .unwrap();
        let body = find(&window.clone().upcast(), &|widget| {
            widget.widget_name() == "body"
        })
        .expect("the section stack exists")
        .downcast::<gtk4::Stack>()
        .unwrap();
        assert!(
            selector.can_focus(),
            "the compact selector is in the keyboard focus chain"
        );
        selector.set_selected(1);
        assert!(
            wait_until(|| body.visible_child_name().as_deref() == Some("layouts")),
            "the compact selector opens the section it points at"
        );
        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_section_is_reachable_from_the_sidebar_by_keyboard() {
    if !crate::test_env::require_profile(
        "every_section_is_reachable_from_the_sidebar_by_keyboard",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let Some(look) = look() else {
            return;
        };
        let app = application("sidebar-keyboard");
        let window = look
            .chrome()
            .build(&app, parts(OPENING, &Rc::default()))
            .window;
        let list = find(&window.clone().upcast(), &|widget| {
            widget.downcast_ref::<gtk4::ListBox>().is_some()
        })
        .expect("the sidebar section list exists")
        .downcast::<gtk4::ListBox>()
        .unwrap();
        let body = find(&window.clone().upcast(), &|widget| {
            widget.widget_name() == "body"
        })
        .expect("the section stack exists")
        .downcast::<gtk4::Stack>()
        .unwrap();
        wait_until(|| window.width() > 0 && window.height() > 0);
        let split = find(&window.clone().upcast(), &|widget| {
            is(widget, "AdwOverlaySplitView")
        })
        .expect("the sidebar is in an overlay split view");
        // A screen narrower than the breakpoint collapses the split view and
        // hides the sidebar; open it as the overlay the toggle would show.
        if split.property::<bool>("collapsed") {
            split.set_property("show-sidebar", true);
        }
        let first = list.row_at_index(0).unwrap();
        assert!(
            wait_until(|| first.is_mapped()),
            "the sidebar is on screen before keyboard focus"
        );
        for (index, name) in [
            "application",
            "layouts",
            "shortcuts",
            "rules",
            "mouse",
            "debug",
        ]
        .into_iter()
        .enumerate()
        {
            let row = list.row_at_index(index as i32).expect("sidebar row exists");
            assert!(
                wait_until(|| row.is_mapped()),
                "section {name} is on screen"
            );
            assert!(row.grab_focus(), "section {name} accepts keyboard focus");
            assert!(row.activate(), "section {name} activates from keyboard");
            assert!(
                wait_until(|| body.visible_child_name().as_deref() == Some(name)),
                "section {name} opens from the keyboard"
            );
        }
        window.destroy();
    })
}

/// The ring is the named accent in the light scheme and the accent lightened with white in the
/// provider's dark one (the accent reads under 3:1 there), with no hex.
#[test]
fn sidebar_focus_ring_follows_accent() {
    let rule = super::parity::sidebar_focus_rule("window.tessera-adw");
    let (light, dark) = rule
        .split_once("window.tessera-adw.tessera-provider-dark")
        .expect("the rule has a dark twin");
    assert!(light.contains("outline-color: @accent_color;"), "{rule}");
    assert!(
        dark.contains(&format!(
            "outline-color: {};",
            tessera_ui_tables::gtk::chrome::FOCUS_DARK
        )),
        "{rule}"
    );
    assert!(!rule.contains('#'), "{rule}");
}

#[test]
fn the_parity_stylesheet_holds_no_literal_colour() {
    let css = super::parity::parity_css(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT);
    assert!(!css.contains('#') && !css.contains("rgba("), "{css}");
}
