// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake Shell extension that grabs accelerators, on a real unix socket: it announces the hotkey
//! operations, answers `register_hotkeys` from a script (an accelerator a Shell binding owns, one
//! another client holds) and `unregister_hotkeys`, and pushes `hotkey_triggered` events on demand.
//! Everything else it answers as the reconnection tests' fake does: a snapshot of one window.

#![allow(dead_code, reason = "each test binary uses its own part")]

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tessera_backend::facets::{KeyBinding, KeyChord, Modifiers, ShortcutAction};
use tessera_backend::registry::BackendEvent;
use tessera_backend_gnome::hotkeys::{
    GnomeHotkeyCollisionDto, GnomeHotkeyDto, GnomeHotkeyRefusal, GnomeHotkeysRegistered,
    GnomeHotkeysReleased,
};
use tessera_backend_gnome::protocol::{GnomeCommand, GnomeEvent, GnomeResponse};
use tessera_backend_gnome::transport::write_frame;

use tessera_backend_gnome::doubles::fake_shell::{Dir, Serving, one_window_page, scripted};
use tessera_backend_gnome::doubles::peer::ack_for_epoch;

/// What the fake Shell is told to do, and what it saw.
#[derive(Default)]
pub struct Script {
    /// Accelerators a Shell binding owns, with the binding that does.
    pub occupied: HashMap<String, String>,
    /// Accelerators another client has grabbed.
    pub grabbed_elsewhere: HashSet<String>,
    /// Leave an accepted id out of every registration answer (a peer that miscounts).
    pub forget_position: Option<u32>,
    /// Answer every hotkey command with `refused` and this reason.
    pub refuse: Option<String>,
    /// Never answer a hotkey command.
    pub silent: bool,
    /// Every `register_hotkeys` the Shell received, in order.
    pub registrations: Vec<Vec<GnomeHotkeyDto>>,
    /// How many `unregister_hotkeys` it received.
    pub releases: usize,
    /// Ids still grabbed on this connection.
    pub grabbed: Vec<u32>,
    /// Ids whose accelerator was pressed, waiting to be pushed as events.
    pub presses: Vec<u32>,
}

pub struct HotkeyShell {
    pub script: Arc<Mutex<Script>>,
    serving: Serving,
}

impl HotkeyShell {
    /// `announce`: whether the handshake lists the hotkey operations (an old extension does not).
    pub fn start(dir: &Dir, announce: bool) -> Self {
        // The session epoch is the one the client proposes in its handshake.
        let session = Arc::new(AtomicU64::new(0));
        let session_push = Arc::clone(&session);
        let script = Arc::new(Mutex::new(Script::default()));
        let pressed = Arc::clone(&script);
        let shared = Arc::clone(&script);
        let mut seq = 1;
        let serving = Serving::start(
            dir,
            move |stream| {
                let presses = std::mem::take(&mut pressed.lock().unwrap().presses);
                let epoch = session_push.load(Ordering::SeqCst);
                for hotkey_id in presses {
                    let event = GnomeEvent::HotkeyTriggered {
                        seq,
                        epoch,
                        hotkey_id,
                    };
                    seq += 1;
                    write_frame(stream, &serde_json::to_vec(&event).unwrap()).unwrap();
                }
            },
            move |command| {
                let epoch = session.load(Ordering::SeqCst);
                match command {
                    GnomeCommand::Handshake(mut hello) => {
                        // The client announces the hotkeys too; an old extension answers without them.
                        hello
                            .supported_operations
                            .retain(|op| !op.starts_with("global_hotkey"));
                        if announce {
                            hello.supported_operations.extend([
                                "global_hotkey_register".to_owned(),
                                "global_hotkey_unregister".to_owned(),
                            ]);
                        }
                        let proposed = hello.session_epoch;
                        session.store(proposed, Ordering::SeqCst);
                        Some(ack_for_epoch(hello, proposed))
                    }
                    GnomeCommand::RegisterHotkeys {
                        operation_id,
                        hotkeys,
                        ..
                    } => {
                        let mut script = shared.lock().unwrap();
                        script.registrations.push(hotkeys.clone());
                        let mut registered = Vec::new();
                        let mut collisions = Vec::new();
                        for hotkey in &hotkeys {
                            if let Some(owner) = script.occupied.get(&hotkey.accelerator) {
                                collisions.push(GnomeHotkeyCollisionDto {
                                    id: hotkey.id,
                                    reason: GnomeHotkeyRefusal::Occupied,
                                    owner: Some(owner.clone()),
                                });
                            } else if script.grabbed_elsewhere.contains(&hotkey.accelerator) {
                                collisions.push(GnomeHotkeyCollisionDto {
                                    id: hotkey.id,
                                    reason: GnomeHotkeyRefusal::Grabbed,
                                    owner: None,
                                });
                            } else if script.forget_position != Some(hotkey.id & 0xffff) {
                                registered.push(hotkey.id);
                            }
                        }
                        script.grabbed = registered.clone();
                        let reply = GnomeResponse::HotkeysRegistered(GnomeHotkeysRegistered {
                            epoch,
                            operation_id,
                            registered,
                            collisions,
                        });
                        scripted(script.silent, &script.refuse, reply)
                    }
                    GnomeCommand::UnregisterHotkeys { operation_id, .. } => {
                        let mut script = shared.lock().unwrap();
                        script.releases += 1;
                        let released = u32::try_from(script.grabbed.len()).unwrap();
                        script.grabbed.clear();
                        let reply = GnomeResponse::HotkeysReleased(GnomeHotkeysReleased {
                            epoch,
                            operation_id,
                            released,
                        });
                        scripted(script.silent, &script.refuse, reply)
                    }
                    _ => Some(one_window_page(epoch, 10)),
                }
            },
        );
        Self { script, serving }
    }

    /// The accelerator was pressed: the Shell pushes `hotkey_triggered` for `id`.
    pub fn press(&self, id: u32) {
        self.script.lock().unwrap().presses.push(id);
    }

    pub fn crash(self) {
        self.serving.crash();
    }
}

/// A chord of Alt (plus Shift when asked) and `key`, bound to `action`.
pub fn binding(key: &str, shift: bool, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            key: key.to_owned(),
            modifiers: Modifiers {
                alt: true,
                shift,
                ..Modifiers::NONE
            },
        },
        action,
    }
}

pub fn triggered(events: &[BackendEvent]) -> Vec<ShortcutAction> {
    events
        .iter()
        .filter_map(|event| match event {
            BackendEvent::ShortcutTriggered(action) => Some(*action),
            _ => None,
        })
        .collect()
}
