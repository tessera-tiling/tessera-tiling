// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use super::Area;
use super::badge::{BadgeWindow, take_away};
use crate::peers::AppKitFactory;
use crate::platform::AppKitEnvironmentAppearance;
use crate::preferences::widgets::window_level;
use crate::preferences::widgets::{decorative, pin_all, weighted_font};
use crate::thumbnail;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{
    NSAccessibility, NSAppearance, NSAppearanceCustomization, NSAppearanceNameVibrantDark,
    NSBackingStoreType, NSBox, NSBoxType, NSColor, NSImage, NSImageResizingMode, NSImageView,
    NSLayoutAttribute, NSLayoutConstraintOrientation, NSPanel, NSScreen, NSStackView,
    NSStackViewGravity, NSTextField, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView, NSWindowAnimationBehavior, NSWindowCollectionBehavior,
    NSWindowStyleMask,
};
use objc2_foundation::{NSEdgeInsets, NSNumber, NSPoint, NSRange, NSRect, NSSize, NSString};
use objc2_quartz_core::{
    CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CATransform3D,
    NSValueCATransform3DAdditions,
};
use tessera_i18n::Localizer;
use tessera_ui::UnsupportedOpener;
use tessera_ui::hud::{Hud, HudCard, HudDriver, HudNotice, HudPlacement, HudSurface, fit_card};
use tessera_ui::toolkit::component::{Level, Miniature, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui::toolkit::realize::{Placement, Realizer};

mod draw;
use draw::*;

struct RunLoopTimers;

impl tessera_ui::Timers for RunLoopTimers {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        crate::platform::runloop::every(interval, callback);
    }

    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        crate::platform::runloop::register_wake(&crate::platform::fault::NoFaults, callback)
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        crate::platform::runloop::once_after(delay, callback);
    }
}

/// `spec` as the card draws it: from the dark table in both schemes.
fn dark_color(spec: tessera_ui::toolkit::names::ColorSpec) -> Retained<NSColor> {
    let color = spec.resolve(tessera_ui::hud::HUD_SCHEME == tessera_ui::ColorScheme::Dark);
    NSColor::colorWithSRGBRed_green_blue_alpha(
        f64::from(color.red) / 255.0,
        f64::from(color.green) / 255.0,
        f64::from(color.blue) / 255.0,
        f64::from(color.alpha_percent) / 100.0,
    )
}

/// The panel and what it keeps between two notices.
pub struct NativeHud {
    mtm: MainThreadMarker,
    panel: Retained<NSPanel>,
    /// The panel's content view: the material and the card's content side by side.
    root: Retained<NSView>,
    /// The node of the HUD: its thumbnail and lines are placed in it.
    content: Retained<NSStackView>,
    /// The mark of Tessera, over the top edge of the card.
    badge: BadgeWindow,
    /// Over the material: the card's background colour.
    background: Retained<NSBox>,
    /// The card the content is padded and spaced by.
    look: Cell<HudCard>,
    /// The language the summary the panel announces is resolved in.
    localizer: Rc<Localizer>,
    /// The work area the core last handed over: the library picks no screen, so without
    /// one nothing is drawn.
    area: Cell<Option<Area>>,
}

impl NativeHud {
    /// The panel, hidden, around `content`, the stack the HUD node holds its children in.
    pub fn new(
        mtm: MainThreadMarker,
        localizer: Rc<Localizer>,
        content: Retained<NSStackView>,
        look: &HudCard,
    ) -> Self {
        // An AppKit init placeholder: `show` sizes the content to the card and places it.
        let rect = NSRect::ZERO;
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            rect,
            style,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: the driver owns the retained panel until destroy.
        unsafe { panel.setReleasedWhenClosed(false) };
        // The core declares where the HUD stacks; the library only maps that value.
        panel.setLevel(window_level(Surface::Hud));
        panel.setIgnoresMouseEvents(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        // The window's shadow follows the card's rounded mask.
        panel.setHasShadow(true);
        panel.setHidesOnDeactivate(false);
        // The card fades in itself; the window's own animation would add another.
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );

        let card = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), rect);
        card.setMaterial(NSVisualEffectMaterial::HUDWindow);
        card.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        // Always active: the panel never activates the app, so "follows window" would
        // draw it inactive.
        card.setState(NSVisualEffectState::Active);
        // SAFETY: an AppKit name constant, never mutated.
        let vibrant_dark = unsafe { NSAppearanceNameVibrantDark };
        card.setAppearance(NSAppearance::appearanceNamed(vibrant_dark).as_deref());
        // A layer's corner radius does not clip a behind-window blur; the mask does.
        card.setMaskImage(Some(&rounded_mask(f64::from(look.radius))));
        card.setWantsLayer(true);
        // The material, the background and the content are siblings: a label inside the
        // material draws through its vibrancy and comes out dim; beside it, it draws as it is.
        let root = NSView::new(mtm);
        root.setWantsLayer(true);
        // The card is dark in both schemes, so its labels draw as in the dark one.
        root.setAppearance(NSAppearance::appearanceNamed(vibrant_dark).as_deref());
        let background = NSBox::new(mtm);
        background.setBoxType(NSBoxType::Custom);
        pin_all(&card, &root);
        pin_all(&background, &root);
        pin_all(&content, &root);
        panel.setContentView(Some(&root));
        let hud = Self {
            mtm,
            panel,
            root,
            content,
            badge: BadgeWindow::new(mtm),
            background,
            look: Cell::new(*look),
            localizer,
            area: Cell::new(None),
        };
        hud.pad();
        hud
    }

    /// Pads the content and spaces its parts as the card says.
    fn pad(&self) {
        let look = self.look.get();
        self.background
            .setFillColor(&dark_color(look.material_fill()));
        let (width, [r, g, b, alpha]) = look.material_border();
        self.background.setBorderWidth(width);
        self.background
            .setBorderColor(&NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, alpha));
        self.background.setCornerRadius(f64::from(look.radius));
        self.content.setSpacing(f64::from(look.spacing));
        self.content.setEdgeInsets(NSEdgeInsets {
            top: f64::from(look.padding_top),
            left: f64::from(look.padding_left),
            bottom: f64::from(look.padding_bottom),
            right: f64::from(look.padding_right),
        });
    }

    /// The card changed: pads and spaces the content again, and the content stands
    /// centered in its room beside the thumbnail the way the design draws it.
    fn restyle(&self, look: &HudCard) {
        self.look.set(*look);
        self.pad();
        self.content.setAlignment(NSLayoutAttribute::CenterY);
        center_text_block(&self.content);
    }

    /// The next presentation appears on `area`, the work area the core picked
    /// (screen-root coordinates, top-left origin) until it names another.
    pub fn place_at(&self, area: Area) {
        self.area.set(Some(area));
    }

    /// Measures `tree` against the current work area and returns its summary and fitted card
    /// bounds (if it fits).
    pub fn prepare_card(&self, tree: &Tree) -> (String, Option<Area>) {
        let look = self.look.get();
        let summary = tree
            .root()
            .text
            .as_ref()
            .map(|text| text.resolve(&self.localizer))
            .unwrap_or_default();
        let comparison = HudParts::of(tree).is_some_and(|parts| parts.comparison.is_some());
        let thumbnail =
            !comparison && HudParts::of(tree).is_some_and(|parts| parts.thumbnail.is_some());
        if comparison {
            self.content.setEdgeInsets(NSEdgeInsets {
                top: f64::from(tessera_ui::hud::SWAP_CARD_PADDING_TOP),
                left: f64::from(tessera_ui::hud::SWAP_CARD_PADDING_X),
                bottom: f64::from(tessera_ui::hud::SWAP_CARD_PADDING_BOTTOM),
                right: f64::from(tessera_ui::hud::SWAP_CARD_PADDING_X),
            });
        }
        // No area named, or no screen to flip the origin against: nothing is drawn.
        let Some((work, _)) = self.area.get().zip(self.primary_height()) else {
            return (summary, None);
        };
        // The core says how much room a line of text has; AppKit wraps it there.
        let room = if comparison {
            tessera_ui::hud::fit_swap_card(&look, work, None).text_room
        } else {
            fit_card(&look, work, thumbnail, None).text_room
        };
        wrap_text_at(&self.content, f64::from(room));
        let indent = f64::from(look.sign + look.sign_gap);
        size_signed_title(&self.content, indent, f64::from(room));
        // AppKit lays the lines out once, so they can be measured; the core then sizes
        // and places the card around what it measured.
        self.content.setAlignment(NSLayoutAttribute::CenterY);
        center_text_block(&self.content);
        let fit = self.content.fittingSize();
        self.panel
            .setContentSize(NSSize::new(fit.width.ceil(), fit.height.ceil()));
        self.root.layoutSubtreeIfNeeded();
        let (text_width, text_height) = text_block(&self.content);
        let measured = (text_width.ceil() as u32, text_height.ceil() as u32);
        let card = if comparison {
            let padding =
                tessera_ui::hud::SWAP_CARD_PADDING_TOP + tessera_ui::hud::SWAP_CARD_PADDING_BOTTOM;
            tessera_ui::hud::fit_swap_card(
                &look,
                work,
                Some((fit.height.ceil() as u32).saturating_sub(padding)),
            )
            .card
        } else {
            fit_card(&look, work, thumbnail, Some(measured)).card
        };
        (summary, card)
    }

    /// The height of the primary screen: the one number that flips AppKit's bottom-left
    /// origin into the screen-root space the core's area is in (a change of origin).
    fn primary_height(&self) -> Option<f64> {
        Some(
            NSScreen::screens(self.mtm)
                .iter()
                .next()?
                .frame()
                .size
                .height,
        )
    }

    pub fn hide(&self) {
        take_away(&self.panel);
    }

    /// The opacity the panel shows now; `None` while it is not on screen.
    #[must_use]
    pub fn shown_opacity(&self) -> Option<f64> {
        self.panel.isVisible().then(|| self.panel.alphaValue())
    }
}

impl tessera_ui::hud::HudWindowLayer for NativeHud {
    fn show_at(&mut self, bounds: Area) {
        // The driver calls this on every frame of the fade: only a show of a hidden card enters.
        let entering = !self.panel.isVisible();
        let size = (f64::from(bounds.width()), f64::from(bounds.height()));
        self.panel.setContentSize(NSSize::new(size.0, size.1));
        self.root.layoutSubtreeIfNeeded();
        if let Some(primary_height) = self.primary_height() {
            // AppKit's origin is the bottom-left corner of the primary screen.
            let y = primary_height - f64::from(bounds.y()) - size.1;
            self.panel
                .setFrameOrigin(NSPoint::new(f64::from(bounds.x()), y));
        }
        let direction = self.localizer.text_direction();
        self.badge.place(&self.panel, &self.look.get(), direction);
        // Both layers start at the bottom left corner of the card, so they move as one.
        for layer in [self.root.layer(), self.badge.layer()].iter().flatten() {
            if crate::preferences::widgets::motion::reduce_motion() {
                // "Reduce motion": the card appears at once, without the fade and
                // growth of an earlier show that may still run.
                layer.removeAllAnimations();
            } else if entering {
                enter(layer, size, &self.look.get());
            }
        }
        self.panel.orderFrontRegardless();
        self.badge.show_on(&self.panel);
        // The shadow is cut from the content's shape, which the new size changed.
        self.panel.invalidateShadow();
    }

    fn set_presentation(&mut self, opacity: f64, scale: f64) {
        for panel in [&self.panel, &self.badge.panel] {
            panel.setAlphaValue(opacity.clamp(0.0, 1.0));
        }
        for layer in [self.root.layer(), self.badge.layer()].iter().flatten() {
            layer.setTransform(CATransform3D::new_scale(scale, scale, 1.0));
        }
    }

    fn hide(&mut self) {
        Self::hide(self);
    }

    fn destroy(&mut self) {
        take_away(&self.panel);
        self.panel.close();
    }
}

fn show_with_driver(driver: &HudDriver<NativeHud>, tree: &Tree) {
    let (summary, bounds) = driver.with_layer(|native| native.prepare_card(tree));
    if let Some(bounds) = bounds {
        driver.trigger(bounds, &RunLoopTimers, &AppKitEnvironmentAppearance);
    } else {
        driver.hide();
    }
    if tree.root().live.is_some() {
        driver.with_layer(|native| crate::announce::announce(&native.panel, &summary));
    }
}

/// The peer of the HUD node: the panel around the stack the node's children go in. It is
/// also the surface that shows the card its children filled.
pub struct HudWindow {
    driver: HudDriver<NativeHud>,
    /// The peer that arranges the node's own stack.
    stack: Box<dyn Peer>,
}

thread_local! {
    /// The panel the factory just made, until the realizer's owner takes it: the realizer
    /// keeps the peer, so this is the one way back to the surface it implements.
    static MADE: RefCell<Option<HudDriver<NativeHud>>> = const { RefCell::new(None) };
}

impl HudWindow {
    /// The window around `content`, the stack `stack` arranges, in the language of
    /// `localizer`.
    pub fn new(
        mtm: MainThreadMarker,
        localizer: Rc<Localizer>,
        content: Retained<NSStackView>,
        look: &HudCard,
        stack: Box<dyn Peer>,
    ) -> Self {
        let native = NativeHud::new(mtm, localizer, content, look);
        let driver = HudDriver::new(native, *look, Duration::ZERO);
        MADE.with(|made| *made.borrow_mut() = Some(driver.clone()));
        Self { driver, stack }
    }
}

impl Peer for HudWindow {
    fn update(&mut self, node: &ResolvedNode) {
        self.stack.update(node);
        // The stack takes its structure from the node anew; the card pads it again.
        self.driver
            .with_layer(|native| native.restyle(&node.drawn.hud));
    }

    /// The panel is the root of its surface: it has no siblings to order.
    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {
        self.driver.hide();
        self.stack.remove();
    }
}

impl HudSurface for HudWindow {
    fn show(&self, tree: &Tree) {
        show_with_driver(&self.driver, tree);
    }

    fn destroy(&self) {
        self.driver.hide();
    }

    fn set_timeout(&self, timeout: Duration) {
        self.driver.set_hold_duration(timeout);
    }

    fn placement(&self) -> HudPlacement {
        HudPlacement::Surface
    }

    fn place_within(&self, area: tessera_core::geometry::Rect) {
        self.driver.with_layer(|native| native.place_at(area));
    }
}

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
        let parts = HudParts::of(tree)?.comparison?;
        let (now, suggested) = (
            parts.now.miniature.as_ref()?,
            parts.suggested.miniature.as_ref()?,
        );
        let (work, scale) = self
            .driver
            .with_layer(|native| (native.area.get(), native.panel.backingScaleFactor()));
        let work = work?;
        let room = tessera_ui::hud::fit_swap_card(&self.drawn.hud, work, None).text_room;
        let width = room.saturating_sub(
            tessera_ui::hud::SWAP_ARROW_WIDTH + 2 * tessera_ui::hud::SWAP_PICTURE_GAP,
        ) / 2;
        let scale = scale.max(1.0);
        let reduced = crate::preferences::widgets::motion::reduce_motion();
        let drawn = self.drawn.for_notice(&AppKitEnvironmentAppearance);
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
                    for (view, image) in run.views.iter().zip(run.frames.at(elapsed)) {
                        view.setImage(Some(image));
                    }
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
                    let reduced = crate::preferences::widgets::motion::reduce_motion();
                    let accent = tessera_ui::accent::raw_accent_in_force(true);
                    let mut run = run.borrow_mut();
                    if (run.scale, run.drawn, run.reduced, run.accent)
                        != (scale, drawn, reduced, accent)
                    {
                        run.scale = scale;
                        run.drawn = drawn;
                        run.reduced = reduced;
                        run.accent = accent;
                        if let Some(frames) =
                            prepare_swap(&run.before, &run.after, run.width, scale, &drawn, reduced)
                        {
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
