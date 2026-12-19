// SPDX-License-Identifier: GPL-3.0-or-later
//! The decision: which change each window is owed, and when it is asked again.

use super::state::DecorationState;
use super::*;

/// The decoration state of every window, next to the frame extents it is
/// judged by.
///
/// The facts the policy decides
/// from live here, and so does the decision; the session only carries it
/// out.
#[derive(Debug, Default)]
pub(in crate::wiring) struct DecorationPolicy {
    pub(super) windows: BTreeMap<WindowId, DecorationState>,
    /// Windows the inventory stopped listing while Tessera may have left
    /// them bare: they can still exist (a client that became fixed-size or a
    /// dialog), so each is restored once.
    pub(super) forgotten: Vec<WindowId>,
}

impl DecorationPolicy {
    /// Learns one inventory: forgets the windows it no longer lists, and
    /// confirms the hides whose frame it shows bare, returning the windows
    /// just confirmed: their frame moved by Tessera's own change, which the
    /// frame orders must not count against their budget.
    ///
    /// The forgotten windows that were hidden or whose change failed are
    /// kept for one restore ([`App::apply_window_decorations`]): a
    /// window can leave the inventory and still exist with the hints that
    /// leave it bare.
    pub(in crate::wiring) fn observe(
        &mut self,
        snapshot: &tessera_backend::Snapshot,
    ) -> Vec<WindowId> {
        let listed: HashSet<WindowId> = snapshot.windows.iter().map(|info| info.window).collect();
        let forgotten = self
            .windows
            .iter()
            .filter(|(window, state)| {
                !listed.contains(*window)
                    && matches!(
                        state,
                        DecorationState::Hidden { .. }
                            | DecorationState::Failed { .. }
                            | DecorationState::Restoring { .. }
                    )
            })
            .map(|(window, _)| *window);
        self.forgotten.extend(forgotten);
        self.windows.retain(|window, _| listed.contains(window));
        let mut confirmed_now = Vec::new();
        for info in &snapshot.windows {
            let Some(extents) = info.extents else {
                continue;
            };
            if bare(extents)
                && let Some(DecorationState::Hidden { confirmed, .. }) =
                    self.windows.get_mut(&info.window)
                && !std::mem::replace(confirmed, true)
            {
                confirmed_now.push(info.window);
            }
        }
        confirmed_now
    }

    /// The change to ask for `window`, if any.
    pub(super) fn request(
        &self,
        window: WindowId,
        extents: Option<tessera_core::geometry::Insets>,
        want: Want,
        now: Instant,
    ) -> Option<Decorations> {
        let Some(state) = self.windows.get(&window) else {
            // First sight: the window gets its decorations back unless the
            // policy wants it bare. This is what recovers a crashed session,
            // so a window to keep as it is (fullscreen or minimized) is asked
            // too: the hints change, the window does not come back, and one
            // without a memento costs the adapter a property read. From here
            // on it waits until it comes back.
            return match want {
                Want::Hide => Some(Decorations::Hidden),
                Want::Restore | Want::Keep => Some(Decorations::Restored),
            };
        };
        match (*state, want) {
            (DecorationState::Shown, Want::Hide) => Some(Decorations::Hidden),
            (DecorationState::Shown, Want::Restore | Want::Keep) => None,
            (
                DecorationState::Hidden {
                    sent, confirmed, ..
                },
                Want::Restore,
            ) => (confirmed || now >= sent + HIDE_SETTLE).then_some(Decorations::Restored),
            (
                DecorationState::Hidden {
                    sent,
                    confirmed,
                    rehides,
                },
                Want::Hide,
            ) => {
                // The frame is back although Tessera keeps it hidden: the
                // client rewrote its own hints. It is hidden again, each time
                // after a longer wait.
                let decorated = extents.is_some_and(|e| !bare_insets(e));
                let settled = confirmed || now >= sent + HIDE_SETTLE;
                (decorated && settled && now >= sent + backoff(rehides))
                    .then_some(Decorations::Hidden)
            }
            (DecorationState::Hidden { .. }, Want::Keep) => None,
            (DecorationState::Refused { retry_at, .. }, Want::Hide) => retry_at
                .filter(|at| now >= *at)
                .map(|_| Decorations::Hidden),
            (DecorationState::Refused { .. }, Want::Restore | Want::Keep) => None,
            (DecorationState::Restoring { .. }, Want::Keep) => None,
            (DecorationState::Restoring { .. }, Want::Hide) => Some(Decorations::Hidden),
            // The adapter wrote `MWM_DECOR_ALL` and read no frame yet: asked
            // again once an inventory shows the frame, or after a backoff.
            (
                DecorationState::Restoring {
                    since, attempts, ..
                },
                Want::Restore,
            ) => {
                let frame_back = extents.is_some_and(|e| !bare_insets(e));
                (frame_back || now >= since + backoff(attempts)).then_some(Decorations::Restored)
            }
            // A window to keep as it is is not retried: a restore of a
            // fullscreen window never shows a frame, and each attempt rewrites
            // its hints. It is asked again
            // when it comes back.
            (DecorationState::Failed { .. }, Want::Keep) => None,
            (
                DecorationState::Failed {
                    wanted, retry_at, ..
                },
                want,
            ) => {
                let target = if want == Want::Hide {
                    Decorations::Hidden
                } else {
                    Decorations::Restored
                };
                (target != wanted || now >= retry_at).then_some(target)
            }
        }
    }

    /// Records what the adapter answered to `asked` for `window`.
    pub(super) fn record(
        &mut self,
        window: WindowId,
        asked: Decorations,
        result: Result<OperationResult<DecorationOutcome>, BackendError>,
        localizer: &Localizer,
        now: Instant,
    ) {
        let previous = self.windows.get(&window).copied();
        let next = match result.map_err(OpFailure::from) {
            Ok(OperationResult::Applied { .. }) => match asked {
                Decorations::Hidden => DecorationState::Hidden {
                    sent: now,
                    confirmed: false,
                    rehides: match previous {
                        Some(DecorationState::Hidden { rehides, .. }) => rehides + 1,
                        _ => 0,
                    },
                },
                Decorations::Restored => DecorationState::Shown,
            },
            Ok(OperationResult::Unsupported { .. }) => {
                return;
            }
            Ok(OperationResult::Partial { .. }) => match asked {
                // Written, not yet seen in an inventory: the same as an
                // applied hide, whose frame the policy confirms or rehides.
                Decorations::Hidden => DecorationState::Hidden {
                    sent: now,
                    confirmed: false,
                    rehides: match previous {
                        Some(DecorationState::Hidden { rehides, .. }) => rehides + 1,
                        _ => 0,
                    },
                },
                // The frame is not back yet: asked again once an inventory
                // shows it, which finishes the cleanup.
                Decorations::Restored => DecorationState::Restoring {
                    since: now,
                    attempts: match previous {
                        Some(DecorationState::Restoring { attempts, .. }) => attempts + 1,
                        _ => 0,
                    },
                    frame: None,
                },
            },
            Ok(OperationResult::Denied { .. } | OperationResult::PendingConfirmation { .. }) => {
                let attempts = match previous {
                    Some(DecorationState::Failed { attempts, .. }) => attempts + 1,
                    _ => 0,
                };
                DecorationState::Failed {
                    wanted: asked,
                    attempts,
                    retry_at: now + backoff(attempts),
                }
            }
            Err(OpFailure::Transient(_)) => {
                self.windows.remove(&window);
                return;
            }
            Err(OpFailure::Fatal(BackendError::DecorationsRefused { reason, .. })) => {
                let attempts = match previous {
                    Some(DecorationState::Refused { attempts, .. }) => attempts + 1,
                    _ => 0,
                };
                DecorationState::Refused {
                    reason,
                    attempts,
                    retry_at: (!reason.is_permanent()).then(|| now + backoff(attempts)),
                }
            }
            Err(OpFailure::Fatal(error)) => {
                tracing::warn!(
                    window = window.raw(),
                    ?asked,
                    %error,
                    "{}",
                    localizer.text(LOG_DECORATIONS_CHANGE_FAILED)
                );
                let attempts = match previous {
                    Some(DecorationState::Failed { attempts, .. }) => attempts + 1,
                    _ => 0,
                };
                DecorationState::Failed {
                    wanted: asked,
                    attempts,
                    retry_at: now + backoff(attempts),
                }
            }
        };
        self.windows.insert(window, next);
    }

    /// A window the window manager never decorates: it is never passed to
    /// the adapter.
    pub(super) fn exclude(&mut self, window: WindowId) {
        self.windows.insert(
            window,
            DecorationState::Refused {
                reason: DecorationRefusal::WindowType,
                attempts: 0,
                retry_at: None,
            },
        );
    }

    pub(super) fn knows(&self, window: WindowId) -> bool {
        self.windows.contains_key(&window)
    }

    /// How much longer a restore of `windows` must wait for the hides it
    /// follows to settle: until each unconfirmed one has had [`HIDE_SETTLE`],
    /// so never longer than that.
    pub(super) fn settle_wait(&self, windows: &[WindowId], now: Instant) -> Duration {
        windows
            .iter()
            .filter_map(|window| match self.windows.get(window) {
                Some(DecorationState::Hidden {
                    sent,
                    confirmed: false,
                    ..
                }) => Some((*sent + HIDE_SETTLE).saturating_duration_since(now)),
                _ => None,
            })
            .max()
            .unwrap_or_default()
            .min(HIDE_SETTLE)
    }

    /// The nearest instant at which [`Self::request`] answers differently
    /// with no new inventory, given what each window `wants` now: an
    /// unconfirmed hide's settle wait ends (only a restore waits on it), a
    /// rehide's backoff ends, or a refused or failed change is due again. A
    /// state `request` never acts on for that want has no deadline: its
    /// instant would stay in the past and hide every later one.
    /// The loop wakes then; no backend event announces these.
    pub(in crate::wiring) fn next_deadline(
        &self,
        wants: &HashMap<WindowId, (Want, Option<tessera_core::geometry::Insets>)>,
    ) -> Option<Instant> {
        self.windows
            .iter()
            .filter_map(|(window, state)| {
                let (want, extents) = wants.get(window).copied().unwrap_or((Want::Keep, None));
                match (*state, want) {
                    (_, Want::Keep) => None,
                    (DecorationState::Shown, _) => None,
                    (
                        DecorationState::Hidden {
                            sent, confirmed, ..
                        },
                        Want::Restore,
                    ) => (!confirmed).then_some(sent + HIDE_SETTLE),
                    (DecorationState::Hidden { sent, rehides, .. }, Want::Hide) => {
                        let decorated = extents.is_some_and(|e| !bare_insets(e));
                        decorated.then(|| (sent + HIDE_SETTLE).max(sent + backoff(rehides)))
                    }
                    (DecorationState::Refused { retry_at, .. }, Want::Hide) => retry_at,
                    (DecorationState::Refused { .. }, Want::Restore) => None,
                    (
                        DecorationState::Restoring {
                            since, attempts, ..
                        },
                        Want::Restore,
                    ) => Some(since + backoff(attempts)),
                    // `request` asks for the hide at once.
                    (DecorationState::Restoring { .. }, Want::Hide) => None,
                    (DecorationState::Failed { retry_at, .. }, _) => Some(retry_at),
                }
            })
            .min()
    }

    /// Whether the given extents show the window's frame with no
    /// decoration around the client.
    pub(super) fn is_bare(extents: Option<tessera_core::geometry::Insets>) -> bool {
        extents.is_some_and(bare_insets)
    }

    /// The windows that may still carry decorations Tessera hid: the hidden
    /// ones, the ones whose change failed, and the refused ones, which may
    /// have a memento a crashed session left. A window the window manager
    /// never decorates cannot.
    pub(super) fn held_back(&self) -> Vec<WindowId> {
        // The map iterates in a random order; the restore batch follows this
        // list, so it is sorted to keep the order the same on every run.
        let mut windows: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|(_, state)| match state {
                DecorationState::Hidden { .. }
                | DecorationState::Failed { .. }
                | DecorationState::Restoring { .. } => true,
                DecorationState::Refused { reason, .. } => *reason != DecorationRefusal::WindowType,
                DecorationState::Shown => false,
            })
            .map(|(window, _)| *window)
            .collect();
        windows.sort_unstable();
        windows
    }

    pub(super) fn refusal(&self, window: WindowId) -> Option<DecorationRefusal> {
        match self.windows.get(&window) {
            Some(DecorationState::Refused { reason, .. }) => Some(*reason),
            _ => None,
        }
    }

    /// The frame a restore still waiting for the window manager keeps for
    /// the ask that finishes it.
    pub(super) fn held_frame(&self, window: WindowId) -> Option<Rect> {
        match self.windows.get(&window) {
            Some(DecorationState::Restoring { frame, .. }) => *frame,
            _ => None,
        }
    }

    pub(super) fn hold_frame_later(&mut self, window: WindowId, frame: Rect) {
        if let Some(DecorationState::Restoring { frame: slot, .. }) = self.windows.get_mut(&window)
        {
            *slot = Some(frame);
        }
    }
}

/// Whether the frame has no decoration around the client.
pub(super) fn bare(extents: FrameExtents) -> bool {
    extents == FrameExtents::default()
}

pub(super) fn bare_insets(extents: tessera_core::geometry::Insets) -> bool {
    extents == tessera_core::geometry::Insets::default()
}
