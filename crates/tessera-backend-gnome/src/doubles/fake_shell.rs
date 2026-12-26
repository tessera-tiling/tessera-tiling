// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake Shell extension on a real unix socket, shared by the reconnection tests: it listens,
//! acknowledges the handshake with its epoch and answers every further request with a snapshot of
//! its one window. `crash` closes the connection and the listener and leaves the socket file
//! behind, as a killed Shell does.

#![allow(dead_code, reason = "each test binary uses its own part")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::connector::socket_path;
use crate::protocol::{GnomeCommand, GnomeResponse, GnomeSnapshotPage};
use crate::transport::{read_frame, write_frame};

use super::dto::{output_dto, window_dto};
use super::peer::ack_for_epoch;

pub struct Dir(PathBuf);

impl Dir {
    pub fn new(tag: &str) -> Self {
        // A unix socket path is capped at SUN_LEN (108 bytes): the live-session harness points
        // TMPDIR under ~/.cache, which overflows it, so the socket lives under a short /tmp.
        // The counter keeps tests of one binary (one pid) apart when they share a tag.
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = PathBuf::from("/tmp").join(format!(
            "tg-reconnect-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        Self(path)
    }

    /// The directory a parent test made, in the child run that its environment names it for.
    pub fn adopt(path: PathBuf) -> Self {
        Self(path)
    }

    pub fn socket(&self) -> PathBuf {
        socket_path(&self.0)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Binds the shell's socket with `mode`, replacing the stale file of a killed Shell as the
/// extension does on start.
pub fn bind(dir: &Dir, mode: u32) -> UnixListener {
    let _ = fs::remove_file(dir.socket());
    let listener = UnixListener::bind(dir.socket()).unwrap();
    fs::set_permissions(dir.socket(), fs::Permissions::from_mode(mode)).unwrap();
    listener
}

/// The reply a scripted Shell gives to a command of its own: silence, a refusal with `refuse`'s
/// reason, or `reply`.
pub fn scripted(
    silent: bool,
    refuse: &Option<String>,
    reply: GnomeResponse,
) -> Option<GnomeResponse> {
    if silent {
        return None;
    }
    Some(match refuse {
        Some(reason) => GnomeResponse::Refused {
            reason: reason.clone(),
            protocol_version: None,
        },
        None => reply,
    })
}

/// A snapshot of the one window `window_id` on one output.
pub fn one_window_page(epoch: u64, window_id: u64) -> GnomeResponse {
    GnomeResponse::SnapshotPage(GnomeSnapshotPage {
        epoch,
        page_index: 0,
        total_pages: 1,
        windows: vec![window_dto(window_id)],
        outputs: vec![output_dto("DP-1")],
        active_workspace: 0,
        workspaces_count: 1,
        workspace_keys: Vec::new(),
        focused_window: None,
    })
}

/// The accept/crash loop every fake Shell shares: it accepts one connection, then polls it every
/// 20 ms until `crash`. `push` writes what the Shell sends on its own; `answer` replies to a
/// request (`None`: stays silent). `crash` closes the connection and the listener and leaves the
/// socket file behind, as a killed Shell does.
pub struct Serving {
    /// How many connections this shell accepted: a session that must not dial leaves it at 0.
    pub accepted: Arc<AtomicUsize>,
    path: PathBuf,
    crash: Sender<()>,
    thread: JoinHandle<()>,
}

impl Serving {
    pub fn start(
        dir: &Dir,
        mut push: impl FnMut(&mut UnixStream) + Send + 'static,
        mut answer: impl FnMut(GnomeCommand) -> Option<GnomeResponse> + Send + 'static,
    ) -> Self {
        let listener = bind(dir, 0o600);
        let (crash, crashed) = mpsc::channel::<()>();
        let accepted = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&accepted);
        let thread = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            counted.fetch_add(1, Ordering::SeqCst);
            stream
                .set_read_timeout(Some(Duration::from_millis(20)))
                .unwrap();
            loop {
                if crashed.try_recv().is_ok() {
                    return;
                }
                push(&mut stream);
                let Ok(request) = read_frame(&mut stream) else {
                    continue;
                };
                let Some(reply) = answer(GnomeCommand::from_frame(&request).unwrap().0) else {
                    continue;
                };
                write_frame(&mut stream, &serde_json::to_vec(&reply).unwrap()).unwrap();
            }
        });
        Self {
            accepted,
            path: dir.socket(),
            crash,
            thread,
        }
    }

    pub fn crash(self) {
        // A shell nobody dialed still waits in `accept`: one connection lets it see the crash.
        if self.accepted.load(Ordering::SeqCst) == 0 {
            let _ = UnixStream::connect(&self.path);
        }
        self.crash.send(()).unwrap();
        self.thread.join().unwrap();
    }
}

/// One running fake Shell: acknowledges the handshake with its epoch and answers every further
/// request with a snapshot of its one window.
pub struct FakeShell {
    pub accepted: Arc<AtomicUsize>,
    serving: Serving,
}

impl FakeShell {
    pub fn start(dir: &Dir, window_id: u64) -> Self {
        // The epoch is the one the client proposes in its handshake.
        let mut epoch = 0;
        let serving = Serving::start(
            dir,
            |_| {},
            move |command| {
                Some(match command {
                    GnomeCommand::Handshake(hello) => {
                        epoch = hello.session_epoch;
                        ack_for_epoch(hello, epoch)
                    }
                    _ => one_window_page(epoch, window_id),
                })
            },
        );
        Self {
            accepted: Arc::clone(&serving.accepted),
            serving,
        }
    }

    pub fn crash(self) {
        self.serving.crash();
    }
}
