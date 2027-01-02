// SPDX-License-Identifier: GPL-3.0-or-later
//! Carrying the policy out: the changes a flush asks the adapter for.

use super::*;

impl App {
    /// One step of the decoration policy: asks the adapter for the changes
    /// the tiling now calls for.
    ///
    /// A change moves the frame of a tiled window off its tile: without
    /// decorations the frame shrinks to the client, with them it grows
    /// around it. The window's frame order still stands, so the conciliator
    /// sees the divergence with the next inventory and asks for the tile
    /// again, and the client fills it. Nothing else re-plans.
    ///
    /// Called at the start of every flush. It asks the facet nothing while
    /// nothing changed, and a failure is recorded for a later attempt, never
    /// returned: the tiling goes on.
    pub(in crate::wiring) fn apply_window_decorations(&mut self) {
        let Ok(facet) = self.backend.decorations() else {
            return;
        };
        let now = self.clock.now();
        let hide_tiled = self.hides_tiled_decorations();
        let tiled_outputs = self.state.tiled_outputs();
        let planned: HashSet<WindowId> = self
            .frames
            .frame_plan(&self.state)
            .into_iter()
            .map(|placement| placement.window)
            .collect();
        let mut hide = Vec::new();
        let mut restore = Vec::new();
        for window in self.state.windows.values() {
            if !self.decorations.knows(window.id()) && never_decorated(&self.backend, window.id()) {
                self.decorations.exclude(window.id());
                continue;
            }
            let want = self.wanted(window, hide_tiled, &tiled_outputs);
            match self
                .decorations
                .request(window.id(), window.observed.extents, want, now)
            {
                Some(Decorations::Hidden) => hide.push(window.id()),
                Some(Decorations::Restored) => restore.push(window.id()),
                None => {}
            }
        }
        // A window that left the inventory bare is restored once, unless it
        // is back and was asked at first sight above. Gone is the usual
        // answer, and it is not a failure.
        let forgotten: Vec<WindowId> = std::mem::take(&mut self.decorations.forgotten)
            .into_iter()
            .filter(|window| {
                !self.decorations.knows(*window)
                    && !hide.contains(window)
                    && !restore.contains(window)
            })
            .collect();
        if !forgotten.is_empty() {
            for (window, result) in forgotten.iter().zip(facet.restore_all(&forgotten)) {
                warn_restore_failed(
                    *window,
                    result,
                    &self
                        .localizer
                        .text(LOG_DECORATIONS_RESTORE_FORGOTTEN_FAILED),
                );
            }
        }
        let mut released = Vec::new();
        for window in hide {
            self.state.record_first_frame(window);
            let result = facet.set_decorations(window, Decorations::Hidden);
            if matches!(
                &result,
                Err(BackendError::DecorationsRefused {
                    reason: DecorationRefusal::ClientSide | DecorationRefusal::Shaped,
                    ..
                })
            ) {
                released.push(window);
            }
            self.decorations
                .record(window, Decorations::Hidden, result, &self.localizer, now);
        }
        if !released.is_empty() {
            // A window refused while it has a memento (a crashed session
            // hid it) would stay bare for good. One restore gives it back,
            // and costs a property read when there is no memento. The state
            // stays `Refused`, so the hide is not asked again. A fullscreen
            // window is not released: its restore cannot succeed.
            for (window, result) in released.iter().zip(facet.restore_all(&released)) {
                warn_restore_failed(
                    *window,
                    result,
                    &self.localizer.text(LOG_DECORATIONS_RELEASE_FAILED),
                );
            }
        }
        if !restore.is_empty() {
            // A bare window the plan holds no tile for grows its frame
            // outward around a client that stays put: its frame now is the
            // one to keep. A window that is away gets no frame order: it
            // stays where it is, and the plan answers for it when it returns.
            // A restore still waiting for the frame carries the frame to its
            // next ask.
            let held: Vec<Option<Rect>> = restore
                .iter()
                .map(|window| {
                    let bare = (decorations::policy::DecorationPolicy::is_bare(
                        self.state.window(*window).and_then(|w| w.observed.extents),
                    ) && !planned.contains(window)
                        && !self.state.window(*window).is_some_and(is_away))
                    .then(|| {
                        self.frames
                            .observed()
                            .iter()
                            .find(|seen| seen.window == *window)
                            .map(|seen| seen.frame)
                    })
                    .flatten();
                    bare.or_else(|| self.decorations.held_frame(*window))
                })
                .collect();
            let mut bare_frames = Vec::new();
            for ((window, held), result) in
                restore.iter().zip(held).zip(facet.restore_all(&restore))
            {
                let waiting = matches!(result, Ok(OperationResult::Partial { .. }));
                self.decorations.record(
                    *window,
                    Decorations::Restored,
                    result,
                    &self.localizer,
                    now,
                );
                match held {
                    Some(frame) if waiting => self.decorations.hold_frame_later(*window, frame),
                    Some(frame) => bare_frames.push((*window, frame)),
                    None => {}
                }
            }
            self.hold_frames(bare_frames);
        }
    }

    /// Asks for `frames` again once the decorations are back, so each
    /// client shrinks inside the frame it had instead of the frame growing
    /// around it.
    ///
    /// A one-off frame order, like a floating window's move to another
    /// output: the conciliator sends it against a fresh inventory read (the
    /// restore changed the frames since the last one), and keeps it until
    /// the window shows it or the budget is spent, so a window the user
    /// moves later is adopted. A failure is
    /// logged, never returned: the window keeps its decorations.
    fn hold_frames(&mut self, frames: Vec<(WindowId, Rect)>) {
        if self.monitors.held() {
            return;
        }
        if frames.is_empty() {
            return;
        }
        match self.backend.snapshot() {
            Ok(snapshot) => self.capture(&snapshot),
            Err(error) => {
                tracing::warn!(
                    %error,
                    "{}",
                    self.localizer.text(LOG_DECORATIONS_HOLD_FRAMES_SNAPSHOT_FAILED)
                );
                return;
            }
        }
        for (window, frame) in frames {
            self.frames.conciliator.order_frame(window, frame);
        }
        if let Err(failure) = self.reconcile_now() {
            tracing::warn!(
                error = ?failure.into_app_error(),
                "{}",
                self.localizer.text(LOG_DECORATIONS_HOLD_FRAMES_RECONCILE_FAILED)
            );
        }
    }

    /// What the preferences window offers for decorations: nothing when the
    /// adapter cannot hide them; otherwise why tiled windows keep theirs,
    /// one localized line per reason.
    pub(in crate::wiring) fn decorations_support(&self) -> DecorationsSupport {
        if self.backend.decorations().is_err() {
            return DecorationsSupport::Unsupported;
        }
        let hide_tiled = self.hides_tiled_decorations();
        let tiled_outputs = self.state.tiled_outputs();
        let refused: Vec<DecorationRefusal> = self
            .state
            .windows
            .values()
            .filter(|window| self.wanted(window, hide_tiled, &tiled_outputs) == Want::Hide)
            .filter_map(|window| self.decorations.refusal(window.id()))
            .collect();
        let refusals = DecorationRefusal::ALL
            .into_iter()
            .filter_map(|reason| {
                let count = refused.iter().filter(|r| **r == reason).count();
                (count > 0).then(|| {
                    let mut args = tessera_i18n::FluentArgs::new();
                    args.set("count", count);
                    self.localizer
                        .text_with(decoration_refusal_id(reason), &args)
                })
            })
            .collect();
        DecorationsSupport::Supported { refusals }
    }

    /// The decoration policy's nearest deadline, judged by what each window
    /// wants now.
    pub(in crate::wiring) fn decorations_deadline(&self) -> Option<Instant> {
        let hide_tiled = self.hides_tiled_decorations();
        let tiled_outputs = self.state.tiled_outputs();
        let wants: HashMap<WindowId, (Want, Option<tessera_core::geometry::Insets>)> = self
            .state
            .windows
            .values()
            .map(|window| {
                (
                    window.id(),
                    (
                        self.wanted(window, hide_tiled, &tiled_outputs),
                        window.observed.extents,
                    ),
                )
            })
            .collect();
        self.decorations.next_deadline(&wants)
    }

    fn hides_tiled_decorations(&self) -> bool {
        self.store
            .config
            .preferences()
            .is_ok_and(|prefs| prefs.window_decorations == WindowDecorations::HideTiled)
    }

    /// What the policy wants for `window`.
    fn wanted(&self, window: &Window, hide_tiled: bool, tiled_outputs: &[OutputId]) -> Want {
        decoration_want(
            window,
            hide_tiled,
            self.state.policy.tiling_enabled,
            tiled_outputs,
        )
    }
}

/// Whether the core policy excludes this window type from decoration changes.
fn never_decorated(backend: &BackendSession, window: WindowId) -> bool {
    backend
        .window_metadata(window)
        .ok()
        .flatten()
        .is_some_and(|metadata| tessera_core::rules::never_decorated(metadata.window_types))
}
