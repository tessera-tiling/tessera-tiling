// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt in with `--ignored pro_withdrawal`, on a private X11 display with a window manager. Pro
//! ends on a Pro page while a window of another process stands in front: the input focus, the
//! active window and the stacking order stay as they were. The page that shows after it and the
//! row that has the focus are not on the X server: `pro_pages_follow_the_license_in_an_open_window`
//! checks those.

use std::cell::{Cell, RefCell};
use std::process::{Child, Command, ExitCode};
use std::rc::Rc;
use std::time::{Duration, Instant};

use tessera_i18n::Localizer;
use tessera_ui::application::ICED_PANE_TITLE;
use tessera_ui::hud::{HudPlacement, NativeWindow};
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::{
    ActionBus, AppLifecycle, PREFERENCES_RELOADED_ACTION, PreferencesHost, PreferencesModel, Timers,
};
use tessera_ui_iced::IcedRuntime;
use tessera_ui_iced::runtime::IcedRenderer;
use tessera_ui_test_support::report::Outcome;
use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
use tessera_ui_test_support::test_support::test_env::needs_disposable_desktop;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

const OTHER_TITLE: &str = "Focus check";
/// Between two looks at the X server.
const LOOK: Duration = Duration::from_millis(200);
/// Long enough for a window that comes forward to be there.
const SETTLE: Duration = Duration::from_secs(2);
const LIMIT: Duration = Duration::from_secs(60);

pub(super) fn requested() -> Option<ExitCode> {
    std::env::args()
        .skip(1)
        .eq(["--ignored", "pro_withdrawal"])
        .then(run)
}

/// The X server as the window manager keeps it.
struct Desktop {
    conn: RustConnection,
    root: Window,
}

/// What a window that comes forward changes.
#[derive(Debug, PartialEq)]
struct Seen {
    active: Option<Window>,
    focus: Window,
    /// The windows from the lowest to the highest.
    stacking: Vec<Window>,
}

impl Desktop {
    fn open() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[screen].root;
        let desktop = Self { conn, root };
        let managed = !desktop.windows(b"_NET_SUPPORTING_WM_CHECK").is_empty();
        managed.then_some(desktop)
    }

    /// The windows that the property `name` of the root window lists.
    fn windows(&self, name: &[u8]) -> Vec<Window> {
        let atom = self.conn.intern_atom(false, name).unwrap().reply();
        let list = self
            .conn
            .get_property(
                false,
                self.root,
                atom.unwrap().atom,
                AtomEnum::WINDOW,
                0,
                1024,
            )
            .unwrap()
            .reply()
            .unwrap();
        list.value32().into_iter().flatten().collect()
    }

    fn look(&self) -> Seen {
        let active = self.windows(b"_NET_ACTIVE_WINDOW");
        Seen {
            active: active.first().copied(),
            focus: self.conn.get_input_focus().unwrap().reply().unwrap().focus,
            stacking: self.windows(b"_NET_CLIENT_LIST_STACKING"),
        }
    }

    /// The place in `seen` of the window called `title`; a window can go between two questions.
    fn place(&self, seen: &Seen, title: &str) -> Option<usize> {
        seen.stacking.iter().position(|&window| {
            self.conn
                .get_property(false, window, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 64)
                .ok()
                .and_then(|name| name.reply().ok())
                .is_some_and(|name| name.value == title.as_bytes())
        })
    }

    /// Whether the window of the other process is active and stands over Preferences.
    fn covered(&self, seen: &Seen) -> bool {
        let other = self.place(seen, OTHER_TITLE);
        other.is_some_and(|at| seen.active == Some(seen.stacking[at]))
            && self
                .place(seen, ICED_PANE_TITLE)
                .is_some_and(|preferences| Some(preferences) < other)
    }
}

enum Step {
    /// Preferences opens.
    Opening,
    /// The window of the other process comes to the front.
    Covering(Child, Option<Seen>),
    /// Pro ended at this time.
    Withdrawn(Child, Seen, Instant),
}

fn unrun(reason: &str) -> ExitCode {
    super::finish_report(Outcome::Unrun(reason));
    println!("UNRUN pro_withdrawal: {reason}");
    ExitCode::from(3)
}

/// Ends the run, and the other process before it.
fn end(mut other: Child, outcome: Result<(), String>) -> ! {
    let _ = other.kill();
    let _ = other.wait();
    let failed = outcome.is_err();
    match outcome {
        Ok(()) => {
            super::finish_report(Outcome::Passed);
            println!("PASS pro_withdrawal: Preferences stayed behind the other window");
        }
        Err(reason) => {
            super::finish_report(Outcome::Failed(&reason));
            println!("FAIL pro_withdrawal: {reason}");
        }
    }
    std::process::exit(i32::from(failed))
}

fn run() -> ExitCode {
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        super::finish_report(Outcome::Unrun("needs TESSERA_DISPOSABLE_DESKTOP=1"));
    }
    needs_disposable_desktop("pro_withdrawal");
    if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty()) {
        return unrun("a Wayland client cannot see the windows of another one");
    }
    let Some(desktop) = Desktop::open() else {
        return unrun("no X11 display with a window manager");
    };

    let sections = register();
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    let sync = update(&mut model, true)[1].0;
    let held = Rc::new(RefCell::new(model.clone()));
    let read = Rc::new(Cell::new(0_usize));
    let runtime = Rc::new(IcedRuntime::new(
        IcedRenderer::Software,
        HudPlacement::WindowManager(NativeWindow {
            id: 0,
            width: 0,
            height: 0,
        }),
    ));
    runtime.set_sections(sections);
    runtime.configure_preferences(
        model,
        Rc::new({
            let (held, read) = (Rc::clone(&held), Rc::clone(&read));
            move || {
                read.set(read.get() + 1);
                held.borrow().clone()
            }
        }),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    runtime.once_after(
        Duration::from_secs(1),
        Box::new({
            let runtime = Rc::clone(&runtime);
            move || runtime.activate_action(&preferences_page_action(sync))
        }),
    );

    let started = Instant::now();
    let mut step = Step::Opening;
    let app = Rc::clone(&runtime);
    runtime.every(
        LOOK,
        Box::new(move || {
            let late = started.elapsed() > LIMIT;
            let seen = desktop.look();
            step = match std::mem::replace(&mut step, Step::Opening) {
                Step::Opening if desktop.place(&seen, ICED_PANE_TITLE).is_some() => {
                    let xterm = Command::new("xterm").args(["-T", OTHER_TITLE]).spawn();
                    match xterm {
                        Ok(other) => Step::Covering(other, None),
                        Err(error) => {
                            unrun(&format!("xterm does not start: {error}"));
                            std::process::exit(3)
                        }
                    }
                }
                Step::Opening => {
                    if late {
                        super::finish_report(Outcome::Failed("Preferences did not open"));
                        println!("FAIL pro_withdrawal: Preferences did not open");
                        std::process::exit(1)
                    }
                    Step::Opening
                }
                Step::Covering(other, last) if desktop.covered(&seen) => {
                    // The same twice: the window manager is done with the new window.
                    if last.as_ref() == Some(&seen) {
                        update(&mut held.borrow_mut(), false);
                        read.set(0);
                        app.activate_action(PREFERENCES_RELOADED_ACTION);
                        Step::Withdrawn(other, seen, Instant::now())
                    } else {
                        Step::Covering(other, Some(seen))
                    }
                }
                Step::Covering(mut other, _) => {
                    if late {
                        let _ = other.kill();
                        let _ = other.wait();
                        unrun("the window of the other process did not come to the front");
                        std::process::exit(3)
                    }
                    Step::Covering(other, None)
                }
                Step::Withdrawn(other, before, at) if at.elapsed() >= SETTLE => {
                    let outcome = if read.get() == 0 {
                        Err("the window did not read the session again".to_owned())
                    } else if seen == before {
                        Ok(())
                    } else {
                        Err(format!("the desktop changed from {before:?} to {seen:?}"))
                    };
                    end(other, outcome)
                }
                waiting @ Step::Withdrawn(..) => waiting,
            };
            true
        }),
    );
    let code = runtime.run(&[]);
    super::finish_report(Outcome::Failed("the daemon exited before the check ran"));
    println!("FAIL pro_withdrawal: the daemon exited ({code}) before the check ran");
    ExitCode::FAILURE
}
