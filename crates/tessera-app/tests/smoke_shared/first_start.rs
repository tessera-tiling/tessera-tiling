// SPDX-License-Identifier: GPL-3.0-or-later
use std::{
    path::Path,
    process::{Child, Command},
    time::{Duration, Instant},
};
use tessera_core::geometry::Rect;

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = Command::new("kill")
                .args(["-TERM", &self.0.id().to_string()])
                .status();
            let limit = Instant::now() + Duration::from_secs(5);
            while Instant::now() < limit {
                if self.0.try_wait().ok().flatten().is_some() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn until(step: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "first-start transition timed out: {step}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Presses a key with the virtual keyboard of Mutter.
const KEYPRESS: &str =
    include_str!("../../../../.github/workflows/containers/gnome-session/keypress.py");

/// The desktop as its session names it: the interface takes its form from this name.
fn desktop() -> &'static str {
    let profile = std::env::var("TESSERA_TEST_ENV").unwrap_or_default();
    match profile.split(':').next() {
        Some("gnome-wayland") => "GNOME",
        Some("kwin-wayland") => "KDE",
        Some("x11") => "XFCE",
        _ => panic!("no desktop for the test profile {profile:?}"),
    }
}

impl Running {
    fn ui(&mut self, step: &str) {
        assert!(self.0.try_wait().unwrap().is_none());
        assert!(
            Command::new("python3")
                .args([
                    "-c",
                    include_str!("first_start.py"),
                    &self.0.id().to_string(),
                    step
                ])
                .env("TESSERA_KEYPRESS", KEYPRESS)
                .status()
                .unwrap()
                .success(),
            "welcome step {step}"
        );
        assert!(self.0.try_wait().unwrap().is_none());
    }
}

fn login() -> bool {
    let output = Command::new("systemctl")
        .args(["--user", "is-enabled", "tessera.service"])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&output.stdout);
    assert!(
        matches!(state.trim(), "enabled" | "disabled"),
        "need a dedicated VM with the user unit installed, got {output:?}"
    );
    state.trim() == "enabled"
}

struct LoginGuard(bool);
impl Drop for LoginGuard {
    fn drop(&mut self) {
        if !std::thread::panicking() && login() == self.0 {
            return;
        }
        let verb = if self.0 { "enable" } else { "disable" };
        let result = Command::new("systemctl")
            .args(["--user", verb, "tessera.service"])
            .status();
        if !std::thread::panicking() {
            assert!(result.unwrap().success());
        }
    }
}

pub(super) const SCENARIOS: [&str; 6] =
    ["close", "later", "arrange", "command", "override", "login"];

pub(super) fn check(dir: &Path, scenario: &str, frames: impl Fn() -> [Rect; 2]) {
    let initial = LoginGuard(login());
    {
        let folder = dir.join(scenario);
        let home = folder.join("config");
        let marker = home.join("tessera/welcome-pending");
        let config = marker.with_file_name("tessera.yml");
        let app = || {
            let mut cmd = Command::new(
                tessera_app_test_support::harness::cli::cli_test_binary()
                    .to_str()
                    .expect("UTF-8 executable path"),
            );
            cmd.env("XDG_CONFIG_HOME", &home)
                .env("XDG_STATE_HOME", folder.join("state"))
                .env("XDG_CURRENT_DESKTOP", desktop())
                .env("TESSERA_LANG", "en")
                .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1");
            #[cfg(feature = "ui-plugins")]
            cmd.env(
                "TESSERA_UI_PLUGIN_DIR",
                crate::common::ui_plugin::dir(env!("CARGO_TARGET_TMPDIR")),
            );
            cmd
        };
        let start = |args: &[&str]| Running(app().args(args).spawn().unwrap());
        std::thread::sleep(Duration::from_secs(1));
        let before = frames();
        let disable = || {
            assert!(
                app()
                    .args(["service", "disable"])
                    .status()
                    .unwrap()
                    .success()
            );
            assert!(!login());
        };
        if scenario == "arrange" {
            disable();
        }
        let was_on = login();
        let mut controller = match scenario {
            "override" => start(&["--tiling-enabled"]),
            "login" => start(&["--autostart"]),
            _ => start(&[]),
        };
        until("the marker is written", || marker.is_file());
        if scenario == "override" {
            until("both windows are arranged", || {
                frames().iter().zip(before).all(|(now, then)| *now != then)
            });
            controller.ui("absent");
            drop(controller);
            let tiled = frames();
            let mut again = start(&[]);
            again.ui("show");
            assert_eq!(frames(), tiled);
            return;
        }
        if matches!(scenario, "gnome" | "kwin") {
            for step in ["Install…", "Cancel", "Install…", "Install", scenario] {
                controller.ui(step);
                assert_eq!(frames(), before);
                assert!(marker.is_file());
                assert_eq!(login(), was_on);
            }
            return;
        }
        controller.ui("show");
        for _ in 0..50 {
            assert!(controller.0.try_wait().unwrap().is_none());
            assert_eq!(frames(), before);
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(login(), was_on);
        match scenario {
            "close" => {
                controller.ui(if was_on { "off" } else { "on" });
                controller.ui("close");
                // Tells a key that never reached the window from an answer that was not kept.
                controller.ui("absent");
            }
            "later" => {
                drop(controller);
                assert!(marker.exists());
                controller = start(&[]);
                controller.ui("show");
                let mut second = start(&[]);
                until("the second start ends", || {
                    second
                        .0
                        .try_wait()
                        .unwrap()
                        .is_some_and(|status| status.success())
                });
                controller.ui("show");
                controller.ui("off");
                controller.ui("Not now");
            }
            "arrange" => {
                controller.ui("on");
                controller.ui("Arrange my windows");
            }
            "command" => {
                controller.ui("off");
                assert!(
                    app()
                        .args(["do", "enable-tiling"])
                        .status()
                        .unwrap()
                        .success()
                );
            }
            "login" => return,
            _ => unreachable!(),
        }
        until("the answer removes the marker", || !marker.exists());
        controller.ui("absent");
        let enabled = matches!(scenario, "command" | "arrange");
        assert!(
            std::fs::read_to_string(&config)
                .unwrap()
                .contains(&format!("tiling-enabled: {enabled}"))
        );
        assert_eq!(
            login(),
            scenario == "arrange" || (scenario == "close" && was_on)
        );
        if enabled {
            until("both windows are arranged", || {
                frames().iter().zip(before).all(|(now, then)| *now != then)
            });
            let [a, b] = frames();
            assert_ne!(a, b);
            if scenario == "arrange" {
                drop(controller);
                disable();
                let mut again = start(&[]);
                std::thread::sleep(Duration::from_secs(10));
                again.ui("absent");
                assert!(!marker.exists());
                assert!(!login(), "restart must respect an explicit disable");
            }
        } else {
            assert_eq!(frames(), before);
            drop(controller);
            let mut again = start(&[]);
            std::thread::sleep(Duration::from_secs(3));
            again.ui("absent");
            assert!(!marker.exists());
            assert_eq!(frames(), before);
        }
    }
    let expected = initial.0;
    drop(initial);
    assert_eq!(login(), expected);
}
