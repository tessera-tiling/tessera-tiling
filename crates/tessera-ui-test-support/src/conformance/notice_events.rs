// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe the platform event stream from a separate accessibility client.
#[cfg(target_os = "linux")]
use std::io::{BufRead, BufReader};
use std::process::Child;
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};
use std::sync::mpsc;
#[cfg(target_os = "linux")]
use std::sync::mpsc::Receiver;
use std::time::Duration;

#[cfg(windows)]
mod windows;

/// A listener scoped to the process that opened the test window.
pub struct NoticeEvents {
    child: Child,
    #[cfg(target_os = "linux")]
    events: Receiver<String>,
    #[cfg(windows)]
    events: windows::EventPipe,
    #[cfg(windows)]
    _assembly: Option<tempfile::TempDir>,
}
impl Drop for NoticeEvents {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl NoticeEvents {
    /// Wait for the OS to register the client before making an edit.
    #[cfg(windows)]
    pub fn listen() -> Self {
        windows::listen()
    }

    /// Wait for the OS to register the client before making an edit.
    #[cfg(target_os = "linux")]
    pub fn listen() -> Self {
        let mut command = Command::new("python3");
        command.args([
            "-u",
            "-c",
            r#"import gi, os
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
Atspi.init()
def heard(event, *args):
    if event.source.get_process_id() == int(os.environ["NOTICE_PID"]):
        print(str(event.any_data).replace("\n", " "))
listener = Atspi.EventListener.new(heard, None)
assert listener.register("object:announcement")
print("ready")
Atspi.event_main()
"#,
        ]);
        let mut child = command
            .env("NOTICE_PID", std::process::id().to_string())
            .stdout(Stdio::piped())
            .spawn()
            .expect("native accessibility client");
        let stdout = child.stdout.take().expect("event pipe");
        let (tx, events) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let client = Self { child, events };
        assert_eq!(
            client
                .events
                .recv_timeout(Duration::from_secs(15))
                .expect("accessibility listener ready"),
            "ready"
        );
        client
    }

    /// For adapters that deliver events on a background thread, wait for the event
    /// and reject a second announcement or any announcement on an unchanged repaint.
    pub fn wait_for_announcement(&mut self, reason: Option<&str>) {
        if let Some(reason) = reason {
            let heard = self
                .events
                .recv_timeout(Duration::from_secs(5))
                .expect("missing failure announcement");
            assert_eq!(heard.matches(reason).count(), 1, "{heard:?}");
        }
        assert_eq!(
            self.events.recv_timeout(Duration::from_millis(700)),
            Err(mpsc::RecvTimeoutError::Timeout),
            "unexpected announcement or disconnected listener"
        );
    }

    /// Drops what is still being said, until nothing comes any more.
    pub fn wait_for_quiet(&mut self) {
        #[cfg(target_os = "linux")]
        while self.events.recv_timeout(Duration::from_millis(700)).is_ok() {}
        #[cfg(windows)]
        loop {
            match self.events.recv_timeout(Duration::from_millis(700)) {
                Ok(_) => (),
                Err(mpsc::RecvTimeoutError::Disconnected) => panic!("listener event pipe closed"),
                Err(_) => break,
            }
        }
    }

    /// Call after the native loop has drained each update.
    pub fn check(&mut self, reason: Option<&str>) {
        assert!(self.child.try_wait().expect("listener status").is_none());
        #[cfg(target_os = "linux")]
        let heard: Vec<_> = self.events.try_iter().collect();
        #[cfg(windows)]
        let heard: Vec<_> =
            std::iter::from_fn(|| self.events.try_recv().expect("listener event pipe")).collect();
        if let Some(reason) = reason {
            assert_eq!(heard.len(), 1, "{heard:?}");
            assert_eq!(heard[0].matches(reason).count(), 1, "{heard:?}");
        } else {
            assert!(heard.is_empty(), "{heard:?}");
        }
    }
}
