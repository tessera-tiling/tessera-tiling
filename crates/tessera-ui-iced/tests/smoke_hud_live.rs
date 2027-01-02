// SPDX-License-Identifier: GPL-3.0-or-later
//! Live HUD acceptance (iced task 3.3): the real iced daemon shows one card, and after a few
//! seconds, on the daemon's own thread, the window the session gave it is inspected: no
//! frame, above the other windows, never focused, click-through. On X11 a second card has an
//! action: a held press on it leaves the focus where it was. No harness: winit wants the main
//! thread. A session without a display prints `UNRUN` and exits 3; UNRUN is never a pass.

use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudMessage, HudNotice, HudPlacement, HudSurface, NativeWindow};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::hud;
use tessera_ui::{AppLifecycle, HudHost, Timers};
use tessera_ui_iced::IcedRuntime;
use tessera_ui_iced::runtime::IcedRenderer;

/// The case this run reports.
fn scenario() -> &'static str {
    #[cfg(target_os = "linux")]
    if let Some(name) = card_badge::scenario() {
        return name;
    }
    let scenarios: &[&str] = if cfg!(windows) {
        &["card_order", "card_room"]
    } else {
        &[]
    };
    tessera_ui_test_support::report::scenario("smoke_hud_live", scenarios)
}

static REPORT: std::sync::Mutex<
    Option<(tessera_ui_test_support::report::Report, std::time::Instant)>,
> = std::sync::Mutex::new(None);

fn finish_report(outcome: tessera_ui_test_support::report::Outcome<'_>) {
    if let Some((mut report, started)) = REPORT.lock().expect("test report lock").take() {
        report
            .case(scenario(), outcome, started.elapsed())
            .expect("write test report");
    }
}
/// How long the card shows before the check runs: enough for the window to open and be dressed.
const SETTLE: Duration = Duration::from_secs(5);

#[cfg(target_os = "linux")]
#[path = "smoke_hud_live/card_badge.rs"]
mod card_badge;

#[cfg(windows)]
#[path = "smoke_hud_live/card_order.rs"]
mod card_order;
#[cfg(windows)]
#[path = "smoke_hud_live/card_room.rs"]
mod card_room;

fn main() -> ExitCode {
    *REPORT.lock().expect("test report lock") = tessera_ui_test_support::report::Report::from_env(
        "tessera-ui-iced::smoke_hud_live",
        &[scenario()],
    )
    .expect("open test report")
    .map(|report| (report, std::time::Instant::now()));
    #[cfg(target_os = "linux")]
    if let Some(result) = card_badge::requested() {
        return result;
    }
    #[cfg(windows)]
    if let Some(result) = card_order::requested().or_else(card_room::requested) {
        if result == ExitCode::SUCCESS {
            finish_report(tessera_ui_test_support::report::Outcome::Passed);
        } else {
            finish_report(tessera_ui_test_support::report::Outcome::Failed(
                "HUD case failed",
            ));
        }
        return result;
    }
    #[cfg(target_os = "macos")]
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        finish_report(tessera_ui_test_support::report::Outcome::Unrun(
            "needs TESSERA_DISPOSABLE_DESKTOP=1",
        ));
    }
    #[cfg(target_os = "macos")]
    tessera_ui_test_support::test_support::test_env::needs_disposable_desktop("smoke_hud_live");
    #[cfg(target_os = "linux")]
    if wayland::session() {
        return wayland::main();
    }
    let Some(before) = session::before() else {
        finish_report(tessera_ui_test_support::report::Outcome::Unrun(
            "no display session",
        ));
        println!("UNRUN hud_live: no display session");
        return ExitCode::from(3);
    };
    let placement = HudPlacement::WindowManager(NativeWindow {
        id: 0,
        width: 0,
        height: 0,
    });
    show(
        placement,
        Box::new(move |_runtime, _surface| {
            let checks = session::checks(&before);
            #[cfg(target_os = "linux")]
            session::press(_runtime, _surface, before, checks);
            #[cfg(not(target_os = "linux"))]
            std::process::exit(report(&checks));
        }),
    )
}

type AfterShown = Box<dyn FnOnce(&IcedRuntime, &dyn HudSurface)>;

/// Shows one card through the real daemon and runs `after` on the daemon's thread once the
/// window had time to open and be dressed. Only returns when the daemon fails.
fn show(placement: HudPlacement, after: AfterShown) -> ExitCode {
    let runtime = Rc::new(IcedRuntime::new(IcedRenderer::Wgpu, placement));
    let localizer = Arc::new(Localizer::with_locale("en"));
    let surface: Rc<dyn HudSurface> = Rc::from(runtime.create_hud(
        Duration::from_secs(60),
        Arc::clone(&localizer),
        DrawnValues::DEFAULT,
    ));
    let notice = HudNotice::new(HudMessage::WindowCount(3), &localizer);
    surface.place_within(Rect::new(0, 0, 1024, 768).expect("work area"));
    surface.show(&hud(&notice));
    let shown = Rc::clone(&surface);
    let running = Rc::clone(&runtime);
    runtime.once_after(SETTLE, Box::new(move || after(&running, &*shown)));
    let code = runtime.run(&[]);
    finish_report(tessera_ui_test_support::report::Outcome::Failed(
        "the daemon exited before the check ran",
    ));
    println!("FAIL hud_live: the daemon exited ({code}) before the check ran");
    ExitCode::FAILURE
}

/// Prints one line per check and the exit code the run ends with.
fn report(checks: &[(&str, bool)]) -> i32 {
    let failed = checks.iter().filter(|(_, ok)| !ok).count();
    for (name, ok) in checks {
        println!("{} hud_live: {name}", if *ok { "PASS" } else { "FAIL" });
    }
    println!("hud_live: {} checks, {failed} failed", checks.len());
    if let Some((name, _)) = checks.iter().find(|(_, ok)| !ok) {
        finish_report(tessera_ui_test_support::report::Outcome::Failed(name));
    } else {
        finish_report(tessera_ui_test_support::report::Outcome::Passed);
    }
    i32::from(failed != 0)
}

/// The Wayland session: the card is a wlr-layer-shell surface (placement `Surface`). A client
/// cannot list another client's surfaces, so the run is judged from the protocol traffic the
/// card's own process exchanged with the compositor (`WAYLAND_DEBUG`).
#[cfg(target_os = "linux")]
mod wayland {
    use std::process::{Command, ExitCode};

    use tessera_ui::hud::{HudPlacement, session_placement};
    use tessera_ui::{Platform, UiSessionFacts};

    pub fn session() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
            && std::env::var("XDG_SESSION_TYPE")
                .ok()
                .is_none_or(|kind| kind != "x11")
    }

    /// Where the HUD goes on this session.
    fn placement() -> HudPlacement {
        // The runner names the desktop its compositor belongs to (`--desktop=KDE`); a login
        // session has it in `XDG_CURRENT_DESKTOP`.
        let desktop = std::env::args()
            .find_map(|arg| arg.strip_prefix("--desktop=").map(str::to_owned))
            .or_else(|| std::env::var("XDG_CURRENT_DESKTOP").ok());
        session_placement(
            &UiSessionFacts::new(Platform::Linux)
                .with_desktop(desktop.as_deref())
                .with_session_type(Some("wayland")),
        )
    }

    pub fn main() -> ExitCode {
        if std::env::var_os("WAYLAND_DEBUG").is_some() {
            // The traced child: show the card, then leave.
            super::finish_report(tessera_ui_test_support::report::Outcome::Unrun(
                "trace child does not check the result",
            ));
            return super::show(placement(), Box::new(|_, _| std::process::exit(0)));
        }
        let exe = std::env::current_exe().expect("this test binary");
        let child = Command::new(exe)
            .args(std::env::args().skip(1))
            .env("WAYLAND_DEBUG", "1")
            .env_remove("TESSERA_TEST_REPORT")
            .output()
            .expect("the traced child starts");
        let trace = String::from_utf8_lossy(&child.stderr);
        let code = super::report(&checks(&trace, child.status.success(), placement()));
        ExitCode::from(code as u8)
    }

    /// The first line at or after `from` holding every one of `needles`.
    fn find(lines: &[&str], from: usize, needles: &[&str]) -> Option<usize> {
        (from..lines.len()).find(|&at| needles.iter().all(|needle| lines[at].contains(needle)))
    }

    pub fn checks(
        trace: &str,
        clean_exit: bool,
        placement: HudPlacement,
    ) -> Vec<(&'static str, bool)> {
        let lines: Vec<&str> = trace.lines().collect();
        if placement != HudPlacement::Surface {
            // GNOME Wayland: no wlr-layer-shell, so `Unsupported` is the honest placement.
            let advertised = find(
                &lines,
                0,
                &["wl_registry", ".global(", "zwlr_layer_shell_v1"],
            );
            return vec![
                (
                    "the HUD placement is Unsupported and the compositor offers no wlr-layer-shell",
                    placement == HudPlacement::Unsupported && advertised.is_none(),
                ),
                ("the traced run ended cleanly", clean_exit),
            ];
        }
        let get = find(
            &lines,
            0,
            &["-> zwlr_layer_shell_v1", ".get_layer_surface("],
        );
        let configured =
            get.and_then(|at| find(&lines, at, &["zwlr_layer_surface_v1", ".configure("]));
        let acked = configured
            .and_then(|at| find(&lines, at, &["-> zwlr_layer_surface_v1", ".ack_configure("]));
        let drawn = acked.and_then(|at| find(&lines, at, &["-> wl_surface", ".attach("]));
        vec![
            (
                "the compositor offers wlr-layer-shell and the card asks for a layer surface",
                get.is_some(),
            ),
            (
                "the surface is on the overlay layer, named tessera-hud",
                get.is_some_and(|at| lines[at].contains(", 3, \"tessera-hud\")")),
            ),
            ("the compositor configured it", configured.is_some()),
            ("the card acknowledged the configure", acked.is_some()),
            (
                "the card drew a buffer after the configure",
                drawn.is_some(),
            ),
            (
                "it never asks for the keyboard: interactivity none",
                lines
                    .iter()
                    .filter(|line| line.contains(".set_keyboard_interactivity("))
                    .all(|line| line.contains("(0)")),
            ),
            (
                "it never got the keyboard focus",
                find(&lines, 0, &["wl_keyboard", ".enter("]).is_none(),
            ),
            (
                "its input region is set (empty: click-through)",
                find(&lines, 0, &["-> wl_surface", ".set_input_region("]).is_some(),
            ),
            ("the traced run ended cleanly", clean_exit),
        ]
    }
}

#[cfg(target_os = "linux")]
mod session {
    use std::sync::Arc;

    use tessera_ui::Timers as _;
    use tessera_ui::hud::HudSurface;
    use tessera_ui::tray::TrayAction;
    use tessera_ui::working_set::{Card, CardEvent};
    use tessera_ui_iced::IcedRuntime;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::Event;
    use x11rb::protocol::shape::{ConnectionExt as _, SK};
    use x11rb::protocol::xproto::{
        ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, MapState, StackMode,
        Window, WindowClass,
    };
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    /// An ordinary client window the card must stay above, and the input focus with it open.
    pub struct Before {
        /// Held open: the client window dies with its connection.
        _conn: RustConnection,
        client: Window,
        focus: Window,
    }

    pub fn before() -> Option<Before> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[screen].root;
        let client = conn.generate_id().ok()?;
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            client,
            root,
            40,
            40,
            300,
            200,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new(),
        )
        .ok()?;
        conn.map_window(client).ok()?;
        conn.flush().ok()?;
        // The window manager frames and focuses the client; the baseline is what it settled on.
        std::thread::sleep(std::time::Duration::from_secs(1));
        let focus = conn.get_input_focus().ok()?.reply().ok()?.focus;
        Some(Before {
            _conn: conn,
            client,
            focus,
        })
    }

    /// Shows a card with an action and holds the pointer button on it, from a thread of its own so
    /// the daemon goes on drawing. Ends the run with `checks` and what the press did, on the
    /// daemon's own thread: an exit from another one takes the graphics driver away while it draws.
    pub fn press(
        runtime: &IcedRuntime,
        surface: &dyn HudSurface,
        before: Before,
        mut checks: Vec<(&'static str, bool)>,
    ) {
        let progress = Card {
            title: "Desk".into(),
            placed: 0,
            total: 1,
            lines: vec![],
            action: Some("Cancel".into()),
            close: None,
            speak: true,
        };
        let (pressed, actions) = std::sync::mpsc::channel();
        let input = surface.input().expect("the card hears a press");
        input.bind(Arc::new(move |action| {
            let _ = pressed.send(action);
        }));
        surface.show(&progress.tree());
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            std::thread::sleep(super::SETTLE);
            checks.extend(held_press(&before));
            checks.push((
                "the press runs the action",
                actions.recv_timeout(super::SETTLE)
                    == Ok(TrayAction::SessionCard(CardEvent::Cancel)),
            ));
            let _ = done.send(checks);
        });
        runtime.every(
            std::time::Duration::from_millis(50),
            Box::new(move || {
                if let Ok(checks) = finished.try_recv() {
                    std::process::exit(super::report(&checks));
                }
                true
            }),
        );
    }

    fn held_press(before: &Before) -> Vec<(&'static str, bool)> {
        let (conn, screen) = x11rb::connect(None).expect("the X server answers");
        let root = conn.setup().roots[screen].root;
        let atom = |name: &[u8]| conn.intern_atom(false, name).unwrap().reply().unwrap().atom;
        let Some(card) = find(&conn, root, atom(b"_NET_WM_NAME"), atom(b"UTF8_STRING")) else {
            return vec![("a card with an action shows", false)];
        };
        let size = conn.get_geometry(card).unwrap().reply().unwrap();
        let origin = conn.translate_coordinates(card, root, 0, 0);
        let origin = origin.unwrap().reply().unwrap();
        // The clear room of the window is no part of its input shape: a press there goes below.
        let shape = conn.shape_get_rectangles(card, SK::INPUT);
        let shape = shape.unwrap().reply().unwrap().rectangles;
        let [taken] = shape[..] else {
            println!("DETAIL hud_live: input shape {shape:?}");
            return vec![("the card alone takes a press", false)];
        };
        let compositor = atom(format!("_NET_WM_CM_S{screen}").as_bytes());
        let compositor = conn.get_selection_owner(compositor).unwrap();
        let clear = compositor.reply().unwrap().owner != x11rb::NONE;
        println!("DETAIL hud_live: window {size:?} takes {taken:?}, compositor {clear}");
        let alone = (taken.x > 0 && taken.y > 0) == clear
            && (taken.width < size.width && taken.height < size.height) == clear;
        let xdotool = |args: &[&str]| {
            let status = std::process::Command::new("xdotool").args(args).status();
            assert!(status.expect("xdotool runs").success(), "xdotool {args:?}");
            std::thread::sleep(std::time::Duration::from_millis(400));
        };
        let card_style = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.hud;
        let inset = card_style.padding_bottom + card_style.title_font_size + 6;
        // The label of the button is longer than the title, so the button reaches the right padding.
        let aside = card_style.padding_right + card_style.title_font_size;
        // A window right under the card, which counts the clicks that reach it.
        let ground = conn.generate_id().unwrap();
        let screen = &conn.setup().roots[screen];
        let look = CreateWindowAux::new()
            .override_redirect(1)
            .background_pixel(screen.white_pixel)
            .event_mask(EventMask::BUTTON_PRESS);
        let (wide, high) = (screen.width_in_pixels, screen.height_in_pixels);
        let class = WindowClass::INPUT_OUTPUT;
        conn.create_window(0, ground, root, 0, 0, wide, high, 0, class, 0, &look)
            .unwrap();
        let under = ConfigureWindowAux::new()
            .sibling(card)
            .stack_mode(StackMode::BELOW);
        conn.configure_window(ground, &under).unwrap();
        conn.map_window(ground).unwrap();
        conn.sync().unwrap();
        let (left, top) = (origin.dst_x + taken.x, origin.dst_y + taken.y);
        let click = |x: i16, y: i16| {
            xdotool(&["mousemove", &x.to_string(), &y.to_string()]);
            xdotool(&["click", "1"]);
            conn.sync().unwrap();
            std::iter::from_fn(|| conn.poll_for_event().unwrap())
                .any(|event| matches!(event, Event::ButtonPress(_)))
        };
        let above = click(left + taken.width as i16 / 2, top - 5);
        let beside = click(left - 5, top + taken.height as i16 / 2);
        let badge = click(left + 30, top - 8);
        let kept = !click(left + 5, top + taken.height as i16 / 2);
        let focus = || conn.get_input_focus().unwrap().reply().unwrap().focus;
        xdotool(&[
            "mousemove",
            &(i32::from(origin.dst_x + taken.x) + i32::from(taken.width) - aside as i32)
                .to_string(),
            &(i32::from(origin.dst_y + taken.y) + i32::from(taken.height) - inset as i32)
                .to_string(),
        ]);
        xdotool(&["mousedown", "1"]);
        let held = focus();
        xdotool(&["mouseup", "1"]);
        vec![
            ("a card with an action shows", true),
            ("the card alone takes a press, not its clear room", alone),
            ("a click above the card reaches the window below", above),
            ("a click beside the card reaches the window below", beside),
            (
                "a click on the badge above the edge reaches the window below",
                badge,
            ),
            ("a click on the card does not", kept),
            (
                "a held press leaves the input focus where it was",
                held == before.focus,
            ),
            (
                "the released press leaves the input focus where it was",
                focus() == before.focus,
            ),
        ]
    }

    fn find(conn: &RustConnection, parent: Window, net_name: u32, utf8: u32) -> Option<Window> {
        for child in conn.query_tree(parent).ok()?.reply().ok()?.children {
            let name = conn
                .get_property(false, child, net_name, utf8, 0, 64)
                .ok()
                .and_then(|reply| reply.reply().ok());
            if name.is_some_and(|reply| reply.value == b"Tessera HUD") {
                return Some(child);
            }
            if let Some(found) = find(conn, child, net_name, utf8) {
                return Some(found);
            }
        }
        None
    }

    pub fn checks(before: &Before) -> Vec<(&'static str, bool)> {
        let Ok((conn, screen)) = x11rb::connect(None) else {
            return vec![("the X server answers", false)];
        };
        let root = conn.setup().roots[screen].root;
        let atom = |name: &[u8]| conn.intern_atom(false, name).unwrap().reply().unwrap().atom;
        let (net_name, utf8) = (atom(b"_NET_WM_NAME"), atom(b"UTF8_STRING"));
        let Some(hud) = find(&conn, root, net_name, utf8) else {
            return vec![("a window titled \"Tessera HUD\" exists", false)];
        };
        let attributes = conn.get_window_attributes(hud).unwrap().reply().unwrap();
        let input_shape = conn
            .shape_get_rectangles(hud, SK::INPUT)
            .unwrap()
            .reply()
            .unwrap();
        let top_level = conn.query_tree(root).unwrap().reply().unwrap().children;
        // The client sits in a frame the window manager made: the frame is the root's child.
        let frame = conn
            .query_tree(before.client)
            .unwrap()
            .reply()
            .unwrap()
            .parent;
        let rank = |window: Window| top_level.iter().position(|w| *w == window);
        // A managed window sits in a frame the window manager made: its parent is not the root.
        let parent = conn.query_tree(hud).unwrap().reply().unwrap().parent;
        let focus = conn.get_input_focus().unwrap().reply().unwrap().focus;
        println!(
            "DETAIL hud_live: input shape {:?} ordering {:?}",
            input_shape.rectangles, input_shape.ordering
        );
        vec![
            ("a window titled \"Tessera HUD\" exists", true),
            ("it is mapped", attributes.map_state == MapState::VIEWABLE),
            (
                "the window manager does not manage it: override-redirect, no frame, no focus",
                attributes.override_redirect && parent == root,
            ),
            (
                "its input shape is empty: a click reaches the window below",
                input_shape.rectangles.is_empty(),
            ),
            (
                "it is stacked above an ordinary client window",
                rank(hud) > rank(frame),
            ),
            (
                "the input focus did not move",
                focus == before.focus && focus != hud,
            ),
        ]
    }
}

#[cfg(target_os = "windows")]
mod session {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GWL_EXSTYLE, GWL_STYLE, GetForegroundWindow, GetWindowLongPtrW,
        IsWindowVisible, WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT,
    };
    use windows::core::PCWSTR;

    /// The foreground window before the card shows.
    pub struct Before(isize);

    pub fn before() -> Option<Before> {
        // SAFETY: no argument; the call only reads the session's foreground window.
        Some(Before(unsafe { GetForegroundWindow() }.0 as isize))
    }

    pub fn checks(before: &Before) -> Vec<(&'static str, bool)> {
        let title: Vec<u16> = "Tessera HUD\0".encode_utf16().collect();
        // SAFETY: `title` is valid NUL-terminated UTF-16 and no other pointer is passed.
        let Ok(hud) = (unsafe { FindWindowW(None, PCWSTR(title.as_ptr())) }) else {
            return vec![("a window titled \"Tessera HUD\" exists", false)];
        };
        // SAFETY: `hud` is the window `FindWindowW` just returned.
        let (style, ex_style, visible, foreground) = unsafe {
            (
                GetWindowLongPtrW(hud, GWL_STYLE) as u32,
                GetWindowLongPtrW(hud, GWL_EXSTYLE) as u32,
                IsWindowVisible(hud).as_bool(),
                GetForegroundWindow(),
            )
        };
        println!(
            "DETAIL hud_live: style={style:#x} ex_style={ex_style:#x} foreground={:#x} before={:#x} hud={:#x}",
            foreground.0 as isize, before.0, hud.0 as isize
        );
        let has = |bit: u32| ex_style & bit != 0;
        vec![
            ("a window titled \"Tessera HUD\" exists", true),
            ("it is visible", visible),
            (
                "it has no title bar or frame",
                style & WS_CAPTION.0 != WS_CAPTION.0,
            ),
            (
                "it never activates (WS_EX_NOACTIVATE)",
                has(WS_EX_NOACTIVATE.0),
            ),
            (
                "it is click-through (WS_EX_TRANSPARENT)",
                has(WS_EX_TRANSPARENT.0),
            ),
            (
                "it stays out of the taskbar (WS_EX_TOOLWINDOW)",
                has(WS_EX_TOOLWINDOW.0),
            ),
            ("it is topmost (WS_EX_TOPMOST)", has(WS_EX_TOPMOST.0)),
            (
                "the foreground window did not move to it",
                foreground != hud && foreground.0 as isize == before.0,
            ),
        ]
    }
}

#[cfg(target_os = "macos")]
mod session {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSFloatingWindowLevel, NSWindowStyleMask};

    pub struct Before;

    pub fn before() -> Option<Before> {
        Some(Before)
    }

    /// Runs on the daemon's thread, the main thread, so AppKit may be asked.
    pub fn checks(_before: &Before) -> Vec<(&'static str, bool)> {
        let Some(mtm) = MainThreadMarker::new() else {
            return vec![("the check runs on the main thread", false)];
        };
        let windows = NSApplication::sharedApplication(mtm).windows();
        let Some(hud) = windows
            .iter()
            .find(|w| w.title().to_string() == "Tessera HUD")
        else {
            return vec![("a window titled \"Tessera HUD\" exists", false)];
        };
        vec![
            ("a window titled \"Tessera HUD\" exists", true),
            ("it is visible", hud.isVisible()),
            (
                "it has no title bar",
                !hud.styleMask().contains(NSWindowStyleMask::Titled),
            ),
            (
                "it is click-through (ignores mouse events)",
                hud.ignoresMouseEvents(),
            ),
            (
                "the application is not active: the keyboard stays where it was",
                !NSApplication::sharedApplication(mtm).isActive(),
            ),
            (
                "it is above normal windows",
                hud.level() >= NSFloatingWindowLevel,
            ),
            ("it is not the key window", !hud.isKeyWindow()),
            (
                "its badge stands over it in a window that takes no click",
                hud.childWindows().is_some_and(|all| {
                    all.count() == 1 && all.iter().all(|badge| badge.ignoresMouseEvents())
                }),
            ),
        ]
    }
}
