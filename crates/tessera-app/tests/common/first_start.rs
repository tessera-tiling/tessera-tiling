// SPDX-License-Identifier: GPL-3.0-or-later
use std::{
    path::Path,
    process::{Child, Command},
    time::{Duration, Instant},
};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) fn check<T: PartialEq + std::fmt::Debug>(dir: &Path, frames: impl Fn() -> T) {
    let home = dir.join("config");
    let marker = home.join("tessera/welcome-pending");
    let app = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_tessera"));
        cmd.env("XDG_CONFIG_HOME", &home)
            .env("XDG_STATE_HOME", dir.join("state"));
        #[cfg(feature = "ui-plugins")]
        cmd.env(
            "TESSERA_UI_PLUGIN_DIR",
            crate::common::ui_plugin::dir(env!("CARGO_TARGET_TMPDIR")),
        );
        cmd
    };
    std::thread::sleep(Duration::from_secs(2));
    let original = frames();
    for restart in [false, true] {
        let mut controller = Running(app().spawn().unwrap());
        let deadline = Instant::now() + Duration::from_secs(30);
        while !marker.exists() {
            assert!(
                Instant::now() < deadline && controller.0.try_wait().unwrap().is_none(),
                "waiting for welcome"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        for _ in 0..50 {
            assert!(controller.0.try_wait().unwrap().is_none());
            assert_eq!(frames(), original);
            std::thread::sleep(Duration::from_millis(100));
        }
        if restart {
            assert!(
                app()
                    .args(["do", "disable-tiling"])
                    .status()
                    .unwrap()
                    .success()
            );
            assert!(!marker.exists());
            assert!(
                std::fs::read_to_string(marker.with_file_name("tessera.yml"))
                    .unwrap()
                    .contains("tiling-enabled: false")
            );
            assert_eq!(frames(), original);
        }
    }
}
