// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure HUD fade/hold timeline controller and overlay window layer contract.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::geometry::Rect;

use super::HudCard;
use crate::application::Timers;
use crate::toolkit::appearance::EnvironmentAppearance;
use crate::toolkit::names::{ColorScheme, ThemePalette};
use crate::toolkit::paint::{RectF, VectorPainter, paint_hud_card};

/// Toolkit-neutral overlay window layer driven by [`HudTimeline`].
///
/// Providers implement the platform windowing operations (positioning,
/// opacity/scale updates, hiding, destroying) while [`HudTimeline`] owns the
/// fade/hold lifecycle and [`paint_hud_layer_card`] delegates card background
/// painting to [`paint_hud_card`].
pub trait HudWindowLayer {
    /// Places and shows the overlay within `bounds` (screen-root logical coordinates).
    fn show_at(&mut self, bounds: Rect);
    /// Updates the layer's visual opacity (`0.0..=1.0`) and uniform scale.
    fn set_presentation(&mut self, opacity: f64, scale: f64);
    /// Hides the overlay without destroying its backing resources.
    fn hide(&mut self);
    /// Destroys the overlay and releases its backing resources.
    fn destroy(&mut self);
}

/// Paints a HUD card's background and optional border into `painter` via [`paint_hud_card`].
pub fn paint_hud_layer_card(
    painter: &mut dyn VectorPainter,
    card: &HudCard,
    bounds: RectF,
    theme: &dyn ThemePalette,
    scheme: ColorScheme,
) {
    paint_hud_card(painter, card, bounds, theme, scheme);
}

/// Lifecycle phase of [`HudTimeline`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HudPhase {
    /// Not currently displayed.
    Hidden,
    /// Fading and scaling in over `card.fade_in_ms`.
    FadingIn { elapsed: Duration },
    /// Fully visible and holding until `hold_duration` elapses.
    Visible { elapsed: Duration },
    /// Permanently destroyed; subsequent advances remain destroyed.
    Destroyed,
}

/// Snapshot produced by [`HudTimeline::advance`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudStep {
    pub phase: HudPhase,
    pub opacity: f64,
    pub scale: f64,
    pub visible: bool,
    pub changed: bool,
}

/// Pure fade-in and auto-hide lifecycle controller for a HUD overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct HudTimeline {
    card: HudCard,
    hold_duration: Duration,
    phase: HudPhase,
    reduced_motion: bool,
}

impl HudTimeline {
    /// Creates a hidden timeline using `card` fade tokens and `hold_duration`.
    #[must_use]
    pub const fn new(card: HudCard, hold_duration: Duration) -> Self {
        Self {
            card,
            hold_duration,
            phase: HudPhase::Hidden,
            reduced_motion: false,
        }
    }

    /// Configures whether reduced motion skips the fade-in animation.
    #[must_use]
    pub const fn with_reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = reduced_motion;
        self
    }

    /// Updates the hold duration used for subsequent triggers.
    pub const fn set_hold_duration(&mut self, hold_duration: Duration) {
        self.hold_duration = hold_duration;
    }

    /// Updates whether reduced motion skips the fade-in animation.
    pub const fn set_reduced_motion(&mut self, reduced_motion: bool) {
        self.reduced_motion = reduced_motion;
    }

    /// Returns the configured hold duration.
    #[must_use]
    pub const fn hold_duration(&self) -> Duration {
        self.hold_duration
    }

    /// Returns the current lifecycle phase.
    #[must_use]
    pub const fn phase(&self) -> HudPhase {
        self.phase
    }

    /// Returns `true` while the HUD is fading in or visible.
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        matches!(
            self.phase,
            HudPhase::FadingIn { .. } | HudPhase::Visible { .. }
        )
    }

    /// Returns `true` while the next frame differs from this one: the card still fades in.
    #[must_use]
    pub const fn needs_frame(&self) -> bool {
        matches!(self.phase, HudPhase::FadingIn { .. })
    }

    /// Starts (or restarts) the HUD presentation. Ignored if already destroyed.
    pub fn trigger(&mut self) {
        if self.phase == HudPhase::Destroyed {
            return;
        }
        if self.reduced_motion || self.card.fade_in_ms == 0 {
            self.phase = HudPhase::Visible {
                elapsed: Duration::ZERO,
            };
        } else {
            self.phase = HudPhase::FadingIn {
                elapsed: Duration::ZERO,
            };
        }
    }

    /// Hides the HUD immediately unless destroyed.
    pub fn hide(&mut self) {
        if self.phase != HudPhase::Destroyed {
            self.phase = HudPhase::Hidden;
        }
    }

    /// Marks the HUD as destroyed.
    pub fn destroy(&mut self) {
        self.phase = HudPhase::Destroyed;
    }

    /// Current opacity in `0.0..=1.0`.
    #[must_use]
    pub fn opacity(&self) -> f64 {
        match self.phase {
            HudPhase::Hidden | HudPhase::Destroyed => 0.0,
            HudPhase::Visible { .. } => 1.0,
            HudPhase::FadingIn { elapsed } => {
                let fade_ms = f64::from(self.card.fade_in_ms.max(1));
                let progress = (elapsed.as_secs_f64() * 1000.0) / fade_ms;
                self.card.fade_in_ease(progress)
            }
        }
    }

    /// Current uniform scale factor.
    #[must_use]
    pub fn scale(&self) -> f64 {
        let start_scale = f64::from(self.card.fade_in_scale_percent) / 100.0;
        match self.phase {
            HudPhase::Hidden | HudPhase::Destroyed => start_scale,
            HudPhase::Visible { .. } => 1.0,
            HudPhase::FadingIn { .. } => {
                let eased = self.opacity();
                start_scale + (1.0 - start_scale) * eased
            }
        }
    }

    /// Advances the timeline by `dt`, transitioning between fade-in, hold, and hidden.
    pub fn advance(&mut self, dt: Duration) -> HudStep {
        let prev = self.phase;
        let fade_dur = Duration::from_millis(u64::from(self.card.fade_in_ms));
        match self.phase {
            HudPhase::Hidden | HudPhase::Destroyed => {}
            HudPhase::FadingIn { elapsed } => {
                let total = elapsed.saturating_add(dt);
                if total < fade_dur {
                    self.phase = HudPhase::FadingIn { elapsed: total };
                } else {
                    let overflow = total.saturating_sub(fade_dur);
                    if overflow < self.hold_duration {
                        self.phase = HudPhase::Visible { elapsed: overflow };
                    } else {
                        self.phase = HudPhase::Hidden;
                    }
                }
            }
            HudPhase::Visible { elapsed } => {
                let total = elapsed.saturating_add(dt);
                if total < self.hold_duration {
                    self.phase = HudPhase::Visible { elapsed: total };
                } else {
                    self.phase = HudPhase::Hidden;
                }
            }
        }
        HudStep {
            phase: self.phase,
            opacity: self.opacity(),
            scale: self.scale(),
            visible: self.is_visible(),
            changed: self.phase != prev,
        }
    }

    /// Applies the current timeline state to `layer` at `bounds`.
    pub fn sync_layer(&self, layer: &mut dyn HudWindowLayer, bounds: Rect) {
        match self.phase {
            HudPhase::Hidden => layer.hide(),
            HudPhase::Destroyed => layer.destroy(),
            HudPhase::FadingIn { .. } | HudPhase::Visible { .. } => {
                layer.show_at(bounds);
                layer.set_presentation(self.opacity(), self.scale());
            }
        }
    }

    /// Delegates card background rendering to [`paint_hud_card`].
    pub fn paint(
        &self,
        painter: &mut dyn VectorPainter,
        bounds: RectF,
        theme: &dyn ThemePalette,
        scheme: ColorScheme,
    ) {
        paint_hud_layer_card(painter, &self.card, bounds, theme, scheme);
    }
}

/// Content clock for two comparison passes, followed by a stationary final pair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapContentTimeline {
    elapsed: Duration,
}

impl SwapContentTimeline {
    const DURATION: Duration = Duration::from_millis(crate::preview::artwork::PASS_MS as u64 * 2);

    /// Starts a comparison. Reduced motion starts at the final still.
    pub const fn new(reduced_motion: bool) -> Self {
        Self {
            elapsed: if reduced_motion {
                Self::DURATION
            } else {
                Duration::ZERO
            },
        }
    }

    /// Advances without restarting or scheduling past the final still.
    pub fn advance(&mut self, delta: Duration) {
        self.elapsed = self.elapsed.saturating_add(delta).min(Self::DURATION);
    }

    /// Starts an explicit replay, reading the current reduced-motion preference.
    pub fn replay(&mut self, reduced_motion: bool) {
        *self = Self::new(reduced_motion);
    }

    pub fn elapsed_ms(&self) -> u32 {
        self.elapsed.as_millis() as u32
    }

    pub fn needs_frame(&self) -> bool {
        self.elapsed < Self::DURATION
    }

    /// Index of a prepared single-pass frame, or the final still after both passes.
    pub fn frame_index(&self, frame_ms: u32) -> u32 {
        let frame_ms = frame_ms.max(1);
        let pass = crate::preview::artwork::PASS_MS;
        if self.needs_frame() {
            (self.elapsed_ms() % pass) / frame_ms
        } else {
            pass.div_ceil(frame_ms)
        }
    }
}
struct HudDriverInner<L: HudWindowLayer> {
    timeline: HudTimeline,
    layer: L,
    bounds: Option<Rect>,
    generation: u64,
    frame_interval: Duration,
}

/// Toolkit-neutral driver coordinating a [`HudTimeline`], a [`HudWindowLayer`],
/// [`Timers`], and [`EnvironmentAppearance::prefers_reduced_motion`].
pub struct HudDriver<L: HudWindowLayer + 'static> {
    inner: Rc<RefCell<HudDriverInner<L>>>,
}

impl<L: HudWindowLayer + 'static> Clone for HudDriver<L> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

impl<L: HudWindowLayer + 'static> HudDriver<L> {
    /// Default 60 Hz frame step used during fade-in animation.
    pub const DEFAULT_FRAME_INTERVAL: Duration = Duration::from_millis(16);

    /// Creates a new driver owning `layer` with `card` fade tokens and `hold_duration`.
    #[must_use]
    pub fn new(layer: L, card: HudCard, hold_duration: Duration) -> Self {
        Self {
            inner: Rc::new(RefCell::new(HudDriverInner {
                timeline: HudTimeline::new(card, hold_duration),
                layer,
                bounds: None,
                generation: 0,
                frame_interval: Self::DEFAULT_FRAME_INTERVAL,
            })),
        }
    }

    /// Overrides the animation tick interval used during fade-in.
    #[must_use]
    pub fn with_frame_interval(self, interval: Duration) -> Self {
        self.inner.borrow_mut().frame_interval = interval.max(Duration::from_millis(1));
        self
    }

    /// Current lifecycle phase.
    #[must_use]
    pub fn phase(&self) -> HudPhase {
        self.inner.borrow().timeline.phase()
    }

    /// Whether the HUD is currently fading in or visible.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        self.inner.borrow().timeline.is_visible()
    }

    /// Borrows the underlying [`HudWindowLayer`] immutably.
    pub fn with_layer<R>(&self, f: impl FnOnce(&L) -> R) -> R {
        let guard = self.inner.borrow();
        f(&guard.layer)
    }

    /// Borrows the underlying [`HudWindowLayer`] mutably.
    pub fn with_layer_mut<R>(&self, f: impl FnOnce(&mut L) -> R) -> R {
        let mut guard = self.inner.borrow_mut();
        f(&mut guard.layer)
    }

    /// Updates the hold duration for subsequent triggers.
    pub fn set_hold_duration(&self, hold_duration: Duration) {
        self.inner
            .borrow_mut()
            .timeline
            .set_hold_duration(hold_duration);
    }

    /// Triggers (or re-triggers) the HUD at `bounds`, consulting `appearance` for
    /// reduced motion and scheduling fade-in / auto-hide callbacks on `timers`.
    pub fn trigger(
        &self,
        bounds: Rect,
        timers: &dyn Timers,
        appearance: &dyn EnvironmentAppearance,
    ) {
        let reduced_motion = appearance.prefers_reduced_motion();
        let (phase, hold_duration, generation, frame_interval) = {
            let mut guard = self.inner.borrow_mut();
            if guard.timeline.phase() == HudPhase::Destroyed {
                return;
            }
            guard.generation = guard.generation.wrapping_add(1);
            guard.bounds = Some(bounds);
            guard.timeline.set_reduced_motion(reduced_motion);
            guard.timeline.trigger();
            let HudDriverInner {
                timeline, layer, ..
            } = &mut *guard;
            timeline.sync_layer(layer, bounds);
            (
                timeline.phase(),
                timeline.hold_duration(),
                guard.generation,
                guard.frame_interval,
            )
        };

        match phase {
            HudPhase::FadingIn { .. } => {
                let driver = Rc::clone(&self.inner);
                timers.every(
                    frame_interval,
                    Box::new(move || {
                        let mut guard = driver.borrow_mut();
                        if guard.generation != generation {
                            return false;
                        }
                        let Some(active_bounds) = guard.bounds else {
                            return false;
                        };
                        let step = guard.timeline.advance(frame_interval);
                        let HudDriverInner {
                            timeline, layer, ..
                        } = &mut *guard;
                        timeline.sync_layer(layer, active_bounds);
                        matches!(step.phase, HudPhase::FadingIn { .. })
                            || (hold_duration != Duration::MAX
                                && matches!(step.phase, HudPhase::Visible { .. }))
                    }),
                );
            }
            HudPhase::Visible { .. } if hold_duration == Duration::MAX => {}
            HudPhase::Visible { .. } => {
                let driver = Rc::clone(&self.inner);
                timers.once_after(
                    hold_duration,
                    Box::new(move || {
                        let mut guard = driver.borrow_mut();
                        if guard.generation != generation {
                            return;
                        }
                        if let Some(active_bounds) = guard.bounds {
                            guard.timeline.hide();
                            let HudDriverInner {
                                timeline, layer, ..
                            } = &mut *guard;
                            timeline.sync_layer(layer, active_bounds);
                        }
                    }),
                );
            }
            HudPhase::Hidden | HudPhase::Destroyed => {}
        }
    }

    /// Immediately hides the HUD and cancels any pending timer generation.
    pub fn hide(&self) {
        let mut guard = self.inner.borrow_mut();
        guard.generation = guard.generation.wrapping_add(1);
        guard.timeline.hide();
        if let Some(bounds) = guard.bounds {
            let HudDriverInner {
                timeline, layer, ..
            } = &mut *guard;
            timeline.sync_layer(layer, bounds);
        } else {
            guard.layer.hide();
        }
    }

    /// Route the actual button id and invalidate all frames of the consumed presentation.
    pub fn controls(&self, press: super::HudPress) -> crate::toolkit::event::EventSink {
        let driver = Rc::downgrade(&self.inner);
        Rc::new(move |event| {
            if press.control(event)
                && let Some(inner) = driver.upgrade()
            {
                Self { inner }.hide();
            }
        })
    }

    /// What a press on the card does: it runs the action of `press` once and hides the card, so no
    /// pending frame shows it again. It keeps no layer alive: the layer may hold it.
    pub fn on_press(&self, press: super::HudPress) -> Box<dyn Fn()> {
        let activate = self.on_indexed_press(press);
        Box::new(move || activate(0))
    }

    /// A native button index consumes the action and hides the same presentation before dispatch.
    pub fn on_indexed_press(&self, press: super::HudPress) -> impl Fn(usize) + 'static {
        let driver = Rc::downgrade(&self.inner);
        move |index| {
            press.activate_button_dismissing(index, || {
                if let Some(inner) = driver.upgrade() {
                    Self { inner }.hide();
                }
            });
        }
    }

    /// Destroys the HUD permanently and cancels any pending timer generation.
    pub fn destroy(&self) {
        let mut guard = self.inner.borrow_mut();
        guard.generation = guard.generation.wrapping_add(1);
        guard.timeline.destroy();
        if let Some(bounds) = guard.bounds {
            let HudDriverInner {
                timeline, layer, ..
            } = &mut *guard;
            timeline.sync_layer(layer, bounds);
        } else {
            guard.layer.destroy();
        }
    }
}
