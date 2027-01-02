// SPDX-License-Identifier: GPL-3.0-or-later
//! A simulated window manager for conciliator property tests: answers frame requests after a latency, clamps, rejects or ignores them, and lets the user drag a window.
#![allow(dead_code)]

use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use tessera_core::conciliation::{Correction, ObservedWindow, SettleOutcome, SettleStatus};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::WorkspaceId;

/// How a window answers a frame request.
#[derive(Clone, Copy, Debug)]
pub enum Behaviour {
    /// Applies the requested frame.
    Obey,
    /// Applies the frame, but never shorter than `min_height`.
    Clamp { min_height: u32 },
    /// Refuses and keeps its frame.
    Reject,
    /// Never answers and never moves.
    Ignore,
}

#[derive(Debug)]
struct SimWindow {
    frame: Rect,
    behaviour: Behaviour,
    /// The request in flight and the instant it lands.
    inbox: Option<(Instant, Rect)>,
    dragged: bool,
}

#[derive(Debug)]
pub struct SimWm {
    latency: Duration,
    windows: BTreeMap<WindowId, SimWindow>,
}

impl SimWm {
    pub fn new(latency: Duration) -> Self {
        Self {
            latency,
            windows: BTreeMap::new(),
        }
    }

    pub fn add(&mut self, window: WindowId, frame: Rect, behaviour: Behaviour) {
        self.windows.insert(
            window,
            SimWindow {
                frame,
                behaviour,
                inbox: None,
                dragged: false,
            },
        );
    }

    /// The user starts (`true`) or ends (`false`) dragging the window.
    pub fn drag(&mut self, window: WindowId, dragged: bool) {
        if let Some(sim) = self.windows.get_mut(&window) {
            sim.dragged = dragged;
        }
    }

    /// Windows under the user's hand: the conciliator must leave them alone.
    pub fn held(&self) -> HashSet<WindowId> {
        self.windows
            .iter()
            .filter(|(_, sim)| sim.dragged)
            .map(|(&window, _)| window)
            .collect()
    }

    pub fn frame(&self, window: WindowId) -> Rect {
        self.windows[&window].frame
    }

    pub fn observe(&self) -> Vec<ObservedWindow> {
        self.windows
            .iter()
            .map(|(&window, sim)| ObservedWindow {
                window,
                frame: sim.frame,
                workspace: WorkspaceId::new(0),
                mapped: true,
                fullscreen: false,
            })
            .collect()
    }

    /// Takes the frame requests the conciliator sent at `now`.
    pub fn receive(&mut self, corrections: &[Correction], now: Instant) {
        for correction in corrections {
            if let Correction::RequestFrame { window, frame, .. } = *correction
                && let Some(sim) = self.windows.get_mut(&window)
            {
                sim.inbox = Some((now + self.latency, frame));
            }
        }
    }

    /// Lands every request due at `now`; returns the answers the WM gives.
    pub fn answers(&mut self, now: Instant) -> Vec<SettleOutcome> {
        let mut answers = Vec::new();
        for (&window, sim) in &mut self.windows {
            let Some((due, requested)) = sim.inbox else {
                continue;
            };
            if due > now {
                continue;
            }
            sim.inbox = None;
            let (effective, status) = match sim.behaviour {
                Behaviour::Ignore => continue,
                Behaviour::Reject => (sim.frame, SettleStatus::Rejected),
                Behaviour::Obey => (requested, SettleStatus::Applied),
                Behaviour::Clamp { min_height } => {
                    let height = requested.height().max(min_height);
                    let effective =
                        Rect::new(requested.x(), requested.y(), requested.width(), height)
                            .expect("clamped frame is non-empty");
                    let status = if effective == requested {
                        SettleStatus::Applied
                    } else {
                        SettleStatus::Clamped
                    };
                    (effective, status)
                }
            };
            sim.frame = effective;
            answers.push(SettleOutcome {
                window,
                requested,
                effective,
                status,
            });
        }
        answers
    }
}
