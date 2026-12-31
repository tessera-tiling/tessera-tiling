// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use objc2_app_kit::NSAccessibility;
use tessera_ui::toolkit::component::Miniature;

type NativeSwap = tessera_ui::preview::artwork::PreparedSwap<Retained<NSImage>>;

struct ComparisonRun {
    frames: NativeSwap,
    views: [Retained<NSImageView>; 2],
    before: Miniature,
    after: Miniature,
    width: u32,
    scale: f64,
    drawn: DrawnValues,
    reduced: bool,
    accent: Option<[u8; 3]>,
}

fn prepare_swap(
    before: &Miniature,
    after: &Miniature,
    width: u32,
    scale: f64,
    drawn: &DrawnValues,
    reduced: bool,
) -> Option<NativeSwap> {
    let size = (
        (f64::from(width) * scale).ceil() as u32,
        (f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT * scale).ceil() as u32,
    );
    tessera_ui::preview::artwork::PreparedSwap::for_hud(before, after, drawn, size, true, reduced)?
        .map(|frame| prepared_image(frame.pixels, scale))
}

/// The HUD tree realized by the factory of this crate, and the panel it filled. Dropping it
/// hides the panel: the run-loop timers of a fade still hold the driver and would order the
/// panel front again.
pub struct Realized {
    press: Rc<RefCell<tessera_ui::toolkit::event::EventSink>>,
    realizer: RefCell<Realizer<AppKitFactory>>,
    driver: HudDriver<NativeHud>,
    localizer: Rc<Localizer>,
    drawn: DrawnValues,
    mtm: MainThreadMarker,
    comparison_generation: Rc<Cell<u64>>,
}

impl Drop for Realized {
    fn drop(&mut self) {
        self.comparison_generation
            .set(self.comparison_generation.get().wrapping_add(1));
        self.driver.hide();
    }
}

impl Realized {
    /// `None` off the main thread: AppKit objects may only be built there. The panel is
    /// built from the tree of a notice with no text, so it exists, empty, before the first
    /// announcement.
    pub fn new(timeout: Duration, localizer: &Localizer, drawn: DrawnValues) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let localizer = Rc::new(Localizer::with_locale(localizer.locale()));
        let press: Rc<RefCell<tessera_ui::toolkit::event::EventSink>> =
            Rc::new(RefCell::new(Rc::new(|_| {})));
        let current = Rc::clone(&press);
        let factory = AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(move |event| {
                current.borrow()(event);
            }),
        )
        .with_localizer(Rc::clone(&localizer));
        let mut realizer = Realizer::new(factory);
        let empty = Hud::tree(&HudNotice::told(Level::Info, String::new()));
        realize(&mut realizer, &empty, &drawn, &localizer, mtm);
        let driver = MADE
            .with(|made| made.borrow_mut().take())
            .expect("the tree of a notice holds the HUD node");
        driver.set_hold_duration(timeout);
        Some(Self {
            press,
            realizer: RefCell::new(realizer),
            driver,
            localizer,
            drawn,
            mtm,
            comparison_generation: Rc::default(),
        })
    }

    pub(crate) fn hide(&self) {
        self.comparison_generation
            .set(self.comparison_generation.get().wrapping_add(1));
        self.driver.hide();
    }

    pub(crate) fn set_timeout(&self, timeout: Duration) {
        self.driver.set_hold_duration(timeout);
    }

    pub(crate) fn place_at(&self, area: Area) {
        self.driver.with_layer(|native| native.place_at(area));
    }

    /// Realizes `tree` in the card, then shows the panel.
    fn comparison(&self, tree: &Tree) -> Option<ComparisonRun> {
        HudParts::of(tree)?.comparison?;
        let (work, scale) = self
            .driver
            .with_layer(|native| (native.area.get(), native.panel.backingScaleFactor()));
        let work = work?;
        let room = tessera_ui::hud::fit_swap_card(&self.drawn.hud, work, None).text_room;
        let width = tessera_ui::hud::swap_picture_width(room)?;
        let scale = scale.max(1.0);
        let reduced = crate::preferences::widgets::motion::reduce_motion();
        let drawn = self.drawn.for_notice(&AppKitEnvironmentAppearance);
        self.comparison_with(tree, drawn, width, scale, reduced)
    }

    fn comparison_with(
        &self,
        tree: &Tree,
        drawn: DrawnValues,
        width: u32,
        scale: f64,
        reduced: bool,
    ) -> Option<ComparisonRun> {
        let parts = HudParts::of(tree)?.comparison?;
        let (now, suggested) = (
            parts.now.miniature.as_ref()?,
            parts.suggested.miniature.as_ref()?,
        );
        let prepared = prepare_swap(now, suggested, width, scale, &drawn, reduced)?;
        let realizer = self.realizer.borrow();
        let factory = realizer.factory();
        if let Some(arrow) = factory
            .view_of(&parts.arrow.id)
            .and_then(|view| view.downcast::<NSTextField>().ok())
        {
            arrow.setStringValue(&NSString::from_str(tessera_ui::hud::swap_arrow(
                self.localizer.text_direction(),
            )));
        }
        let views = [
            comparison_view(factory, parts.now)?,
            comparison_view(factory, parts.suggested)?,
        ];
        for (view, node) in views.iter().zip([parts.now, parts.suggested]) {
            view.setAccessibilityElement(true);
            if let Some(name) = &node.accessible_name {
                view.setAccessibilityLabel(Some(&NSString::from_str(
                    &name.resolve(&self.localizer),
                )));
            }
        }
        for (view, image) in views.iter().zip(prepared.at(0)) {
            view.setImage(Some(image));
        }
        Some(ComparisonRun {
            frames: prepared,
            views,
            before: now.clone(),
            after: suggested.clone(),
            width,
            scale,
            drawn,
            reduced,
            accent: tessera_ui::accent::raw_accent_in_force(true),
        })
    }

    pub fn present(&self, tree: &Tree, press: tessera_ui::hud::HudPress) {
        let generation = self.comparison_generation.get().wrapping_add(1);
        self.comparison_generation.set(generation);
        self.driver.with_layer(|native| {
            native.panel.setIgnoresMouseEvents(!press.enabled());
            native.panel.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | if press.enabled() {
                        NSWindowCollectionBehavior::ParticipatesInCycle
                    } else {
                        NSWindowCollectionBehavior::IgnoresCycle
                    },
            );
        });
        self.press.replace(self.driver.controls(press));
        realize(
            &mut self.realizer.borrow_mut(),
            tree,
            &self.drawn.for_notice(&AppKitEnvironmentAppearance),
            &self.localizer,
            self.mtm,
        );
        let mark = HudParts::of(tree)
            .and_then(|parts| parts.mark)
            .and_then(|mark| self.realizer.borrow().factory().view_of(&mark.id));
        self.driver.with_layer(|native| {
            draw_buttons(&native.content, &self.drawn);
            if let Some(mark) = &mark {
                native.badge.hold(mark);
            }
        });
        let comparison = self.comparison(tree);
        if HudParts::of(tree).is_some_and(|parts| parts.comparison.is_some()) {
            let id = tessera_ui::toolkit::id::NodeId::root(Surface::Hud)
                .child("hud")
                .child("lines")
                .child("comparison");
            if let Some(view) = self.realizer.borrow().factory().view_of(&id) {
                view.setHidden(comparison.is_none());
            }
        }
        show_with_driver(&self.driver, tree);
        if let Some(run) = comparison {
            let started = std::time::Instant::now();
            let run = Rc::new(RefCell::new(run));
            let panel = self.driver.with_layer(|native| native.panel.clone());
            let initial = run.borrow().frames.frame_ms;
            let animated = Rc::clone(&run);
            let generation_cell = Rc::clone(&self.comparison_generation);
            tessera_ui::Timers::every(
                &RunLoopTimers,
                Duration::from_millis(u64::from(initial)),
                Box::new(move || {
                    if generation_cell.get() != generation {
                        return false;
                    }
                    let elapsed = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
                    let run = animated.borrow();
                    show_frame(&run, elapsed);
                    elapsed < run.frames.duration_ms
                }),
            );
            let generation_cell = Rc::clone(&self.comparison_generation);
            let base = self.drawn;
            tessera_ui::Timers::every(
                &RunLoopTimers,
                Duration::from_millis(250),
                Box::new(move || {
                    if generation_cell.get() != generation || !panel.isVisible() {
                        return false;
                    }
                    let scale = panel.backingScaleFactor().max(1.0);
                    let drawn = base.for_notice(&AppKitEnvironmentAppearance);
                    let accent = tessera_ui::accent::raw_accent_in_force(true);
                    let mut run = run.borrow_mut();
                    if (run.scale, run.drawn, run.accent) != (scale, drawn, accent) {
                        run.scale = scale;
                        run.drawn = drawn;
                        run.accent = accent;
                        // Reduce Motion is the one of the moment the offer opened: a change
                        // meanwhile would leave a still offer on a frame of the motion.
                        if let Some(frames) = prepare_swap(
                            &run.before,
                            &run.after,
                            run.width,
                            scale,
                            &drawn,
                            run.reduced,
                        ) {
                            run.frames = frames;
                            let elapsed =
                                u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
                            for (view, image) in run.views.iter().zip(run.frames.at(elapsed)) {
                                view.setImage(Some(image));
                            }
                        }
                    }
                    true
                }),
            );
        }
    }
}

/// The title label of the card `tree` draws, laid out as the panel is shown, the panel left off
/// screen. `None` off the main thread or where the card draws no sign.
#[doc(hidden)]
pub fn notice_title_for_test(
    tree: &Tree,
    localizer: &Localizer,
    drawn: DrawnValues,
    screen: u32,
) -> Option<Retained<NSTextField>> {
    fn signed(view: &NSView) -> Option<Retained<NSTextField>> {
        view.subviews().iter().find_map(|child| {
            child
                .downcast_ref::<NSTextField>()
                .filter(|label| {
                    label
                        .subviews()
                        .iter()
                        .any(|sign| sign.downcast_ref::<NSImageView>().is_some())
                })
                .map(|label| label.retain())
                .or_else(|| signed(&child))
        })
    }
    let card = Realized::new(Duration::ZERO, localizer, drawn)?;
    card.place_at(Area::new(0, 0, screen, 900)?);
    realize(
        &mut card.realizer.borrow_mut(),
        tree,
        &card.drawn,
        &card.localizer,
        card.mtm,
    );
    card.driver.with_layer(|native| {
        native.prepare_card(tree);
        signed(&native.content)
    })
}

fn show_frame(run: &ComparisonRun, elapsed_ms: u32) {
    for (view, image) in run.views.iter().zip(run.frames.at(elapsed_ms)) {
        view.setImage(Some(image));
    }
}

/// The comparison of a card that is never shown: playback tests read its two image views at
/// the size, scale and instant they choose. No window is ordered in and no timer runs.
#[doc(hidden)]
pub struct ComparisonProbe {
    card: Realized,
    run: Option<ComparisonRun>,
}

impl ComparisonProbe {
    pub fn new(localizer: &Localizer, drawn: DrawnValues) -> Option<Self> {
        let card = Realized::new(Duration::from_secs(8), localizer, drawn)?;
        Some(Self { card, run: None })
    }

    /// Prepares the offer of `tree`, its pictures `width` points wide.
    pub fn offer(
        &mut self,
        tree: &Tree,
        drawn: &DrawnValues,
        width: u32,
        scale: f64,
        reduced: bool,
    ) -> bool {
        self.run = None;
        realize(
            &mut self.card.realizer.borrow_mut(),
            tree,
            drawn,
            &self.card.localizer,
            self.card.mtm,
        );
        self.run = self
            .card
            .comparison_with(tree, *drawn, width, scale, reduced);
        self.run.is_some()
    }

    pub fn advance(&self, elapsed_ms: u32) {
        if let Some(run) = &self.run {
            show_frame(run, elapsed_ms);
        }
    }

    pub fn views(&self) -> Option<[Retained<NSImageView>; 2]> {
        self.run.as_ref().map(|run| run.views.clone())
    }

    /// Prepared frame sets the card holds.
    pub fn retained(&self) -> usize {
        usize::from(self.run.is_some())
    }

    pub fn close(&mut self) {
        self.run = None;
        self.card.hide();
    }
}
