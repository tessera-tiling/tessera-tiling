// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK surface of the heads-up display: one undecorated window that
//! hides itself after a short timeout.
//!
//! [`GtkHud`] is what the composition root holds. It hands the tree of each
//! announcement to the factory of the peers (the same one the Preferences
//! window uses), which realizes the card, its thumbnail and its lines inside
//! the window; the window is measured against its card on every announcement.
//! [`hud_stylesheet`] renders the card from the drawn values and keeps it
//! legible on a display without a compositor, where the translucent design
//! cannot be blended against the desktop. The text and the facade the
//! composition root holds live in `tessera_ui::hud`.

mod badge;
mod first_paint;
pub(crate) use first_paint::after_map;
pub mod paint;
pub(crate) use badge::{badge, badge_shadow, place_badge};
pub use paint::CairoVectorPainter;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use crate::preferences::style::GtkThemePalette;
use gtk4::glib;
use gtk4::prelude::*;
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::{
    HUD_BUTTON, HUD_CARD, HUD_TIMEOUT, Hud, HudCard, HudColor, HudDriver, HudNotice, HudPlacement,
    HudSurface, HudWindowLayer, NativeWindow, fit_card, spoken_text,
};
use tessera_ui::stacking::{WindowBackground, WindowStacking};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::EventSink;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::names::{ColorScheme, ColorSpec};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::{Timers, UiRuntimeError, WakeRegistration, WakeTrigger};

use crate::peers::GtkFactory;
use crate::peers::hud::show_sign;
use crate::peers::px;
use crate::preferences::GtkEnvironmentAppearance;

mod shape;
mod style;
mod window;
pub use style::*;
pub use window::RcHudWindow;
pub(crate) use window::*;

/// Where the provider keeps the [`WindowBackground`] its HUD asks, shared between the runtime
/// adapter (which the root fills) and the HUD (which asks).
pub type BackgroundSlot = Rc<RefCell<Option<Rc<dyn WindowBackground>>>>;

/// Where the provider keeps the [`WindowStacking`] its HUD realizes its declared stacking
/// through, shared like [`BackgroundSlot`].
pub type StackingSlot = Rc<RefCell<Option<Rc<dyn WindowStacking>>>>;

/// The CSS classes of the entrance: the same keyframes under two names,
/// swapped on every announcement, so a new name restarts the animation
/// without a frame between removing and adding a class.
const ENTRANCE: [&str; 2] = ["tessera-hud-in-0", "tessera-hud-in-1"];
/// The values a playback test fixes in place of the display's.
#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct ComparisonPin {
    pub size: (u32, u32),
    pub scale: u32,
    pub dark: bool,
    pub drawn: DrawnValues,
}

type ComparisonPainter = Box<dyn Fn(&gtk4::cairo::Context, i32, i32)>;
type SwapCache = Rc<
    RefCell<
        Option<(
            (u32, u32),
            bool,
            DrawnValues,
            tessera_ui::preview::artwork::PreparedSwap<gtk4::cairo::ImageSurface>,
        )>,
    >,
>;
type SwapAttempt = Rc<RefCell<Option<((u32, u32), bool, DrawnValues)>>>;

// The window of the HUD: the live seam the card and its thumbnail read the theme from. Its
// style context is asked when a role is resolved, so a theme change needs neither a listener of
// its own nor a probe widget of its own. The window is weak: a surface that outlives it falls
// back to the core table instead of reading a destroyed widget.
thread_local! {
    static HUD_WINDOW: RefCell<Option<glib::WeakRef<gtk4::Window>>> = const { RefCell::new(None) };
}

/// The HUD the composition root holds: a self-hiding window whose card is realized from the
/// tree of each announcement.
///
/// The tree goes through the same factory of peers as the Preferences window: the window, the
/// thumbnail and the lines are the peers of its nodes, and the factory holds the table from
/// each semantic name to the native value. The surface keeps no text, no order and no rule of
/// its own.
pub struct GtkHud {
    input: tessera_ui::hud::HudInput,
    controls: Rc<RefCell<EventSink>>,
    realizer: RefCell<Realizer<GtkFactory>>,
    window: Rc<HudWindow>,
    driver: HudDriver<RcHudWindow>,
    drawn: DrawnValues,
    localizer: Rc<Localizer>,
    swap_tick: Rc<RefCell<Option<glib::SourceId>>>,
    swap_elapsed: Rc<Cell<u32>>,
    swap_cache: SwapCache,
    swap_attempt: SwapAttempt,
    swap_generation: Rc<Cell<u64>>,
    swap_started: Rc<Cell<Option<std::time::Instant>>>,
    swap_failed: Rc<Cell<bool>>,
    swap_pin: Rc<Cell<Option<ComparisonPin>>>,
    swap_painters: RefCell<Vec<ComparisonPainter>>,
}

impl GtkHud {
    /// Creates the HUD window with an explicit timeout duration; it stays
    /// hidden until a notice is shown. Must run on the GTK main thread of a
    /// live session. `drawn` holds the card the HUD is drawn with.
    ///
    /// The window is built from the tree of a notice with no text, so it exists, empty, before
    /// the first announcement.
    pub fn with_options(
        app: &gtk4::Application,
        drawn: DrawnValues,
        timeout: Duration,
        localizer: &Localizer,
    ) -> Self {
        let localizer = Rc::new(Localizer::with_locale(localizer.locale()));
        let controls: Rc<RefCell<EventSink>> = Rc::new(RefCell::new(Rc::new(|_| {})));
        let current = Rc::clone(&controls);
        let sink: EventSink = Rc::new(move |event| {
            current.borrow()(event);
        });
        let mut realizer = Realizer::new(GtkFactory::new(app, Rc::clone(&localizer), sink));
        realize(
            &mut realizer,
            &Hud::tree(&HudNotice::told(
                tessera_ui::toolkit::component::Level::Info,
                String::new(),
            )),
            &drawn,
            &localizer,
        );
        let window = realizer
            .factory()
            .hud_window()
            .expect("the tree of a notice holds the HUD node");
        window.set_timeout(timeout);
        let driver = HudDriver::new(RcHudWindow(Rc::clone(&window)), HUD_CARD, timeout);
        Self {
            input: Default::default(),
            controls,
            realizer: RefCell::new(realizer),
            window,
            driver,
            drawn,
            localizer,
            swap_tick: Rc::default(),
            swap_elapsed: Rc::default(),
            swap_cache: Rc::default(),
            swap_attempt: Rc::default(),
            swap_generation: Rc::default(),
            swap_started: Rc::default(),
            swap_failed: Rc::default(),
            swap_pin: Rc::default(),
            swap_painters: RefCell::default(),
        }
    }

    /// The HUD window, for callers that need to position it themselves.
    pub fn window(&self) -> &gtk4::Window {
        self.window.window()
    }

    /// The card after resolving the capabilities of its mounted display.
    #[doc(hidden)]
    pub fn card_look(&self) -> HudCard {
        self.window.look().0
    }

    /// The driver that plays the core timeline on the HUD window.
    #[doc(hidden)]
    #[must_use]
    pub fn driver(&self) -> &HudDriver<RcHudWindow> {
        &self.driver
    }

    /// Returns the active timeout duration.
    pub fn timeout(&self) -> Duration {
        self.window.timeout()
    }

    /// Shares the slot the provider fills with the composition root's [`WindowBackground`]:
    /// the HUD may be built before the root hands the port over.
    pub fn set_background_slot(&self, slot: BackgroundSlot) {
        self.window.set_background_slot(slot);
    }

    /// Shares the slot the provider fills with the composition root's [`WindowStacking`], the
    /// counterpart of [`Self::set_background_slot`].
    pub fn set_stacking_slot(&self, slot: StackingSlot) {
        self.window.set_stacking_slot(slot);
    }

    /// Destroys the HUD window and takes its stylesheet and compositing
    /// listener off the display. Calling it again does nothing.
    pub fn destroy(&self) {
        HudSurface::destroy(self);
    }

    /// Makes the comparison prepare for `pin` in place of what the display says.
    #[doc(hidden)]
    pub fn pin_comparison(&self, pin: ComparisonPin) {
        self.swap_pin.set(Some(pin));
    }

    /// Replaces the wall clock: the comparison stays at `elapsed` of its own timeline.
    #[doc(hidden)]
    pub fn advance_comparison(&self, elapsed: Duration) {
        if let Some(source) = self.swap_tick.borrow_mut().take() {
            source.remove();
        }
        let mut clock = tessera_ui::hud::SwapContentTimeline::new(false);
        clock.advance(elapsed);
        self.swap_elapsed.set(clock.elapsed_ms());
    }

    /// Runs the painters of the two pictures on `targets`, each `size` pixels.
    #[doc(hidden)]
    pub fn paint_comparison(&self, targets: [&gtk4::cairo::Context; 2], size: (i32, i32)) {
        for (paint, cr) in self.swap_painters.borrow().iter().zip(targets) {
            paint(cr, size.0, size.1);
        }
    }

    /// Prepared frame sets this card holds.
    #[doc(hidden)]
    #[must_use]
    pub fn retained_comparisons(&self) -> usize {
        usize::from(self.swap_cache.borrow().is_some())
    }

    fn stop_comparison(&self) {
        self.swap_painters.borrow_mut().clear();
        if let Some(source) = self.swap_tick.borrow_mut().take() {
            source.remove();
        }
        self.swap_generation
            .set(self.swap_generation.get().wrapping_add(1));
        self.swap_attempt.borrow_mut().take();
        self.swap_started.set(None);
        self.swap_failed.set(false);
        self.swap_cache.borrow_mut().take();
    }

    fn start_comparison(&self, tree: &Tree) {
        use tessera_ui::preview::artwork::PreparedSwap;
        let Some((now, suggested)) = self.realizer.borrow().factory().comparison_targets(tree)
        else {
            return;
        };
        let (Some(before), Some(after), Some(left), Some(right)) = (
            now.1.borrow().clone(),
            suggested.1.borrow().clone(),
            now.0.upgrade(),
            suggested.0.upgrade(),
        ) else {
            return;
        };
        let reduced = !crate::preferences::pictures::picture::are_animations_enabled();
        self.swap_elapsed.set(0);
        let before = Rc::new(before);
        let after = Rc::new(after);
        let cache = Rc::clone(&self.swap_cache);
        for (area, index) in [(&left, 0), (&right, 1)] {
            let (before, after, cache, elapsed, attempt, generation) = (
                Rc::clone(&before),
                Rc::clone(&after),
                Rc::clone(&cache),
                Rc::clone(&self.swap_elapsed),
                Rc::clone(&self.swap_attempt),
                Rc::clone(&self.swap_generation),
            );
            let expected_generation = generation.get();
            let (left, right) = (left.downgrade(), right.downgrade());
            let started = Rc::clone(&self.swap_started);
            let failed = Rc::clone(&self.swap_failed);
            let drawn = self.drawn;
            let pin = Rc::clone(&self.swap_pin);
            let paint = move |area: &gtk4::DrawingArea,
                              cr: &gtk4::cairo::Context,
                              width: i32,
                              height: i32| {
                if width <= 0 || height <= 0 {
                    return;
                }
                let (size, dark, values) = match pin.get() {
                    Some(pin) => (
                        (pin.size.0 * pin.scale, pin.size.1 * pin.scale),
                        pin.dark,
                        pin.drawn,
                    ),
                    None => {
                        let scale = area.scale_factor().max(1) as u32;
                        (
                            (
                                (width as u32).saturating_mul(scale),
                                (height as u32).saturating_mul(scale),
                            ),
                            crate::preferences::style::is_dark(area),
                            drawn.for_notice(&GtkEnvironmentAppearance),
                        )
                    }
                };
                let key = (size, dark, values);
                let valid =
                    cache
                        .borrow()
                        .as_ref()
                        .is_some_and(|(old_size, old_dark, old_values, _)| {
                            (*old_size, *old_dark, *old_values) == key
                        });
                if !valid && attempt.borrow().as_ref() != Some(&key) {
                    attempt.replace(Some(key));
                    let (before, after, cache, attempt, generation) = (
                        Rc::clone(&before),
                        Rc::clone(&after),
                        Rc::clone(&cache),
                        Rc::clone(&attempt),
                        Rc::clone(&generation),
                    );
                    let (left, right) = (left.clone(), right.clone());
                    let started = Rc::clone(&started);
                    let failed = Rc::clone(&failed);
                    glib::idle_add_local_once(move || {
                        if generation.get() != expected_generation
                            || attempt.borrow().as_ref() != Some(&key)
                        {
                            return;
                        }
                        let frames =
                            PreparedSwap::for_hud(&before, &after, &values, size, dark, reduced)
                                .and_then(|frames| {
                                    frames.map(|frame| {
                                        crate::preferences::pictures::artwork_surface(
                                            frame.pixels.width,
                                            frame.pixels.height,
                                            frame.pixels.rgba,
                                        )
                                    })
                                });
                        if let Some(frames) = frames {
                            if started.get().is_none() {
                                started.set(Some(std::time::Instant::now()));
                            }
                            cache.replace(Some((size, dark, values, frames)));
                            attempt.borrow_mut().take();
                            if let Some(left) = left.upgrade() {
                                left.queue_draw();
                            }
                            if let Some(right) = right.upgrade() {
                                right.queue_draw();
                            }
                        } else {
                            failed.set(true);
                        }
                    });
                }
                let cached = cache.borrow();
                if !valid {
                    return;
                }
                if let Some((_, _, _, frames)) = cached.as_ref() {
                    crate::preferences::pictures::draw_artwork_surface(
                        cr,
                        &frames.at(elapsed.get())[index],
                        f64::from(width),
                        f64::from(height),
                    );
                }
            };
            let paint = Rc::new(paint);
            let draw = Rc::clone(&paint);
            area.set_draw_func(move |area, cr, width, height| draw(area, cr, width, height));
            let area = area.downgrade();
            self.swap_painters
                .borrow_mut()
                .push(Box::new(move |cr, width, height| {
                    if let Some(area) = area.upgrade() {
                        paint(&area, cr, width, height);
                    }
                }));
        }
        left.queue_draw();
        right.queue_draw();
        if reduced {
            return;
        }
        let (left, right) = (left.downgrade(), right.downgrade());
        let started = Rc::clone(&self.swap_started);
        let (tick, elapsed) = (Rc::clone(&self.swap_tick), Rc::clone(&self.swap_elapsed));
        let failed = Rc::clone(&self.swap_failed);
        let window = self.window.window().downgrade();
        let id = glib::timeout_add_local(Duration::from_millis(33), move || {
            if failed.get() || window.upgrade().is_none_or(|window| !window.is_visible()) {
                tick.borrow_mut().take();
                return glib::ControlFlow::Break;
            }
            let mut clock = tessera_ui::hud::SwapContentTimeline::new(false);
            if let Some(started) = started.get() {
                clock.advance(started.elapsed());
            }
            elapsed.set(clock.elapsed_ms());
            if let (Some(left), Some(right)) = (left.upgrade(), right.upgrade()) {
                left.queue_draw();
                right.queue_draw();
                if clock.needs_frame() {
                    return glib::ControlFlow::Continue;
                }
            }
            tick.borrow_mut().take();
            glib::ControlFlow::Break
        });
        self.swap_tick.replace(Some(id));
    }
}

fn realize(
    realizer: &mut Realizer<GtkFactory>,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
) {
    realizer
        .realize(tree, drawn, localizer, Placement::Containers)
        .expect("a container places every node of the HUD tree");
    let factory = realizer.factory();
    factory.show_miniatures(tree);
    if let Some(parts) = HudParts::of(tree)
        && let Some(title) = factory.control_of(&parts.title.id).and_downcast()
    {
        let text = parts
            .title
            .text
            .as_ref()
            .map(|text| text.resolve(localizer));
        let resolved = tessera_ui::toolkit::realize::resolve_tree(
            tree,
            drawn,
            localizer,
            Placement::Containers,
            false,
        )
        .expect("the HUD tree resolves");
        let title_node = resolved
            .into_iter()
            .find(|node| node.id == parts.title.id)
            .expect("the HUD title resolves");
        show_sign(
            &title,
            &text.unwrap_or_default(),
            parts.sign(),
            drawn.hud,
            title_node,
            factory.design(),
        );
    }
}

impl HudSurface for GtkHud {
    /// Realizes `tree` in the card, then shows the window and schedules the auto-hide after the
    /// configured timeout.
    fn input(&self) -> Option<&tessera_ui::hud::HudInput> {
        Some(&self.input)
    }
    fn show(&self, tree: &Tree) {
        self.stop_comparison();
        let press = self.input.arm(tree);
        self.controls.replace(self.driver.controls(press.clone()));
        self.window.press.replace(press);
        realize(
            &mut self.realizer.borrow_mut(),
            tree,
            &self.drawn.for_notice(&GtkEnvironmentAppearance),
            &self.localizer,
        );
        let Some(work) = self.window.work.get() else {
            self.driver.hide();
            return;
        };
        let comparison = HudParts::of(tree).is_some_and(|parts| parts.comparison.is_some());
        self.window.comparison.set(comparison);
        let pictures_fit = if comparison {
            let (look, margin) = self.window.look();
            let available = Rect::new(
                work.x(),
                work.y(),
                work.width().saturating_sub(2 * margin.unsigned_abs()),
                work.height(),
            )
            .unwrap_or(work);
            let room = tessera_ui::hud::fit_swap_card(&look, available, None).text_room;
            let fits = tessera_ui::hud::swap_picture_width(room).is_some();
            let id = tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Hud)
                .child("hud")
                .child("lines")
                .child("comparison");
            if let Some(widget) = self.realizer.borrow().factory().native(&id) {
                widget.set_visible(fits);
            }
            fits
        } else {
            false
        };
        if comparison {
            self.window.card.add_css_class("tessera-hud-comparison");
        } else {
            self.window.card.remove_css_class("tessera-hud-comparison");
        }
        self.window
            .thumbnail
            .set(HudParts::of(tree).is_some_and(|parts| parts.thumbnail.is_some()));
        if tree.root().live.is_some() {
            self.window
                .announce_spoken(&spoken_text(tree, &self.localizer));
        }
        self.window.announced.set(true);
        self.driver
            .trigger(work, &GtkHudTimers, &GtkEnvironmentAppearance);
        if pictures_fit {
            self.start_comparison(tree);
        }
    }
    fn destroy(&self) {
        self.input.current().cancel();
        self.stop_comparison();
        self.driver.destroy();
    }
    fn set_timeout(&self, timeout: Duration) {
        self.window.set_timeout(timeout);
        self.driver.set_hold_duration(timeout);
    }
    fn after_map(&self, place: Box<dyn FnOnce()>) {
        self.window.after_map(place);
    }
    fn placement(&self) -> HudPlacement {
        self.window.placement()
    }
    fn place_within(&self, area: Rect) {
        self.window.place_within(area);
    }
}

#[cfg(test)]
mod tests;
