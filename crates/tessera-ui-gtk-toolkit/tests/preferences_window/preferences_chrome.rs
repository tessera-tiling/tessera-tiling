// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame of the preferences window comes from the chrome of the injected
//! look, and a look written outside this crate builds against the
//! provider-facing API, as the libadwaita provider of `tessera-ui-adwaita`
//! does.
//!
//! Tests that build widgets need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_window preferences_chrome::`.

use crate::support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::{PreferencesModel, WINDOW_ICON_NAME};
use tessera_ui_gtk_toolkit::preferences::{
    ChromeParts, ChromeWindow, GtkLook, PageFrame, PlainLook, PreferencesServices, TilingState,
    WindowChrome,
};

/// The organization switch the window hands its chrome: off, its flips counted in `toggles`,
/// and the observers the chrome registers kept in `follow` for the test to call.
type Followers = Rc<RefCell<Vec<Box<dyn Fn(bool, Option<tessera_i18n::Message>) -> bool>>>>;

fn tiling(enabled: bool, toggles: &Rc<RefCell<Vec<bool>>>, follow: &Followers) -> TilingState {
    TilingState {
        pause_reason: None,
        waiting_for_answer: Rc::new(|| false),
        integration_reason: Rc::new(|| None),
        enabled,
        toggle: {
            let toggles = Rc::clone(toggles);
            Rc::new(move |on| toggles.borrow_mut().push(on))
        },
        follow: {
            let follow = Rc::clone(follow);
            Rc::new(move |observer| follow.borrow_mut().push(observer))
        },
        narrow: Rc::new(|_| {}),
    }
}

/// What a chrome was handed.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    title: String,
    size: (i32, i32),
    body_is_stack: bool,
}

/// A chrome that records its parts and then draws them with `inner`, or, with
/// no `inner`, in a bare window of its own.
struct RecordingChrome {
    inner: Option<Rc<dyn WindowChrome>>,
    seen: RefCell<Vec<Seen>>,
    built: RefCell<Vec<gtk4::ApplicationWindow>>,
}

impl WindowChrome for RecordingChrome {
    fn build(&self, app: &gtk4::Application, parts: ChromeParts) -> ChromeWindow {
        self.seen.borrow_mut().push(Seen {
            title: parts.title.clone(),
            size: parts.size,
            body_is_stack: parts.body.is::<gtk4::Stack>(),
        });
        let chrome = match &self.inner {
            Some(inner) => inner.build(app, parts),
            None => {
                let window = gtk4::ApplicationWindow::new(app);
                let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                root.append(&parts.navigation);
                root.append(&parts.body);
                window.set_child(Some(&root));
                ChromeWindow {
                    window,
                    focus_navigation: Rc::new(|| false),
                }
            }
        };
        self.built.borrow_mut().push(chrome.window.clone());
        chrome
    }
}

/// A look written outside the crate: the plain page, counted.
struct OutsideLook {
    /// The pages the window framed through the look.
    pages: Cell<usize>,
    chrome: Rc<RecordingChrome>,
}

impl OutsideLook {
    fn new(inner: Option<Rc<dyn WindowChrome>>) -> Self {
        Self {
            pages: Cell::new(0),
            chrome: Rc::new(RecordingChrome {
                inner,
                seen: RefCell::default(),
                built: RefCell::default(),
            }),
        }
    }
}

impl GtkLook for OutsideLook {
    fn page(&self) -> Box<dyn PageFrame> {
        self.pages.set(self.pages.get() + 1);
        PlainLook.page()
    }
    fn chrome(&self) -> Rc<dyn WindowChrome> {
        Rc::clone(&self.chrome) as Rc<dyn WindowChrome>
    }
}

struct InitialHeightLook(i32);

impl GtkLook for InitialHeightLook {
    fn chrome(&self) -> Rc<dyn WindowChrome> {
        Rc::new(InitialHeightChrome(self.0))
    }
}

struct InitialHeightChrome(i32);

impl WindowChrome for InitialHeightChrome {
    fn build(&self, app: &gtk4::Application, mut parts: ChromeParts) -> ChromeWindow {
        parts.size.1 = self.0;
        PlainLook.chrome().build(app, parts)
    }
}

fn application(id: &str) -> gtk4::Application {
    gtk4::init().expect("GTK display is available");
    support::application(format!("app.tesseratiling.test.preferences_chrome.{id}"))
}

/// Opens the preferences window of `app`, drawn with `look`.
fn open_preferences(app: &gtk4::Application, look: Rc<dyn GtkLook>) {
    let model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("en"),
    );
    let snapshot = model.clone();
    tessera_ui_gtk_toolkit::configure_application_with_look(
        app,
        look,
        model,
        PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
    );
    app.activate_action("preferences", None);
}

use crate::support::wait_until;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_is_assembled_by_the_chrome_of_the_look() {
    gtk4::test_synced(|| {
        let app = application("assembled");
        let look = Rc::new(OutsideLook::new(Some(PlainLook.chrome())));
        open_preferences(&app, Rc::clone(&look) as Rc<dyn GtkLook>);

        let localizer = Localizer::with_locale("en");
        assert_eq!(
            *look.chrome.seen.borrow(),
            [Seen {
                title: localizer.text("ui-preferences-title"),
                size: (
                    WindowSpec::PREFERENCES.width() as i32,
                    WindowSpec::PREFERENCES.height() as i32
                ),
                body_is_stack: true,
            }],
            "the chrome is handed the parts of one window"
        );
        assert!(
            look.pages.get() > 0,
            "the sections are built by the injected look's widgets"
        );
        let windows = app.windows();
        assert_eq!(windows.len(), 1, "one preferences window");
        assert_eq!(
            windows[0].upcast_ref::<gtk4::Widget>(),
            look.chrome.built.borrow()[0].upcast_ref::<gtk4::Widget>(),
            "the window is the one the chrome built"
        );
        windows[0].destroy();
    })
}

/// The content opens at the spec size, with any client-side shadow outside it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_opens_at_the_content_size_of_its_spec() {
    gtk4::test_synced(|| {
        let app = application("opening-size");
        open_preferences(&app, Rc::new(PlainLook));
        let window = app.windows()[0].clone();
        let spec = WindowSpec::PREFERENCES;
        let size = (spec.width() as i32, spec.height() as i32);
        support::settle_until("the opening content size", || {
            window.is_mapped()
                && window.width() == size.0
                && window.surface().is_some_and(|surface| {
                    let shadow = window.surface_transform().0 as i32;
                    surface.width() == size.0 + 2 * shadow
                })
                && window.height() == size.1
        });
        if gtk4::prelude::WidgetExt::display(&window)
            .type_()
            .name()
            .contains("Wayland")
        {
            // A mapped Wayland toplevel need not shrink on a default-size request.
            let minimum_app = application("opening-minimum");
            open_preferences(&minimum_app, Rc::new(InitialHeightLook(1)));
            let minimum = minimum_app.windows()[0].clone();
            support::settle_until("the opening height to stop at its minimum", || {
                minimum.is_mapped() && minimum.height() == spec.min_height() as i32
            });
            minimum.destroy();
        } else {
            window.set_default_size(window.default_width(), 1);
            support::settle_until("the height to stop at its minimum", || {
                window.height() == spec.min_height() as i32
            });
        }
        // Without a compositor the minimum is asked of the surface, which holds the margin.
        let margin = if gtk4::prelude::WidgetExt::display(&window).is_composited() {
            0
        } else {
            2 * window.surface_transform().0 as i32
        };
        assert_eq!(
            window.size_request(),
            (size.0 + margin, spec.min_height() as i32 + margin),
            "the minimum content size follows the spec"
        );
        window.destroy();
    })
}

/// The Preferences window declares `Stacking::Normal` and the library keeps no "above" state of
/// its own: the mapped window carries no `_NET_WM_STATE_ABOVE`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_mapped_preferences_window_is_not_kept_above_the_others() {
    if !crate::test_env::require_profile("preferences_not_above", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let app = application("not-above");
        open_preferences(&app, Rc::new(PlainLook));
        let window = app.windows()[0].clone();
        assert!(
            wait_until(|| window.is_mapped() && window.surface().is_some()),
            "the preferences window is mapped"
        );
        support::settle_for(60, std::time::Duration::from_millis(10));
        let id = window
            .surface()
            .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
            .expect("the window sits on an X11 surface")
            .xid();
        let output = std::process::Command::new("xprop")
            .args(["-id", &id.to_string(), "_NET_WM_STATE"])
            .output()
            .expect("xprop reads the window state");
        let state = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && state.contains("_NET_WM_STATE"),
            "xprop reports the state of the window: {state:?}"
        );
        assert!(
            !state.contains("_NET_WM_STATE_ABOVE"),
            "the preferences window is not kept above the others: {state}"
        );
        window.destroy();
    })
}

/// `WindowSpec::PREFERENCES` forbids the maximized and fullscreen states: the window manager may
/// still ask, and the window rejects the state after it reached GTK (the recorded transitions
/// prove the request was processed, not that the flag started false). The held width returns and
/// the height stays resizable; GTK has no per-axis resize, so the vertical form is the reader's
/// intent while the width is held.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preferences_window_refuses_maximize_and_fullscreen() {
    if !crate::test_env::require_profile("preferences_refuses_maximized", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let app = application("refuses-maximized");
        open_preferences(&app, Rc::new(PlainLook));
        let window = app.windows()[0].clone();
        assert!(
            wait_until(|| window.is_mapped() && window.surface().is_some()),
            "the preferences window is mapped"
        );
        support::settle_for(30, std::time::Duration::from_millis(10));

        // Connected after the guard of the chrome: each request is recorded as the state it
        // asked for before the window undoes it.
        let maximized = Rc::new(RefCell::new(Vec::<bool>::new()));
        window.connect_maximized_notify({
            let seen = Rc::clone(&maximized);
            move |window| seen.borrow_mut().push(window.is_maximized())
        });
        let fullscreened = Rc::new(RefCell::new(Vec::<bool>::new()));
        window.connect_fullscreened_notify({
            let seen = Rc::clone(&fullscreened);
            move |window| seen.borrow_mut().push(window.is_fullscreen())
        });

        assert!(window.is_resizable(), "the height stays resizable");
        let width = support::surface_size(&window).0;

        window.maximize();
        assert!(
            wait_until(|| maximized.borrow().iter().any(|state| *state)),
            "the maximize request reached the window: {:?}",
            maximized.borrow()
        );
        assert!(
            wait_until(|| !window.is_maximized()),
            "the maximized state is refused: {:?}",
            maximized.borrow()
        );

        window.fullscreen();
        assert!(
            wait_until(|| fullscreened.borrow().iter().any(|state| *state)),
            "the fullscreen request reached the window: {:?}",
            fullscreened.borrow()
        );
        assert!(
            wait_until(|| !window.is_fullscreen()),
            "the fullscreen state is refused: {:?}",
            fullscreened.borrow()
        );

        support::settle_for(60, std::time::Duration::from_millis(10));
        assert_eq!(
            support::surface_size(&window).0,
            width,
            "the held width comes back after the refused states"
        );
        window.destroy();
    })
}

/// The XFCE Preferences window keeps the proportions of the prototype: its title bar offers
/// close only (no maximize control), it refuses the maximized state, and its width stays that
/// of `WindowSpec::PREFERENCES` after a maximize request and after a resize to a wider size.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_preferences_window_has_no_maximize_and_keeps_its_width() {
    if !crate::test_env::require_profile("xfce_preferences_no_maximize", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let app = application("xfce-no-maximize");
        open_preferences(&app, Rc::new(PlainLook::xfce()));
        let window = app.windows()[0].clone();
        assert!(
            wait_until(|| window.is_mapped() && window.surface().is_some()),
            "the preferences window is mapped"
        );
        support::settle_for(30, std::time::Duration::from_millis(10));

        // xfwm4 draws the frame (min, max, close): the window has no header bar of its own.
        assert!(
            window.titlebar().is_none(),
            "under xfwm4 the window manager's frame is the only title bar"
        );

        let spec = WindowSpec::PREFERENCES;
        let monitor = gtk4::prelude::WidgetExt::display(&window)
            .monitor_at_surface(&window.surface().expect("mapped"))
            .expect("the window is on a monitor");
        let shadow = window.surface_transform().0 as i32;
        let expected = (spec.width() as i32).min((monitor.geometry().width() - 2 * shadow).max(0));
        assert_eq!(
            window.surface().expect("mapped").width(),
            expected + 2 * shadow
        );
        assert_eq!(
            window.width(),
            expected,
            "it opens at the width of the spec"
        );

        window.maximize();
        support::settle_for(60, std::time::Duration::from_millis(10));
        assert!(!window.is_maximized(), "the maximized state is refused");
        assert_eq!(window.width(), expected, "the width holds after maximize");

        window.set_default_size(2 * expected, window.height());
        support::settle_for(60, std::time::Duration::from_millis(10));
        assert_eq!(window.width(), expected, "the width holds after a resize");
        window.destroy();
    })
}

/// The acceptance of the stacking contract in the GTK layer: a Preferences window opens on the
/// normal layer and the HUD above it. The Preferences window is above nothing: its mapped X
/// window carries no `_NET_WM_STATE_ABOVE`. The HUD is the only surface that stacks above, and
/// GTK 4 has no request of its own for it: on every map the provider names the HUD's own X
/// window to the composition root's `WindowStacking` port, and the session's backend raises the
/// window (`tessera-app`'s `preferences_stacking` observes the state). Without the wiring the
/// port is never asked and the HUD stays on the normal layer.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preferences_window_is_on_the_normal_layer_and_the_hud_above_it() {
    use std::sync::Arc;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::stacking::StackingOutcome;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::{AppLifecycle, HudHost};
    use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
    use tessera_ui_test_support::adapters::RecordingStacking;

    if !crate::test_env::require_profile("preferences_stacking", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");

        // The Preferences window on the normal layer.
        let app = application("acceptance");
        open_preferences(&app, Rc::new(PlainLook));
        let window = app.windows()[0].clone();
        assert!(
            wait_until(|| window.is_mapped() && window.surface().is_some()),
            "the preferences window is mapped"
        );
        support::settle_for(60, std::time::Duration::from_millis(10));
        let id = window
            .surface()
            .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
            .expect("the window sits on an X11 surface")
            .xid();
        let output = std::process::Command::new("xprop")
            .args(["-id", &id.to_string(), "_NET_WM_STATE"])
            .output()
            .expect("xprop reads the window state");
        let state = String::from_utf8_lossy(&output.stdout);
        assert!(
            !state.contains("_NET_WM_STATE_ABOVE"),
            "the preferences window is kept above the others: {state}"
        );
        window.destroy();
        drop(app);

        // The HUD above it: the map names the HUD's own X window to the port, once.
        let runtime = GtkRuntimeAdapter::new(Rc::new(PlainLook));
        runtime.register().expect("the application registers");
        let stacking = Rc::new(RecordingStacking::new(StackingOutcome::Applied));
        runtime.set_window_stacking(stacking.clone());
        let hud = runtime.create_hud(
            std::time::Duration::from_secs(60),
            Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        // The library picks no screen: the core names the work area before every
        // announcement, and without one the card stays hidden and asks for nothing.
        hud.place_within(tessera_core::geometry::Rect::new(0, 0, 3840, 2000).expect("a work area"));
        hud.show(&Hud::tree(&HudNotice::told(
            tessera_ui::toolkit::component::Level::Info,
            "Layout: columns",
        )));
        support::settle_for(60, std::time::Duration::from_millis(10));
        let calls = stacking.calls();
        assert_eq!(calls.len(), 1, "one request for the map: {calls:?}");
        let asked = calls[0].expect("the request names the X11 window").raw() as u32;
        // It is the HUD's window: the only client that appeared with the card.
        let clients = || {
            let output = std::process::Command::new("xprop")
                .args(["-root", "_NET_CLIENT_LIST"])
                .output()
                .expect("xprop reads the client list");
            String::from_utf8_lossy(&output.stdout)
                .split_once(':')
                .map(|(_, ids)| ids.to_owned())
                .unwrap_or_default()
        };
        let asked_hex = format!("{asked:#x}");
        assert!(
            wait_until(|| {
                clients()
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .any(|id| id == asked_hex)
            }),
            "the request does not name the HUD's window: {}",
            clients()
        );
        hud.destroy();
    })
}

/// The chrome reports the width of its window and decides no form: each width the window takes
/// reaches the report, and a zero width never does.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_chrome_reports_the_window_width_to_the_core() {
    gtk4::test_synced(|| {
        let app = application("narrow.transitions");
        let reported = Rc::new(RefCell::new(Vec::<u32>::new()));
        let label = |text: &str| gtk4::Label::new(Some(text)).upcast::<gtk4::Widget>();
        let chrome = PlainLook.chrome();
        let window = chrome
            .build(
                &app,
                ChromeParts {
                    tiling: None,
                    title: "narrow".to_owned(),
                    localizer: Rc::new(Localizer::with_locale("en")),
                    size: (400, 300),
                    modal: false,
                    forward: true,
                    navigation: label("navigation"),
                    search: label("search"),
                    section_header: label("header"),
                    section_title: gtk4::Label::new(Some("Layouts")),
                    body: gtk4::Stack::new().upcast(),
                    drawn: tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
                    report_width: {
                        let reported = Rc::clone(&reported);
                        Rc::new(move |width| {
                            reported.borrow_mut().push(width);
                            WindowSpec::PREFERENCES.is_compact(width)
                        })
                    },
                },
            )
            .window;

        let resize = |width: i32| {
            window.set_size_request(width, 300);
            // With a compositor the shadow lies outside the default size; without one the
            // surface is the default size and the window's margin is inside it.
            let (margin, _) = window.surface_transform();
            let inside = if gtk4::prelude::WidgetExt::display(&window).is_composited() {
                0
            } else {
                2 * margin as i32
            };
            window.set_default_size(width + inside, 300);
        };
        // The window's content, not its surface (which also holds the client-side shadow).
        let width_reported = |width: i32| {
            wait_until(|| {
                let content = u32::try_from(width).expect("a positive width");
                reported.borrow().last() == Some(&content)
            })
        };

        for width in [
            600,
            1200,
            1300,
            i32::try_from(WindowSpec::PREFERENCES.compact_width()).expect("a small width"),
        ] {
            resize(width);
            assert!(
                width_reported(width),
                "the width {width} reaches the report: {:?}",
                reported.borrow()
            );
        }
        assert!(
            reported.borrow().iter().all(|width| *width > 0),
            "a surface of width zero carries no width: {:?}",
            reported.borrow()
        );

        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_icon_is_named_by_the_chrome_and_never_painted_in_its_header() {
    gtk4::test_synced(|| {
        // A chrome that names no icon: nothing else installs one.
        let app = application("icon.bare");
        let bare = Rc::new(OutsideLook::new(None));
        open_preferences(&app, Rc::clone(&bare) as Rc<dyn GtkLook>);
        let window = bare.chrome.built.borrow()[0].clone();
        assert_eq!(window.icon_name(), None, "only the chrome names the icon");
        assert!(window.titlebar().is_none(), "only the chrome adds a header");
        window.destroy();

        // The plain chrome names the theme icon; the desktop draws it in the
        // title bar (XFCE's `icon` decoration slot), so a painted copy duplicates it.
        let app = application("icon.plain");
        open_preferences(&app, Rc::new(PlainLook));
        let window = app.windows()[0].clone();
        assert_eq!(window.icon_name().as_deref(), Some(WINDOW_ICON_NAME));
        let titlebar = window.titlebar().expect("the plain chrome has a title bar");
        let header = titlebar;
        let painted = support::widgets_under(&header).iter().any(|widget| {
            widget
                .downcast_ref::<gtk4::Image>()
                .is_some_and(|image| image.paintable().is_some())
        });
        assert!(!painted, "the header paints no second window mark");
        window.destroy();
    })
}

/// The search field is the top of the sidebar: above the navigation and
/// beside the page, no strip across the window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_field_sits_at_the_top_of_the_sidebar_beside_the_page() {
    gtk4::test_synced(|| {
        let app = application("search.above");
        let label = |text: &str| {
            let label = gtk4::Label::new(Some(text));
            label.set_hexpand(true);
            label.set_vexpand(true);
            label.upcast::<gtk4::Widget>()
        };
        let search = label("search");
        let navigation = label("navigation");
        let header = label("header");
        let window = PlainLook
            .chrome()
            .build(
                &app,
                ChromeParts {
                    tiling: None,
                    title: "search above".to_owned(),
                    localizer: Rc::new(Localizer::with_locale("en")),
                    size: (1200, 800),
                    modal: false,
                    forward: true,
                    navigation: navigation.clone(),
                    search: search.clone(),
                    section_header: header.clone(),
                    section_title: gtk4::Label::new(Some("Layouts")),
                    body: gtk4::Stack::new().upcast(),
                    drawn: tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
                    report_width: Rc::new(|width| WindowSpec::PREFERENCES.is_compact(width)),
                },
            )
            .window;

        assert!(
            wait_until(|| search.is_mapped()
                && navigation.is_mapped()
                && navigation.height() > 0
                && window.width() >= 1000),
            "the labels are on screen in the wide form"
        );
        let bounds = |widget: &gtk4::Widget| {
            widget
                .compute_bounds(&window)
                .expect("the widget has bounds in the window")
        };
        let (search, navigation, header) = (bounds(&search), bounds(&navigation), bounds(&header));
        assert!(
            search.y() + search.height() <= navigation.y() + 1.0,
            "the search field ({search:?}) is above the navigation ({navigation:?})"
        );
        assert!(
            (search.x() - navigation.x()).abs() <= 1.0
                && search.x() + search.width() <= header.x() + 1.0,
            "the search field ({search:?}) stays in the sidebar column, left of the page ({header:?})"
        );
        window.destroy();
    });
}

/// One title bar: it syncs its header title with the active section and holds the organization
/// switch at its end. The open section is also named by the page header in the content, which
/// the shell tree places under it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_plain_window_has_one_title_bar_and_the_page_header_names_the_section() {
    gtk4::test_synced(|| {
        let app = application("one.bar");
        let toggles = Rc::new(RefCell::new(Vec::new()));
        let follow = Followers::default();
        let section_header = gtk4::Label::new(Some("Layouts"));
        let section_title = gtk4::Label::new(Some("Layouts"));
        let window = PlainLook
            .chrome()
            .build(
                &app,
                ChromeParts {
                    tiling: Some(tiling(false, &toggles, &follow)),
                    title: "one bar".to_owned(),
                    localizer: Rc::new(Localizer::with_locale("en")),
                    size: (1200, 800),
                    modal: false,
                    forward: true,
                    navigation: gtk4::Label::new(Some("navigation")).upcast(),
                    search: gtk4::Label::new(Some("search")).upcast(),
                    section_header: section_header.clone().upcast(),
                    section_title: section_title.clone(),
                    body: gtk4::Stack::new().upcast(),
                    drawn: tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
                    report_width: Rc::new(|width| WindowSpec::PREFERENCES.is_compact(width)),
                },
            )
            .window;
        let titlebar = window.titlebar().expect("the plain chrome has a title bar");
        let bars: Vec<gtk4::HeaderBar> = support::widgets_under(&titlebar)
            .into_iter()
            .filter_map(|widget| widget.downcast_ref::<gtk4::HeaderBar>().cloned())
            .collect();
        assert_eq!(bars.len(), 1, "the window has one title bar");
        let texts: Vec<String> = support::widgets_under(bars[0].upcast_ref())
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk4::Label>())
            .map(|label| label.text().to_string())
            .collect();
        assert!(
            texts.iter().any(|text| text == "Layouts"),
            "the bar is titled with the active section: {texts:?}"
        );
        let english = Localizer::with_locale("en");
        assert!(
            texts
                .iter()
                .any(|text| *text == english.text("ui-header-tiling-off")),
            "the state of the organization switch is on the bar: {texts:?}"
        );
        let switch = support::widgets_under(bars[0].upcast_ref())
            .into_iter()
            .find_map(|widget| widget.downcast::<gtk4::Switch>().ok())
            .expect("the organization switch is on the bar");
        assert_eq!(
            switch.widget_name(),
            "application.tiling",
            "the switch is named with the control id"
        );
        assert!(!switch.is_active());
        switch.set_active(true);
        assert_eq!(
            *toggles.borrow(),
            [true],
            "a flip of the switch is the toggle command"
        );
        // The session refused: it answers it is still off, and the switch goes back.
        for observer in follow.borrow().iter() {
            assert!(observer(false, None), "the observer is still interested");
        }
        assert!(!switch.is_active(), "a refused toggle puts the switch back");
        // The session organizes: the switch follows it and flips nothing.
        for observer in follow.borrow().iter() {
            observer(true, None);
        }
        assert!(switch.is_active(), "the switch follows the session");
        assert_eq!(
            *toggles.borrow(),
            [true],
            "following the session toggles nothing"
        );
        section_title.set_label("Rules");
        let updated_texts: Vec<String> = support::widgets_under(bars[0].upcast_ref())
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk4::Label>())
            .map(|label| label.text().to_string())
            .collect();
        assert!(
            updated_texts.iter().any(|text| text == "Rules"),
            "the bar title follows section_title updates: {updated_texts:?}"
        );
        assert!(
            section_header.is_ancestor(&window),
            "the page header sits in the content of the window"
        );
        assert!(
            !section_header.is_ancestor(&titlebar),
            "the page header is not on the title bar"
        );
        window.destroy();
    });
}

/// The rows of the factory: a number row shows its value, range and step on a knob and a
/// box that share them; the refusal of its value sits under its line; a choice keeps its
/// pop-up while its selection moves; a look that draws a row itself hands it to the list as it
/// is.
mod rows {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gtk4::prelude::*;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::edit::Edit;
    use tessera_ui::toolkit::component::{
        ChoiceOption, Level, NodeKind, NodeState, NumberState, TextRef, Tree, TreeNode,
    };
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::event::{EventSink, UiEvent};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_gtk_toolkit::peers::GtkFactory;

    use super::{application, support};

    fn ids() -> (NodeId, NodeId, NodeId) {
        let page = NodeId::root(Surface::Preferences).child("page");
        let list = page.child("list");
        let row = list.keyed("row", "tiling.gap");
        (page, list, row)
    }

    fn number_tree(value: u32, refusal: bool) -> Tree {
        let (page, list, row) = ids();
        let control = TreeNode::new(row.child("control"), NodeKind::Number)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
            .with_state(NodeState::Number(NumberState {
                value,
                low: 2,
                high: 40,
                step: 2,
                draft: None,
            }));
        let mut line = TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
            .with_child(control);
        if refusal {
            line = line.with_child(
                TreeNode::new(row.child("error"), NodeKind::Feedback)
                    .with_level(Level::Failure)
                    .with_text(TextRef::new(tessera_i18n::ids::ERROR_UI_MARGIN_INVALID)),
            );
        }
        Tree::new(
            TreeNode::new(page, NodeKind::Page)
                .with_child(TreeNode::new(list, NodeKind::List).with_child(line)),
        )
        .expect("the ids are unique")
    }

    fn realize(realizer: &mut Realizer<GtkFactory>, tree: &Tree) {
        realizer
            .realize(
                tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the tree realizes with container placement");
    }

    fn recorder() -> (EventSink, Rc<RefCell<Vec<UiEvent>>>) {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink: EventSink = {
            let seen = Rc::clone(&seen);
            Rc::new(move |event| seen.borrow_mut().push(event))
        };
        (sink, seen)
    }

    fn realizer(app: &gtk4::Application, sink: EventSink) -> Realizer<GtkFactory> {
        Realizer::new(GtkFactory::new(
            app,
            Rc::new(Localizer::with_locale("en")),
            sink,
        ))
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_number_row_takes_value_range_and_step_from_its_node() {
        gtk4::test_synced(|| {
            let app = application("rows.number");
            let (sink, seen) = recorder();
            let mut realizer = realizer(&app, sink);
            realize(&mut realizer, &number_tree(10, false));
            let (_, _, row) = ids();
            let control = realizer
                .factory()
                .native(&row.child("control"))
                .expect("the number node has its widget");
            let under = support::widgets_under(&control);
            let knob = under
                .iter()
                .find_map(|widget| widget.downcast_ref::<gtk4::Scale>().cloned())
                .expect("the row has a knob");
            let field = under
                .iter()
                .find_map(|widget| widget.downcast_ref::<gtk4::SpinButton>().cloned())
                .expect("the row has a box");
            assert_eq!(knob.adjustment().lower(), 2.0);
            assert_eq!(knob.adjustment().upper(), 40.0);
            assert_eq!(knob.adjustment().step_increment(), 2.0);
            assert_eq!(field.adjustment().lower(), 2.0);
            assert_eq!(
                field.adjustment().upper(),
                f64::from(u32::MAX),
                "the box takes what the knob cannot reach, so the tree can refuse it"
            );
            assert_eq!((knob.value(), field.value()), (10.0, 10.0));
            assert_eq!(
                knob.widget_name().as_str(),
                "tiling.gap-slider",
                "the knob is named after the control id"
            );
            assert!(
                seen.borrow().is_empty(),
                "writing the value of the tree sends no event: {:?}",
                seen.borrow()
            );

            // The reader moves the box: one event, and the knob follows without a second.
            field.set_value(14.0);
            assert_eq!(knob.value(), 14.0);
            assert_eq!(
                *seen.borrow(),
                [UiEvent::Control {
                    node: row.child("control"),
                    input: Edit::Number(14),
                }]
            );

            // The tree holds another value: both show it and send nothing more.
            realize(&mut realizer, &number_tree(20, false));
            assert_eq!((knob.value(), field.value()), (20.0, 20.0));
            assert_eq!(seen.borrow().len(), 1, "a value of the tree is no input");
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_refusal_of_a_row_sits_under_its_line_and_goes_with_it() {
        gtk4::test_synced(|| {
            let app = application("rows.refusal");
            let mut realizer = realizer(&app, Rc::new(|_| {}));
            realize(&mut realizer, &number_tree(10, true));
            let (_, _, row) = ids();
            let factory = realizer.factory();
            let line = factory.native(&row).expect("the row has its widget");
            let control = factory
                .native(&row.child("control"))
                .expect("the control has its widget");
            let error = factory
                .native(&row.child("error"))
                .expect("the refusal has its widget");
            assert!(error.is_ancestor(&line), "the refusal is in the row");
            assert!(
                !error.is_ancestor(&control) && !control.is_ancestor(&error),
                "the refusal is not in the control"
            );
            let (error_at, control_at) = (
                error.compute_bounds(&line).map(|b| b.y()),
                control.compute_bounds(&line).map(|b| b.y()),
            );
            if let (Some(error_at), Some(control_at)) = (error_at, control_at) {
                assert!(
                    error_at >= control_at,
                    "the refusal ({error_at}) is not above the control ({control_at})"
                );
            }
            realize(&mut realizer, &number_tree(10, false));
            assert!(
                realizer
                    .factory()
                    .native(&row.child("error"))
                    .is_some_and(|w| w.parent().is_none()),
                "the refusal leaves the row with its node"
            );
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_choice_keeps_its_model_while_its_options_stay() {
        gtk4::test_synced(|| {
            let app = application("rows.choice");
            let mut realizer = realizer(&app, Rc::new(|_| {}));
            let (page, list, row) = ids();
            let tree = |selected: usize, second: tessera_i18n::Message| {
                let options =
                    [tessera_i18n::ids::UI_LANGUAGE_AUTO, second].map(|id| ChoiceOption {
                        key: id.as_str().to_owned(),
                        text: TextRef::new(id),
                        accessible_name: None,
                    });
                let choice = TreeNode::new(row.child("control"), NodeKind::Choice)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
                    .with_options(options, Some(selected));
                let line = TreeNode::new(row.clone(), NodeKind::ListRow)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
                    .with_child(choice);
                Tree::new(
                    TreeNode::new(page.clone(), NodeKind::Page)
                        .with_child(TreeNode::new(list.clone(), NodeKind::List).with_child(line)),
                )
                .expect("the ids are unique")
            };
            realize(
                &mut realizer,
                &tree(0, tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED),
            );
            let dropdown = |realizer: &Realizer<GtkFactory>| {
                let control = realizer
                    .factory()
                    .native(&row.child("control"))
                    .expect("the choice has its widget");
                support::widgets_under(&control)
                    .into_iter()
                    .find_map(|widget| widget.downcast::<gtk4::DropDown>().ok())
                    .expect("the row has a drop-down")
            };
            let dropdown_of = dropdown(&realizer);
            let model = dropdown_of.model();
            assert_eq!(dropdown_of.selected(), 0);
            realize(
                &mut realizer,
                &tree(1, tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED),
            );
            assert_eq!(dropdown_of.selected(), 1, "the selection follows the node");
            assert_eq!(
                dropdown_of.model(),
                model,
                "the model is the same while the texts are"
            );
            realize(&mut realizer, &tree(1, tessera_i18n::ids::UI_LANGUAGE_AUTO));
            assert_ne!(dropdown_of.model(), model, "other texts, other model");
        });
    }

    /// The hook of a look that draws its rows itself (the libadwaita look): an adopted row of a
    /// list goes into the list as it is, with no row made around it and no title added, and it
    /// moves and leaves with its node; an adopted control is a peer of `GtkControl`.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn an_adopted_row_goes_straight_into_the_list_and_follows_its_node() {
        gtk4::test_synced(|| {
            let app = application("rows.adopted");
            let (page, list, _) = ids();
            let (first, second) = (list.keyed("row", "a"), list.keyed("row", "b"));
            let tree =
                |ids: &[&NodeId]| {
                    let rows = ids.iter().map(|id| {
                        TreeNode::new((*id).clone(), NodeKind::ListRow)
                            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
                    });
                    Tree::new(TreeNode::new(page.clone(), NodeKind::Page).with_child(
                        TreeNode::new(list.clone(), NodeKind::List).with_children(rows),
                    ))
                    .expect("the ids are unique")
                };
            let (own_a, own_b) = (
                gtk4::ListBoxRow::builder().name("own-a").build(),
                gtk4::ListBoxRow::builder().name("own-b").build(),
            );
            // The factory sits inside the realizer: adopt before the first realization.
            let mut factory =
                GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}));
            factory.adopt(first.clone(), &own_a);
            factory.adopt(second.clone(), &own_b);
            let mut realizer_with = Realizer::new(factory);
            realize(&mut realizer_with, &tree(&[&first, &second]));

            let list_widget = realizer_with
                .factory()
                .native(&list)
                .and_downcast::<gtk4::ListBox>()
                .expect("the list is a list box");
            let names = |list: &gtk4::ListBox| {
                let mut names = Vec::new();
                let mut child = list.first_child();
                while let Some(widget) = child {
                    names.push(widget.widget_name().to_string());
                    child = widget.next_sibling();
                }
                names
            };
            assert_eq!(
                names(&list_widget),
                ["own-a", "own-b"],
                "the rows the look drew are the rows of the list"
            );
            assert!(
                own_a.child().is_none(),
                "no title or wrapper was added to the row"
            );

            realize(&mut realizer_with, &tree(&[&second, &first]));
            assert_eq!(
                names(&list_widget),
                ["own-b", "own-a"],
                "a move moves the row"
            );
            realize(&mut realizer_with, &tree(&[&second]));
            assert_eq!(names(&list_widget), ["own-b"], "a removal removes the row");
        });
    }

    /// The other half of the hook: a switch, a choice, a number, an entry and a button take
    /// the widget a look adopted for them, and `adopted_control` makes the peer of a node over
    /// a widget the caller holds.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_control_kinds_take_an_adopted_widget_and_a_look_can_make_the_peer_itself() {
        gtk4::test_synced(|| {
            let app = application("rows.adopted.controls");
            let (page, list, row) = ids();
            let kinds = [
                NodeKind::Switch,
                NodeKind::Choice,
                NodeKind::Number,
                NodeKind::Entry,
                NodeKind::Button,
            ];
            let mut factory =
                GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}));
            let widgets: Vec<(NodeKind, gtk4::Button)> = kinds
                .iter()
                .map(|kind| {
                    (
                        *kind,
                        gtk4::Button::builder()
                            .name(format!("own-{kind:?}"))
                            .build(),
                    )
                })
                .collect();
            let control_id = |kind: NodeKind| row.keyed("control", format!("{kind:?}"));
            for (kind, widget) in &widgets {
                factory.adopt(control_id(*kind), widget);
            }
            let line =
                widgets.iter().fold(
                    TreeNode::new(row.clone(), NodeKind::ListRow)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE)),
                    |line, (kind, _)| {
                        line.with_child(TreeNode::new(control_id(*kind), *kind).with_text(
                            TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE),
                        ))
                    },
                );
            let tree = Tree::new(
                TreeNode::new(page, NodeKind::Page)
                    .with_child(TreeNode::new(list, NodeKind::List).with_child(line)),
            )
            .expect("the ids are unique");
            let mut realizer = Realizer::new(factory);
            realize(&mut realizer, &tree);
            for (kind, widget) in &widgets {
                assert_eq!(
                    realizer.factory().native(&control_id(*kind)).as_ref(),
                    Some(widget.upcast_ref()),
                    "{kind:?} takes the widget the look adopted for it"
                );
            }
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn adopted_control_makes_a_gtk_control_over_a_widget_the_caller_holds() {
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        use tessera_ui::toolkit::layout::{Align, Axis, ContainerHint};
        use tessera_ui::toolkit::peers::Peer;

        gtk4::test_synced(|| {
            let app = application("rows.adopted.control");
            let mut factory =
                GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}));
            let (_, _, row) = ids();
            let localizer = Localizer::with_locale("en");
            let tree_node = TreeNode::new(row.child("control"), NodeKind::Switch)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_PADDING_SIDES))
                .with_state(NodeState::Checked(true));
            let node = ResolvedNode::of(
                &tree_node,
                None,
                0,
                Position::Container(ContainerHint {
                    axis: Axis::Horizontal,
                    align: Align::Start,
                    gap: None,
                    pad: None,
                    drawn_gap: None,
                    min_height: None,
                    wrap: false,
                    max_children_per_line: None,
                    line_gap: None,
                    shares: true,
                    columns: None,
                    trail: false,
                    buttons: None,
                    grid: None,
                    title_gap: None,
                    flush: false,
                    pad_name: None,
                }),
                &localizer,
                Rc::new(DrawnValues::DEFAULT),
            );
            let own = gtk4::Switch::new();
            let mut control: tessera_ui_gtk_toolkit::peers::GtkControl =
                factory.adopted_control(&node, &own, false);
            assert_eq!(
                factory.native(&node.id).as_ref(),
                Some(own.upcast_ref()),
                "the peer holds the widget the caller gave"
            );
            assert!(
                !own.is_active(),
                "the look keeps its value: the peer sets none"
            );
            control.update(&node);
            assert!(
                !own.is_active(),
                "an update shows no value on an adopted widget"
            );
        });
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_window_surface_matches_requested_width() {
    gtk4::test_synced(|| {
        let app = application("xfce-client-width");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("pt-BR"),
        );
        let snapshot = model.clone();
        let window = tessera_ui_gtk_toolkit::preferences::present_preferences_with_services(
            &app,
            &PlainLook::xfce(),
            &PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
        );
        support::section_stack(window.upcast_ref()).set_visible_child_name("layouts");
        for width in [1120, 430] {
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            window.set_default_size(width, 780);
            support::settle_layout();
            let surface = window.surface().expect("window has a surface");
            let shadow = window.surface_transform().0 as i32;
            assert_eq!(window.width(), width, "requested content width {width}");
            assert_eq!(
                surface.width(),
                width + 2 * shadow,
                "surface includes shadow"
            );
        }
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_shortcut_chips_do_not_overlap_and_about_tags_fit() {
    gtk4::test_synced(|| {
        let app = application("xfce-chip-geometry");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("pt-BR"),
        );
        let snapshot = model.clone();
        let window = tessera_ui_gtk_toolkit::preferences::present_preferences_with_services(
            &app,
            &PlainLook::xfce(),
            &PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
        );
        let root = window.upcast_ref::<gtk4::Widget>();
        let stack = support::section_stack(root);
        for width in [1120, 430] {
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            window.set_default_size(width, 780);
            stack.set_visible_child_name("shortcuts");
            support::settle_layout();
            let first = support::find_present(root, "shortcuts.filter.choice.all")
                .expect("all filter chip");
            let group = support::ancestors(&first)
                .find(|widget| widget.is::<gtk4::FlowBox>())
                .expect("shortcut filter group");
            let chips: Vec<_> = support::descendants(&group)
                .into_iter()
                .filter(|widget| widget.is_mapped() && widget.is::<gtk4::ToggleButton>())
                .collect();
            assert!(chips.len() >= 2, "shortcut filter chips are visible");
            for (i, chip) in chips.iter().enumerate() {
                let a = chip.compute_bounds(root).expect("chip bounds");
                for other in &chips[i + 1..] {
                    let b = other.compute_bounds(root).expect("chip bounds");
                    assert!(
                        a.intersection(&b).is_none(),
                        "shortcut chips overlap at {width}px"
                    );
                }
            }
            stack.set_visible_child_name("about");
            support::settle_layout();
            let tags: Vec<_> = [
                "about.interface",
                "about.session",
                "about.window-manager",
                "about.language",
            ]
            .into_iter()
            .map(|name| {
                let tag = support::find_present(root, name).expect("about tag");
                (name, tag.compute_bounds(root).expect("tag bounds"))
            })
            .collect();
            for (i, (name, bounds)) in tags.iter().enumerate() {
                assert!(
                    bounds.x() >= 0.0 && bounds.x() + bounds.width() <= root.width() as f32,
                    "{name} extends outside {width}px window"
                );
                for (other, rect) in &tags[i + 1..] {
                    assert!(
                        bounds.intersection(rect).is_none(),
                        "{name} overlaps {other} at {width}px"
                    );
                }
            }
        }
        window.destroy();
    });
}

/// Every control of a shortcut row stays inside its row at its own width, the change button sits on the line of the
/// keys when the line has room for both.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_shortcut_row_controls_stay_in_their_row_at_natural_width() {
    gtk4::test_synced(|| {
        let app = application("xfce-shortcut-row-geometry");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("pt-BR"),
        );
        let snapshot = model.clone();
        let window = tessera_ui_gtk_toolkit::preferences::present_preferences_with_services(
            &app,
            &PlainLook::xfce(),
            &PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
        );
        let root = window.upcast_ref::<gtk4::Widget>();
        let stack = support::section_stack(root);
        for width in [1120, 430] {
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            window.set_default_size(window.default_width(), 780);
            stack.set_visible_child_name("shortcuts");
            support::settle_layout();
            let menus: Vec<_> = support::descendants(root)
                .into_iter()
                .filter(|widget| widget.is_mapped() && widget.is::<gtk4::MenuButton>())
                .collect();
            assert!(
                menus.len() >= 2,
                "the shortcut rows show their menus at {width}px"
            );
            for menu in menus {
                let row = support::ancestors(&menu)
                    .find(|widget| widget.is::<gtk4::ListBoxRow>())
                    .expect("the menu sits in a row");
                let at = menu.compute_bounds(root).expect("menu bounds");
                let bounds = row.compute_bounds(root).expect("row bounds");
                assert!(
                    at.x() + at.width() <= bounds.x() + bounds.width() + 0.5,
                    "a menu reaches past its row at {width}px: {at:?} in {bounds:?}"
                );
                assert!(
                    at.width() <= 180.0,
                    "the menu keeps its own width, not the row's, at {width}px: {}",
                    at.width()
                );
            }
        }
        window.destroy();
    });
}

/// A shortcut row's title sits the spec's 14px padding (plus its 1px border) from the row edge.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_shortcut_row_title_keeps_the_specified_inline_padding() {
    gtk4::test_synced(|| {
        let app = application("xfce-shortcut-row-padding");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("pt-BR"),
        );
        let snapshot = model.clone();
        let window = tessera_ui_gtk_toolkit::preferences::present_preferences_with_services(
            &app,
            &PlainLook::xfce(),
            &PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
        );
        let root = window.upcast_ref::<gtk4::Widget>();
        tessera_ui_gtk_toolkit::preferences::hold_width(&window, 1120);
        window.set_default_size(window.default_width(), 780);
        support::section_stack(root).set_visible_child_name("shortcuts");
        support::settle_layout();
        let rows: Vec<_> = support::descendants(root)
            .into_iter()
            .filter(|widget| widget.is_mapped() && widget.has_css_class("tessera-shortcut-row"))
            .collect();
        assert!(!rows.is_empty(), "the shortcuts page shows its rows");
        for row in rows {
            let title = support::descendants(&row)
                .into_iter()
                .find(|widget| widget.is_mapped() && widget.is::<gtk4::Label>())
                .expect("the row shows a title");
            let inset = title.compute_bounds(root).expect("title bounds").x()
                - row.compute_bounds(root).expect("row bounds").x();
            assert!(
                (14.0..=16.0).contains(&inset),
                "the title sits 14px (+border) from its row edge, not {inset}px"
            );
        }
        window.destroy();
    });
}
