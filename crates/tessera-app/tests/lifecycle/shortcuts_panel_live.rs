// SPDX-License-Identifier: GPL-3.0-or-later
//! Attended desktop acceptance. The observer uses the test desktop's real input
//! and saves captures in the run directory. Only a disposable account may run this.
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

struct Session(Child);
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn capture(dir: &Path, step: &str, session: &mut Session) -> Vec<u8> {
    let file = dir.join(format!("{step}.png"));
    let until = Instant::now() + Duration::from_secs(150);
    loop {
        assert!(
            session.0.try_wait().unwrap().is_none(),
            "controller exited at {step}"
        );
        if let Ok(bytes) = std::fs::read(&file)
            && bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            && bytes.ends_with(b"IEND\xaeB`\x82")
        {
            return bytes;
        }
        assert!(
            Instant::now() < until,
            "missing painted state {}",
            file.display()
        );
        std::thread::park_timeout(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "requires the observer on an isolated desktop and a test window"]
fn shortcuts_panel_live() {
    assert_eq!(
        std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref(),
        Ok("1"),
        "needs a desktop of its own, never the one of a user"
    );
    let root = std::path::PathBuf::from(
        std::env::var_os("TESSERA_GUIDE_RUN").expect("disposable run directory"),
    );
    assert!(root.is_absolute());
    std::fs::create_dir(&root).expect("a fresh directory for each run");
    let command = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_tessera"));
        cmd.env("XDG_CONFIG_HOME", root.join("config"))
            .env("APPDATA", root.join("roaming"))
            .env("LOCALAPPDATA", root.join("local"))
            .env("HOME", root.join("home"));
        cmd
    };
    let start = || {
        Session(
            command()
                .args(["--autostart", "--tiling-enabled"])
                .spawn()
                .expect("test controller"),
        )
    };
    let mut session = start();
    if std::env::consts::OS == "macos" {
        capture(&root, "before-permission", &mut session);
    }
    let notice = capture(&root, "notice", &mut session);
    let menu = capture(&root, "menu", &mut session);
    assert_ne!(notice, menu);
    let tray = capture(&root, "tray-panel", &mut session);
    let escaped = capture(&root, "typed-after-escape", &mut session);
    assert_ne!(tray, escaped);
    let held = capture(&root, "held-shortcut", &mut session);
    let band = capture(&root, "held-base", &mut session);
    assert_ne!(held, band);
    let layout = capture(&root, "changed-layout", &mut session);
    assert_ne!(layout, band);
    let result = command()
        .args(["do", "show-shortcuts"])
        .output()
        .expect("control command");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let cli = capture(&root, "command-panel", &mut session);
    assert_ne!(layout, cli);
    let until = Instant::now() + Duration::from_secs(90);
    while session.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < until, "quit from tray while guide is open");
        std::thread::park_timeout(Duration::from_millis(200));
    }
    let mut second = start();
    let restarted = capture(&root, "second-start", &mut second);
    assert_ne!(notice, restarted);
}
