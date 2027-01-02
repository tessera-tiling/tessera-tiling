// SPDX-License-Identifier: GPL-3.0-or-later
//! The integration of the compositor goes away while Tessera tiles, "Restart Tessera" runs
//! without it, and the integration comes back: the restarted process arranges the windows again.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;

use crate::live_harness::{Controller, any_overlap};

/// Longer than the failure streak that ends the contact with the window system.
const OUTAGE: Duration = tessera_core::timing::HEARTBEAT
    .saturating_mul(tessera_core::backoff::BACKEND_FAILURE_LIMIT + 4);

/// A window of the test and its frame.
pub type Placed = (u64, Rect);

/// The live session, with only the windows of the test in it.
pub trait Desktop {
    fn open(&mut self, title: &str);
    /// Every window opened so far, or `None` while the session does not list them all.
    fn windows(&mut self) -> Option<Vec<Placed>>;
    fn integration_off(&mut self);
    fn integration_on(&mut self);
}

fn apart(windows: &[Placed]) -> bool {
    !any_overlap(&windows.iter().map(|(_, frame)| *frame).collect::<Vec<_>>())
}

/// `tessera` makes a command of the program under test with a configuration of its own in `dir`.
pub fn exercise(
    desktop: &mut impl Desktop,
    dir: &std::path::Path,
    tessera: impl Fn(&std::path::Path) -> Command,
) {
    let config = dir.join("config");
    std::fs::create_dir_all(config.join("tessera")).expect("a private configuration");
    std::fs::write(
        config.join("tessera/tessera.yml"),
        "tiling-enabled: true\nfloat-small-windows: false\n",
    )
    .expect("a private configuration");
    let log_path = dir.join("tessera.log");
    let wait = |what: &str, done: &mut dyn FnMut() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(120);
        while !done() {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {what}\n--- tessera log ---\n{}",
                std::fs::read_to_string(&log_path).unwrap_or_default()
            );
            std::thread::sleep(Duration::from_millis(250));
        }
    };

    for title in ["restart-a", "restart-b", "restart-c"] {
        desktop.open(title);
    }
    let mut before = Vec::new();
    wait("the first windows", &mut || {
        before = desktop.windows().unwrap_or_default();
        !before.is_empty()
    });
    let log = std::fs::File::create(&log_path).expect("the log file");
    let mut daemon = Controller(
        tessera(&config)
            .args(["--autostart", "--tiling-enabled", "--log"])
            .stdout(Stdio::from(log.try_clone().expect("the log handle")))
            .stderr(Stdio::from(log))
            .spawn()
            .expect("the tessera binary starts"),
    );
    let mut tiled = Vec::new();
    wait("the first windows tiled apart", &mut || {
        tiled = desktop.windows().unwrap_or_default();
        !tiled.is_empty() && tiled != before && apart(&tiled)
    });

    desktop.integration_off();
    assert!(
        daemon.exited_within(OUTAGE).is_none(),
        "Tessera ended without the integration"
    );
    // The command every "Restart Tessera" of the interface sends.
    let asked = tessera(&config)
        .args(["do", "relaunch-controller"])
        .output()
        .expect("the tessera binary starts");
    assert!(
        asked.status.success(),
        "restart: {}",
        String::from_utf8_lossy(&asked.stderr)
    );
    // A restart keeps the process id and marks the new process; `1` is a restart by the user.
    let environment = format!("/proc/{}/environ", daemon.0.id());
    wait("the restarted process", &mut || {
        std::fs::read(&environment).is_ok_and(|variables| {
            variables
                .split(|byte| *byte == 0)
                .any(|variable| variable == b"TESSERA_RELAUNCH=1")
        })
    });
    // The fourth window needs a place, so the three others must move for it.
    desktop.open("restart-d");
    desktop.integration_on();
    wait("the four windows arranged after the restart", &mut || {
        desktop
            .windows()
            .is_some_and(|now| apart(&now) && tiled.iter().any(|window| !now.contains(window)))
    });
    assert!(daemon.alive(), "the restarted Tessera ended");
}
