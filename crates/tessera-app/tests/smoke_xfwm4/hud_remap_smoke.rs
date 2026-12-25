// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD survives xfwm4 mapping it again: announcements in quick succession,
//! and one after the auto-hide timeout, all end with the card mapped at the
//! position the placer gave it, above the window that covered it and without
//! the keyboard focus, which a press on the card does not take either.
//!
//! Needs a display with xfwm4: the `x11` live session runs `cargo test -p tessera-app
//! --test preferences hud_remap_live -- --test-threads=1`.

use crate::common;
use crate::support;
use common::test_env;
use tessera_ui::toolkit::component::Level;

use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_backend::WindowId;
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::HudHost;
use tessera_ui::hud::{Hud, HudNotice, HudSurface, NoticeAction};
use tessera_ui::notification::{HudNotificationStrategy, NotificationStrategy};
use tessera_ui::stacking::{StackingOutcome, WindowStacking};
use tessera_ui::toolkit::component::TextRef;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::TrayAction;
use tessera_ui_gtk_toolkit::{GtkHud, GtkRuntimeAdapter, preferences::PlainLook};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, MapState};
use x11rb::rust_connection::RustConnection;

const TARGET: (i32, i32) = (200, 200);
/// What the frame around the card may add to the requested origin.
const FRAME_SLACK: i32 = 64;

fn xid(window: &gtk4::Window) -> u32 {
    window
        .surface()
        .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
        .expect("the window sits on an X11 surface")
        .xid() as u32
}

fn take_keyboard(window: &gtk4::Window) {
    let status = Command::new("xdotool")
        .args(["windowfocus", &xid(window).to_string()])
        .status()
        .expect("xdotool is required to move the keyboard focus");
    assert!(status.success(), "xdotool windowfocus failed");
    assert!(support::wait_until(|| window.is_active()));
}

/// The stacking port over the session's own backend, as the composition root wires it.
struct Backend(tessera_backend_x11::TracedSession);

impl WindowStacking for Backend {
    fn supports_above(&self) -> bool {
        true
    }

    fn prepare_no_focus(&self, window: WindowId) {
        self.0
            .driver()
            .window_above()
            .expect("the above facet")
            .prepare_no_focus(window)
            .expect("the HUD refuses focus before mapping");
    }

    fn keep_above(&self, window: Option<WindowId>) -> StackingOutcome {
        let facet = self.0.driver().window_above().expect("the above facet");
        match facet.keep_window_above(window.expect("an X11 window")) {
            Ok(tessera_backend::OperationResult::Applied { .. }) => StackingOutcome::Applied,
            _ => StackingOutcome::Unconfirmed,
        }
    }
}

struct Server(RustConnection, u32);

impl Server {
    fn open() -> Self {
        let (connection, number) = RustConnection::connect(None).expect("X display");
        let root = connection.setup().roots[number].root;
        Self(connection, root)
    }

    fn mapped(&self, window: u32) -> bool {
        self.0
            .get_window_attributes(window)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|attributes| attributes.map_state == MapState::VIEWABLE)
    }

    /// Where the window's client area sits on the screen.
    fn origin(&self, window: u32) -> (i32, i32) {
        let reply = self
            .0
            .translate_coordinates(window, self.1, 0, 0)
            .unwrap()
            .reply()
            .unwrap();
        (i32::from(reply.dst_x), i32::from(reply.dst_y))
    }

    /// Bottom-to-top `_NET_CLIENT_LIST_STACKING`.
    fn stacking(&self) -> Vec<u32> {
        let atom = self
            .0
            .intern_atom(false, b"_NET_CLIENT_LIST_STACKING")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        self.0
            .get_property(false, self.1, atom, AtomEnum::WINDOW, 0, 4096)
            .unwrap()
            .reply()
            .unwrap()
            .value32()
            .expect("the manager publishes a stacking order")
            .collect()
    }

    /// The stacking order without the docks: the manager keeps a panel in
    /// its own layer above every ordinary window, the HUD included.
    fn stacking_below_docks(&self) -> Vec<u32> {
        let intern = |name: &[u8]| {
            self.0
                .intern_atom(false, name)
                .unwrap()
                .reply()
                .unwrap()
                .atom
        };
        let (kind, dock) = (
            intern(b"_NET_WM_WINDOW_TYPE"),
            intern(b"_NET_WM_WINDOW_TYPE_DOCK"),
        );
        self.stacking()
            .into_iter()
            .filter(|&window| {
                let reply = self
                    .0
                    .get_property(false, window, kind, AtomEnum::ATOM, 0, 16)
                    .unwrap()
                    .reply()
                    .unwrap();
                !reply
                    .value32()
                    .is_some_and(|mut types| types.any(|t| t == dock))
            })
            .collect()
    }

    /// The window with the input focus and the active window the manager names.
    fn focus(&self) -> (u32, Option<u32>) {
        let input = self.0.get_input_focus().unwrap().reply().unwrap().focus;
        let atom = self
            .0
            .intern_atom(false, b"_NET_ACTIVE_WINDOW")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        let active = self
            .0
            .get_property(false, self.1, atom, AtomEnum::WINDOW, 0, 1)
            .unwrap()
            .reply()
            .unwrap();
        (input, active.value32().and_then(|mut ids| ids.next()))
    }

    fn position(&self, window: u32) -> usize {
        self.stacking()
            .iter()
            .position(|entry| *entry == window)
            .expect("the manager manages the window")
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hud_stays_placed_on_top_and_unfocused_across_remaps() {
    if !test_env::require_profile("hud_remap_live", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(remap_scenario);
}

/// GTK stays on the one thread of `gtk4::test_synced`, where this binary's other GTK tests
/// started it; a plain `#[test]` thread may not initialize it again.
fn remap_scenario() {
    gtk4::init().expect("GTK display is available");
    let app = gtk4::Application::builder()
        .application_id("app.tesseratiling.test.hud_remap_live")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>).unwrap();

    let session = tessera_backend_x11::open_traced_session(Arc::new(FakeClock::new()))
        .expect("a live session under the x11 profile");
    let gtk_hud = GtkHud::with_options(
        &app,
        DrawnValues::DEFAULT,
        Duration::from_secs(60),
        &Localizer::with_locale("en"),
    );
    let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(gtk_hud)))));
    let session = Rc::new(session);
    let placer_session = Rc::clone(&session);
    let strategy = HudNotificationStrategy::new(Rc::clone(&hud), || Rect::new(0, 0, 1920, 1080))
        .with_placer(move |window| {
            let target = Rect::new(TARGET.0, TARGET.1, window.width, window.height).unwrap();
            placer_session
                .driver()
                .geometry_request()
                .expect("the geometry facet")
                .request(WindowId::new(window.id), target)
                .expect("the placer moves the HUD");
        });
    let server = Server::open();

    let victim = gtk4::Window::builder().title("victim").build();
    victim.set_default_size(200, 100);
    victim.present();
    support::settle_for(10, Duration::from_millis(10));
    take_keyboard(&victim);

    let hud_id = |hud: &Rc<RefCell<Option<Hud>>>| {
        hud.borrow()
            .as_ref()
            .unwrap()
            .placement()
            .window()
            .map(|w| w.id as u32)
    };
    let announce = |text: &str| {
        let _ = strategy.try_deliver("Tessera", &HudNotice::told(Level::Info, text.to_owned()));
        support::settle_for(60, Duration::from_millis(10));
    };
    let check = |what: &str, expected: Option<(i32, i32)>| -> (i32, i32) {
        let id = hud_id(&hud).expect("the HUD has a window");
        assert!(server.mapped(id), "{what}: the HUD is not mapped");
        let origin = server.origin(id);
        match expected {
            Some(expected) => assert_eq!(origin, expected, "{what}: the HUD moved"),
            None => assert!(
                (origin.0 - TARGET.0).abs() <= FRAME_SLACK
                    && (origin.1 - TARGET.1).abs() <= FRAME_SLACK,
                "{what}: the HUD is at {origin:?}, not where the placer put it ({TARGET:?})"
            ),
        }
        assert_eq!(
            server.stacking_below_docks().last(),
            Some(&id),
            "{what}: the HUD is not on top"
        );
        assert!(victim.is_active(), "{what}: the HUD took the focus");
        origin
    };

    // One announcement: where the placer puts the card.
    announce("Layout: Tall");
    let placed = check("single announcement", None);

    // A window opens over it; two announcements in quick succession follow.
    let cover = gtk4::Window::builder().title("cover").build();
    cover.set_default_size(200, 100);
    cover.present();
    support::settle_for(60, Duration::from_millis(10));
    assert!(server.position(hud_id(&hud).unwrap()) < server.position(xid(&cover)));
    take_keyboard(&victim);
    let _ = strategy.try_deliver(
        "Tessera",
        &HudNotice::told(Level::Info, String::from("Layout: Wide")),
    );
    let _ = strategy.try_deliver(
        "Tessera",
        &HudNotice::told(Level::Info, String::from("Layout: Medium")),
    );
    support::settle_for(60, Duration::from_millis(10));
    check("two quick announcements", Some(placed));

    // One after the auto-hide timeout.
    hud.borrow()
        .as_ref()
        .unwrap()
        .set_timeout(Duration::from_millis(150));
    announce("Layout: Compact");
    let id = hud_id(&hud).unwrap();
    assert!(
        support::wait_until(|| !server.mapped(id)),
        "the HUD hides itself after its timeout"
    );
    hud.borrow()
        .as_ref()
        .unwrap()
        .set_timeout(Duration::from_secs(30));
    take_keyboard(&victim);
    announce("Layout: Grid");
    check("announcement after the timeout", Some(placed));

    hud.borrow().as_ref().unwrap().destroy();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_press_on_the_card_does_not_take_the_focus() {
    if !test_env::require_profile("hud_press_live", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(press_scenario);
}

fn press_scenario() {
    gtk4::init().expect("GTK display is available");
    let app = gtk4::Application::builder()
        .application_id("app.tesseratiling.test.hud_press_live")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>).unwrap();
    let session = tessera_backend_x11::open_traced_session(Arc::new(FakeClock::new()))
        .expect("a live session under the x11 profile");
    let hud = GtkHud::with_options(
        &app,
        DrawnValues::DEFAULT,
        Duration::from_secs(60),
        &Localizer::with_locale("en"),
    );
    let backend: Rc<dyn WindowStacking> = Rc::new(Backend(session));
    hud.set_stacking_slot(Rc::new(RefCell::new(Some(backend))));
    let (pressed, actions) = std::sync::mpsc::channel();
    hud.input()
        .expect("the card hears a press")
        .bind(Arc::new(move |action| {
            let _ = pressed.send(action);
        }));
    hud.place_within(Rect::new(0, 0, 1024, 768).expect("a work area"));
    let server = Server::open();
    let victim = gtk4::Window::builder().title("victim").build();
    victim.set_default_size(200, 100);
    victim.present();
    support::settle_for(10, Duration::from_millis(10));

    // A held press on two cards in a row: the window in use keeps the keyboard.
    let problem = HudNotice::told(Level::Info, "Problem").with_actions(
        NoticeAction {
            label: TextRef::verbatim("Open"),
            action: TrayAction::OpenPreferences,
        },
        None,
        &Localizer::with_locale("en"),
    );
    let display = std::env::var("DISPLAY").expect("the test display");
    for card in ["first card", "second card"] {
        take_keyboard(&victim);
        let before = server.focus();
        hud.show(&Hud::tree(&problem));
        support::settle_for(60, Duration::from_millis(10));
        let id = hud.placement().window().expect("an X11 window").id as u32;
        assert_eq!(server.focus(), before, "{card}: showing it moved the focus");
        // Only the button acts on a press, and the theme sets its size: aim at the button.
        let window = hud.window();
        let button = support::find_typed::<gtk4::Button>(window.upcast_ref())
            .expect("the card has a button");
        let bounds = button.compute_bounds(window).expect("a laid-out button");
        let (inset_x, inset_y) = window.surface_transform();
        let scale = f64::from(window.scale_factor());
        let origin = server.origin(id);
        let x = f64::from(origin.0) + (inset_x + f64::from(bounds.center().x())) * scale;
        let y = f64::from(origin.1) + (inset_y + f64::from(bounds.center().y())) * scale;
        let status = Command::new("xdotool")
            .arg("mousemove")
            .arg((x as i32).to_string())
            .arg((y as i32).to_string())
            .status()
            .expect("xdotool moves the pointer");
        assert!(status.success(), "xdotool mousemove failed");
        support::settle_for(20, Duration::from_millis(10));
        let mut button = common::x11_session::PointerButton::press(&display);
        support::settle_for(40, Duration::from_millis(10));
        let held = server.focus();
        button.release();
        support::settle_for(40, Duration::from_millis(10));
        assert_eq!(held, before, "{card}: the held press took the focus");
        assert_eq!(server.focus(), before, "{card}: the press took the focus");
        assert_eq!(
            actions.try_recv(),
            Ok(TrayAction::OpenPreferences),
            "{card}"
        );
        assert!(!server.mapped(id), "{card}: the pressed card goes away");
    }
    hud.destroy();
}

/// xfwm4 puts a new window where it finds room: the session moves the panel after the map.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shortcuts_panel_goes_where_the_session_places_it() {
    if !test_env::require_profile("panel_place_live", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let runtime = GtkRuntimeAdapter::new(Rc::new(PlainLook));
        tessera_ui::AppLifecycle::register(&runtime).expect("the application registers");
        let session = tessera_backend_x11::open_traced_session(Arc::new(FakeClock::new()))
            .expect("a live session under the x11 profile");
        let localizer = Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&localizer);
        let panel =
            tessera_ui::panel::Panel::build(&model, &localizer, 2, 3, "tall", [10, 132, 255]);
        let moved = Rc::new(std::cell::Cell::new(None));
        let mut controller = tessera_ui::panel::Controller::default();
        let place = {
            let moved = Rc::clone(&moved);
            move |window: tessera_ui::hud::NativeWindow| {
                Box::new(move || {
                    let target =
                        Rect::new(TARGET.0, TARGET.1, window.width, window.height).unwrap();
                    session
                        .driver()
                        .geometry_request()
                        .expect("the geometry facet")
                        .request(WindowId::new(window.id), target)
                        .expect("the session moves the panel");
                    moved.set(Some(window.id as u32));
                }) as Box<dyn FnOnce()>
            }
        };
        controller.update(true, || runtime.create_panel(), || panel.clone(), place);
        support::settle_for(100, Duration::from_millis(10));
        let id = moved
            .get()
            .expect("the panel asks the session for its place");
        let origin = Server::open().origin(id);
        assert!(
            (origin.0 - TARGET.0).abs() <= FRAME_SLACK
                && (origin.1 - TARGET.1).abs() <= FRAME_SLACK,
            "the panel is at {origin:?}, not at {TARGET:?}"
        );
    });
}
