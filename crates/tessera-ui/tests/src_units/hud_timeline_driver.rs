// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_ui::application::{Timers, UiRuntimeError, WakeRegistration, WakeTrigger};
use tessera_ui::hud::*;
use tessera_ui::toolkit::appearance::EnvironmentAppearance;
use tessera_ui::toolkit::names::ColorScheme;

#[derive(Default)]
struct FakeLayer {
    shown: Vec<Rect>,
    presentations: Vec<(f64, f64)>,
    hidden: usize,
    destroyed: usize,
}

impl HudWindowLayer for FakeLayer {
    fn show_at(&mut self, bounds: Rect) {
        self.shown.push(bounds);
    }

    fn set_presentation(&mut self, opacity: f64, scale: f64) {
        self.presentations.push((opacity, scale));
    }

    fn hide(&mut self) {
        self.hidden += 1;
    }

    fn destroy(&mut self) {
        self.destroyed += 1;
    }
}

#[derive(Default)]
struct FakeTimers {
    repeating: RefCell<Vec<Box<dyn FnMut() -> bool>>>,
    once: RefCell<Vec<Box<dyn FnOnce()>>>,
}

impl FakeTimers {
    fn tick_repeating(&self) {
        let mut list = std::mem::take(&mut *self.repeating.borrow_mut());
        list.retain_mut(|cb| cb());
        self.repeating.borrow_mut().extend(list);
    }

    fn flush_once(&self) {
        let list = std::mem::take(&mut *self.once.borrow_mut());
        for cb in list {
            cb();
        }
    }
}

impl Timers for FakeTimers {
    fn every(&self, _interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        self.repeating.borrow_mut().push(callback);
    }

    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError> {
        Err(UiRuntimeError::Unsupported)
    }

    fn once_after(&self, _delay: Duration, callback: Box<dyn FnOnce()>) {
        self.once.borrow_mut().push(callback);
    }
}

struct FakeAppearance {
    reduced_motion: bool,
}

impl EnvironmentAppearance for FakeAppearance {
    fn color_scheme(&self) -> ColorScheme {
        ColorScheme::Dark
    }

    fn prefers_reduced_motion(&self) -> bool {
        self.reduced_motion
    }
}

#[test]
fn hud_driver_coordinates_fade_in_and_auto_hide_via_timers() {
    let timers = FakeTimers::default();
    let bounds = Rect::new(0, 0, 200, 80).expect("non-zero rect");
    let driver = HudDriver::new(FakeLayer::default(), HUD_CARD, Duration::from_millis(100))
        .with_frame_interval(Duration::from_millis(50));

    driver.trigger(
        bounds,
        &timers,
        &FakeAppearance {
            reduced_motion: false,
        },
    );
    assert!(matches!(driver.phase(), HudPhase::FadingIn { .. }));

    // Advance past fade_in (160ms) + hold (100ms) in 50ms steps.
    for _ in 0..6 {
        timers.tick_repeating();
    }
    assert_eq!(driver.phase(), HudPhase::Hidden);
    assert!(!driver.is_visible());
    driver.with_layer(|layer| assert!(layer.hidden >= 1));
}

#[test]
fn hud_driver_respects_reduced_motion_and_cancels_stale_timers_on_retrigger() {
    let timers = FakeTimers::default();
    let bounds = Rect::new(0, 0, 200, 80).expect("non-zero rect");
    let driver = HudDriver::new(FakeLayer::default(), HUD_CARD, Duration::from_millis(100));

    driver.trigger(
        bounds,
        &timers,
        &FakeAppearance {
            reduced_motion: true,
        },
    );
    assert_eq!(
        driver.phase(),
        HudPhase::Visible {
            elapsed: Duration::ZERO
        }
    );

    // Retriggering bumps generation, so flushing the first timer does not hide.
    driver.trigger(
        bounds,
        &timers,
        &FakeAppearance {
            reduced_motion: true,
        },
    );
    assert_eq!(timers.once.borrow().len(), 2);
    let first = timers.once.borrow_mut().remove(0);
    first();
    assert!(driver.is_visible());

    // Flushing the second (current) timer hides the HUD.
    timers.flush_once();
    assert_eq!(driver.phase(), HudPhase::Hidden);

    driver.destroy();
    assert_eq!(driver.phase(), HudPhase::Destroyed);
}
