// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The preferences window opens at the width of its `WindowSpec` on a display that holds it and
//! at the width of the monitor on a narrower one.
//!
//! The display of a process is fixed once GTK is up, so the narrow case runs in a child of this
//! test binary on a private X display 1000 px wide. Run under the virtual display:
//! the `x11` live session runs `cargo nextest run --locked --run-ignored all -p tessera-ui-adwaita --test preferences_adaptive_width`.

#[path = "../support/child.rs"]
mod child;
#[path = "../support/adaptive_width.rs"]
mod support;

use std::ffi::OsStr;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use gtk4::prelude::*;
use support::{DISPLAY_PROFILES, OpenPreferences, adwaita_look, settle_until};
use tessera_ui::toolkit::layout::WindowSpec;

use support::test_env;

const TEST: &str = "the_window_opens_at_the_adaptive_width_of_its_display";
/// Set in the child: the width in px of the narrow display it was started on.
const NARROW_DISPLAY: &str = "TESSERA_ADAPTIVE_WIDTH_NARROW_DISPLAY";
const NARROW_PX: i32 = 1000;

fn narrow_output_error(width: i32) -> Option<String> {
    (width != NARROW_PX).then(|| format!("requested {NARROW_PX} px, got {width} px"))
}

/// The width in px of the first monitor of the default display.
fn monitor_width() -> i32 {
    gtk4::gdk::Display::default()
        .and_then(|display| display.monitors().item(0))
        .and_then(|monitor| monitor.downcast::<gtk4::gdk::Monitor>().ok())
        .expect("the display has a monitor")
        .geometry()
        .width()
}

/// Opens the window on the default display and checks it asks for, and gets, the width the
/// display allows: the width of the spec on a display that holds it, the width of the monitor
/// (`NARROW_PX`) on the narrow one.
fn opens_on_display(narrow: bool) {
    crate::support::synced(move || {
        gtk4::init().expect("GTK display is available");
        if !support::libadwaita_or_unrun(TEST) {
            return;
        }
        let spec = WindowSpec::PREFERENCES.width() as i32;
        let monitor = monitor_width();
        let expected = if narrow {
            if let Some(reason) = narrow_output_error(monitor) {
                test_env::unrun(TEST, "a narrow X output", &reason);
                return;
            }
            NARROW_PX
        } else {
            assert!(
                monitor >= spec,
                "the display holds the window: {monitor} px"
            );
            spec
        };
        let open = OpenPreferences::builder(adwaita_look())
            .id(&format!("adaptive_width_{monitor}"))
            .open();
        let window = &open.window;
        settle_until("the window to be mapped", || {
            window.is_mapped() && window.width() > 0
        });
        // The window never outgrows the monitor, margin included: on the narrow display the content
        // is the monitor less the margin on both sides.
        let (margin, _) = window.surface_transform();
        // Without a compositor the request holds the client shadow on both sides around the
        // content the spec fixes; with one the shadow lies outside the request. On the narrow
        // display that shadow is already inside the monitor's width.
        let composited = WidgetExt::display(window).is_composited();
        let requested = if narrow || composited {
            expected
        } else {
            expected + 2 * margin as i32
        };
        assert_eq!(window.size_request().0, requested, "the width it asks for");
        let content = if narrow {
            expected - 2 * margin as i32
        } else {
            expected
        };
        settle_until("the opening width", || window.width() == content);
    });
}

/// A private X server, stopped when dropped.
struct Server {
    process: Child,
    display: String,
}

impl Server {
    // Xvfb 26.1 can report 1280x1024 regardless of -screen. Use the dummy
    // driver and private seat of the x11-dummy harness when available.
    fn dummy(dir: &std::path::Path) -> Option<Self> {
        let xorg = ["/usr/lib/Xorg", "/usr/lib/xorg/Xorg"]
            .into_iter()
            .find(|path| std::path::Path::new(path).is_file())?;
        let config = dir.join("dummy.conf");
        std::fs::write(&config, include_str!("narrow-display.conf")).ok()?;
        let server = Self::spawn(
            // The server leaves the process group of the test, so it must end with the test itself.
            Command::new("setsid")
                .args(["setpriv", "--pdeathsig", "KILL"])
                .arg(xorg)
                .arg("-config")
                .arg(config)
                .arg("-configdir")
                .arg(dir)
                .args(["-seat", "seat-tessera", "-novtswitch", "-sharevts"])
                .arg("-logfile")
                .arg(dir.join("Xorg.log")),
        )?;
        let randr = |args: &[&str]| {
            Command::new("xrandr")
                .env("DISPLAY", &server.display)
                .args(args)
                .status()
                .is_ok_and(|status| status.success())
        };
        // 60 Hz with 1280 pixels per line and 930 lines including blanking.
        if randr(&[
            "--newmode",
            "T1000",
            "71.424",
            "1000",
            "1048",
            "1152",
            "1280",
            "900",
            "903",
            "909",
            "930",
        ]) && randr(&["--addmode", "DUMMY0", "T1000"])
            && randr(&["--output", "DUMMY0", "--mode", "T1000", "--primary"])
        {
            Some(server)
        } else {
            None
        }
    }

    fn xvfb() -> Option<Self> {
        Self::spawn(
            Command::new("Xvfb")
                .args(["-screen", "0"])
                .arg(format!("{NARROW_PX}x900x24")),
        )
    }

    fn spawn(command: &mut Command) -> Option<Self> {
        command.args(["-noreset", "-nolisten", "tcp", "-displayfd", "1"]);
        let server = Self::launch(command)?;
        if server.display == ":0" {
            // Hold :0 while the server chooses another free number.
            return Self::launch(command).filter(|next| next.display != ":0");
        }
        Some(server)
    }

    fn launch(command: &mut Command) -> Option<Self> {
        let mut process = command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let Some(stdout) = process.stdout.take() else {
            let _ = process.kill();
            let _ = process.wait();
            return None;
        };
        let mut line = String::new();
        if BufReader::new(stdout).read_line(&mut line).is_ok()
            && let Ok(number) = line.trim().parse::<u32>()
        {
            return Some(Self {
                process,
                display: format!(":{number}"),
            });
        }
        let _ = process.kill();
        let _ = process.wait();
        None
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Runs this test again on a `NARROW_PX` px display and fails when that run fails.
fn on_a_narrow_display() {
    let dir = tempfile::tempdir().ok();
    let Some(server) = dir
        .as_ref()
        .and_then(|d| Server::dummy(d.path()))
        .or_else(Server::xvfb)
    else {
        drop(dir);
        test_env::unrun(
            TEST,
            "Xorg dummy or Xvfb",
            "no private X server for the narrow display",
        );
        return;
    };
    assert_ne!(server.display, ":0", "never the user's display");
    let display = server.display.clone();
    child::run_in_child_checked(
        TEST,
        &[
            ("DISPLAY", OsStr::new(&display)),
            (NARROW_DISPLAY, OsStr::new(&NARROW_PX.to_string())),
            ("GDK_BACKEND", OsStr::new("x11")),
            ("GDK_SCALE", OsStr::new("1")),
        ],
        |output| {
            use std::io::Write;
            use tessera_ui_test_support::test_support::test_env::EXIT_UNRUN;

            // process::exit bypasses destructors, so reap the private server first.
            drop(server);
            drop(dir);
            if output.status.code() == Some(EXIT_UNRUN) {
                let _ = std::io::stderr().write_all(&output.stderr);
                std::process::exit(EXIT_UNRUN);
            }
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_opens_at_the_adaptive_width_of_its_display() {
    if !test_env::require_profile(TEST, DISPLAY_PROFILES) {
        return;
    }
    if std::env::var(NARROW_DISPLAY).is_ok() {
        opens_on_display(true);
        return;
    }
    opens_on_display(false);
    on_a_narrow_display();
}

#[test]
fn only_the_requested_output_can_exercise_the_narrow_window() {
    assert_eq!(narrow_output_error(1000), None);
    for width in [1280, 999] {
        assert_eq!(
            narrow_output_error(width),
            Some(format!("requested 1000 px, got {width} px"))
        );
    }
}
