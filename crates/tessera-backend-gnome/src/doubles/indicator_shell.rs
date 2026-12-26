// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake Shell extension that draws the panel indicator, on a real unix socket: it announces
//! `indicator_publish` (or not, like an old extension), keeps what it was told to draw, answers
//! from a script and pushes `indicator_activated` events on demand. Everything else it answers
//! as the reconnection tests' fake does: a snapshot of one window.

#![allow(dead_code, reason = "each test binary uses its own part")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::indicator::{INDICATOR_OPERATION, IndicatorPublished, IndicatorRemoved};
use crate::protocol::{GnomeCommand, GnomeEvent, GnomeResponse};
use crate::transport::write_frame;

use super::fake_shell::{Dir, Serving, one_window_page, scripted};
use super::peer::ack_for_epoch;

#[derive(Default)]
pub struct Script {
    /// Answer every indicator command with `refused` and this reason.
    pub refuse: Option<String>,
    /// Never answer an indicator command.
    pub silent: bool,
    /// Never answer a read either: a Shell that hangs after its handshake.
    pub mute: bool,
    /// Every publication the Shell received, in order.
    pub published: Vec<serde_json::Value>,
    /// How many removals it received.
    pub removals: usize,
    /// `(publication seq, entry id)` pairs waiting to be pushed as events.
    pub picks: Vec<(u64, u32)>,
}

pub struct IndicatorShell {
    pub script: Arc<Mutex<Script>>,
    serving: Serving,
}

impl IndicatorShell {
    /// `announce`: whether the handshake lists `indicator_publish` (an old extension does not).
    pub fn start(dir: &Dir, announce: bool) -> Self {
        // The session epoch is the one the client proposes in its handshake.
        let session = Arc::new(AtomicU64::new(0));
        let session_push = Arc::clone(&session);
        let script = Arc::new(Mutex::new(Script::default()));
        let picked = Arc::clone(&script);
        let shared = Arc::clone(&script);
        let mut seq = 1;
        let serving = Serving::start(
            dir,
            move |stream| {
                let picks = std::mem::take(&mut picked.lock().unwrap().picks);
                let epoch = session_push.load(Ordering::SeqCst);
                for (publish_seq, id) in picks {
                    let event = GnomeEvent::IndicatorActivated {
                        seq,
                        epoch,
                        publish_seq,
                        id,
                    };
                    seq += 1;
                    write_frame(stream, &serde_json::to_vec(&event).unwrap()).unwrap();
                }
            },
            move |command| {
                let epoch = session.load(Ordering::SeqCst);
                match command {
                    GnomeCommand::Handshake(mut hello) => {
                        if announce {
                            hello
                                .supported_operations
                                .push(INDICATOR_OPERATION.to_owned());
                        }
                        let proposed = hello.session_epoch;
                        session.store(proposed, Ordering::SeqCst);
                        Some(ack_for_epoch(hello, proposed))
                    }
                    GnomeCommand::PublishIndicator {
                        operation_id,
                        indicator,
                        ..
                    } => {
                        let mut script = shared.lock().unwrap();
                        let seq = indicator["seq"].as_u64().expect("a numeric seq");
                        script.published.push(indicator);
                        let reply = GnomeResponse::IndicatorPublished(IndicatorPublished {
                            epoch,
                            operation_id,
                            seq,
                        });
                        scripted(script.silent, &script.refuse, reply)
                    }
                    GnomeCommand::RemoveIndicator { operation_id, .. } => {
                        let mut script = shared.lock().unwrap();
                        script.removals += 1;
                        let reply = GnomeResponse::IndicatorRemoved(IndicatorRemoved {
                            epoch,
                            operation_id,
                        });
                        scripted(script.silent, &script.refuse, reply)
                    }
                    _ => (!shared.lock().unwrap().mute).then(|| one_window_page(epoch, 10)),
                }
            },
        );
        Self { script, serving }
    }

    /// The user picked entry `id` of publication `publish_seq`.
    pub fn pick(&self, publish_seq: u64, id: u32) {
        self.script.lock().unwrap().picks.push((publish_seq, id));
    }

    pub fn crash(self) {
        self.serving.crash();
    }
}
