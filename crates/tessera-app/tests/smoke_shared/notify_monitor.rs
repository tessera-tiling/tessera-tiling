// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe the actual notification call without confusing its image hint with the shell's app icon.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PictureEvidence {
    Present,
    Absent,
    Unobservable,
}

#[derive(Debug)]
pub struct NotifyEvidence {
    pub picture: PictureEvidence,
    pub actions: Vec<String>,
    body: String,
}

#[derive(Default)]
struct Pending {
    top_strings: usize,
    arrays: usize,
    section: usize,
    body_open: bool,
    body: String,
    image: bool,
    actions: Vec<String>,
    malformed: bool,
}

impl Pending {
    fn line(&mut self, line: &str) {
        if line == "   array [" {
            self.body_open = false;
            self.arrays += 1;
            self.section = self.arrays;
        } else if self.body_open {
            self.body.push('\n');
            self.body.push_str(line);
        } else if line == "   ]" {
            self.section = 0;
        } else if let Some(value) = line.trim().strip_prefix("string ") {
            if self.section == 0 && line.starts_with("   string ") {
                self.top_strings += 1;
                if self.top_strings == 4 {
                    self.body_open = true;
                    self.body.push_str(value.strip_prefix('"').unwrap_or(value));
                }
            } else if self.section == 1 || self.section == 2 {
                let Some(value) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
                    self.malformed = true;
                    return;
                };
                if self.section == 1 {
                    self.actions.push(value.to_owned());
                } else if matches!(
                    value,
                    "image-data" | "image_data" | "image-path" | "image_path"
                ) {
                    self.image = true;
                }
            }
        }
    }

    fn finish(self) -> NotifyEvidence {
        let picture = if self.malformed || self.top_strings != 4 || self.arrays != 2 {
            PictureEvidence::Unobservable
        } else if self.image {
            PictureEvidence::Present
        } else {
            PictureEvidence::Absent
        };
        NotifyEvidence {
            picture,
            actions: self.actions,
            body: self.body,
        }
    }
}

/// A monitor of Notify calls on the current disposable desktop session bus.
pub struct NotificationMonitor {
    child: Child,
    calls: Receiver<NotifyEvidence>,
}

impl NotificationMonitor {
    /// Starts monitoring before the action. `None` means the bus refused monitoring or the tool is absent.
    pub fn start() -> Option<Self> {
        let mut child = Command::new("dbus-monitor")
            .args([
                "--session",
                "type='method_call',interface='org.freedesktop.Notifications',member='Notify'",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let stdout = child.stdout.take()?;
        let (ready_tx, ready_rx) = mpsc::channel();
        let (call_tx, calls) = mpsc::channel();
        std::thread::spawn(move || {
            let mut ready = false;
            let mut pending: Option<Pending> = None;
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if !ready
                    && (line.contains("member=NameAcquired") || line.contains("member=NameLost"))
                {
                    ready = true;
                    let _ = ready_tx.send(());
                }
                if line.starts_with("method call ") && line.contains("member=Notify") {
                    pending = Some(Pending::default());
                } else if let Some(current) = &mut pending {
                    if current.arrays == 2 && current.section == 0 && line.starts_with("   int32 ")
                    {
                        let _ = call_tx.send(pending.take().unwrap().finish());
                    } else {
                        current.line(&line);
                    }
                }
            }
        });
        if ready_rx.recv_timeout(Duration::from_secs(5)).is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        Some(Self { child, calls })
    }

    /// Finds the call whose body contains the expected fixture text; no call or malformed data is unobservable.
    pub fn wait_for(&self, expected_text: &str) -> NotifyEvidence {
        let deadline = Instant::now() + Duration::from_secs(8);
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            match self.calls.recv_timeout(remaining) {
                Ok(call) if call.body.contains(expected_text) => return call,
                Ok(_) => {}
                Err(_) => break,
            }
        }
        NotifyEvidence {
            picture: PictureEvidence::Unobservable,
            actions: Vec::new(),
            body: String::new(),
        }
    }
}

impl Drop for NotificationMonitor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn parses_notify_actions_and_picture_hint_without_the_app_icon() {
    let mut pending = Pending::default();
    for line in [
        "   string \"Tessera\"",
        "   uint32 0",
        "   string \"app-icon\"",
        "   string \"Title\"",
        "   string \"Body\"",
        "   array [",
        "      string \"0\"",
        "      string \"Apply\"",
        "   ]",
        "   array [",
        "      dict entry(",
        "         string \"image-data\"",
        "      )",
        "   ]",
    ] {
        pending.line(line);
    }
    let observed = pending.finish();
    assert_eq!(observed.picture, PictureEvidence::Present);
    assert_eq!(observed.actions, ["0", "Apply"]);
    let mut no_image = Pending::default();
    for line in [
        "   string \"Tessera\"",
        "   uint32 0",
        "   string \"app-icon\"",
        "   string \"Title\"",
        "   string \"Body\"",
        "   array [",
        "   ]",
        "   array [",
        "   ]",
    ] {
        no_image.line(line);
    }
    let observed = no_image.finish();
    assert_eq!(observed.picture, PictureEvidence::Absent);
    assert!(observed.actions.is_empty());

    let mut multiline = Pending::default();
    for line in [
        "   string \"Tessera\"",
        "   string \"app-icon\"",
        "   string \"Title\"",
        "   string \"first line",
        "quoted \"words\" and Tall\"",
        "   array [",
        "   ]",
        "   array [",
        "   ]",
    ] {
        multiline.line(line);
    }
    let observed = multiline.finish();
    assert_eq!(observed.picture, PictureEvidence::Absent);
    assert!(observed.body.contains("quoted \"words\" and Tall"));
}
