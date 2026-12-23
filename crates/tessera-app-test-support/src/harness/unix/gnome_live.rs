// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `tessera` binary on a real (headless) GNOME Shell: how the live tests start it and
//! read what it did. The GTK UI plugin the binary loads is provided here too.

use std::path::Path;
use std::process::{Child, Command, ExitStatus};
use std::time::Duration;

use tessera_core::geometry::Rect;

use super::ui_plugin;

/// A child process, killed and reaped on drop (only this child, never by name).
pub struct Controller(pub Child);

impl Controller {
    pub fn alive(&mut self) -> bool {
        matches!(self.0.try_wait(), Ok(None))
    }

    /// The exit status once the process has ended by itself within `within`: it blocks on the
    /// process's pidfd, which becomes readable at exit.
    pub fn exited_within(&mut self, within: Duration) -> Option<ExitStatus> {
        use rustix::event::{PollFd, PollFlags, poll};
        use rustix::process::{Pid, PidfdFlags, pidfd_open};
        use rustix::time::Timespec;
        let pid = Pid::from_child(&self.0);
        let pidfd = pidfd_open(pid, PidfdFlags::empty()).expect("a pidfd of the controller");
        let timeout = Timespec {
            tv_sec: within.as_secs().try_into().expect("a representable wait"),
            tv_nsec: within.subsec_nanos().into(),
        };
        let mut ready = [PollFd::new(&pidfd, PollFlags::IN)];
        poll(&mut ready, Some(&timeout)).expect("wait for the controller to exit");
        self.0.try_wait().expect("the controller's status")
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `binary` (the `tessera` executable under test) with the UI plugin built under
/// `target_tmpdir`, private config and state homes and English.
pub fn tessera(binary: &str, target_tmpdir: &str, config: &Path) -> Command {
    let mut command = Command::new(binary);
    ui_plugin::provide(&mut command, target_tmpdir);
    command
        .env("XDG_CONFIG_HOME", config)
        .env("XDG_STATE_HOME", config.join("state"))
        .env("XDG_CURRENT_DESKTOP", "GNOME")
        .env("XDG_SESSION_TYPE", "wayland")
        .env("TESSERA_LANG", "en")
        .env_remove("RUST_LOG");
    command
}

/// The relayouts for a changed window that the log of Tessera names between the first and the last
/// step of the drag written after `mark`. A relayout for the monitors does not count: the desktop
/// can open a popup of its own during the drag. A log that shows no relayout or no steps is
/// refused: a count in it would always be zero.
pub fn relayouts_while_held(log: &Path, mark: u64) -> usize {
    let log = std::fs::read_to_string(log).expect("the log of Tessera");
    assert!(
        log.contains("relayout="),
        "the log names no relayout, so none can be counted: {log}"
    );
    let lines: Vec<_> = log[usize::try_from(mark).unwrap()..].lines().collect();
    let relayouts = |lines: &[&str]| {
        lines
            .iter()
            .filter(|l| l.contains("relayout=\"window-topology\""))
            .count()
    };
    let step = |line: &&str| line.contains("event=\"WindowDragged\"");
    let first = lines.iter().position(step);
    let last = lines.iter().rposition(step);
    assert!(
        first < last,
        "the log shows no steps of a held window, and {} relayouts in the whole drag",
        relayouts(&lines)
    );
    relayouts(&lines[first.unwrap()..last.unwrap()])
}

/// Whether any two of the frames share area.
pub fn any_overlap(frames: &[Rect]) -> bool {
    (0..frames.len())
        .any(|i| (i + 1..frames.len()).any(|j| frames[i].intersection(frames[j]).is_some()))
}
