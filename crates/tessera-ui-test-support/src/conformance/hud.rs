// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout HUD a provider shows is the core's: its card draws the texts of the tree the core
//! built and nothing of its own, its accessible text is the line the core speaks, an optional
//! window count appears only when the model holds one ([`assert_hud_conforms`]), and its window
//! plays the core timeline ([`assert_hud_plays_timeline`]) under an injected clock.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, TextDirection};

use crate::application::{Timers, UiRuntimeError};
use crate::hud::{
    BADGE, HUD_BUTTON, Hud, HudCard, HudColor, HudDriver, HudMessage, HudNotice, HudTimeline,
    HudWindowLayer,
};
use crate::hud::{hud_text, spoken_text, texts};
use crate::preview::artwork::{Artwork, Playback};
use crate::toolkit::appearance::EnvironmentAppearance;
use crate::toolkit::component::{Level, Symbol, Tree};
use crate::toolkit::names::{ColorScheme, ColorSpec};
use crate::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

/// A provider's live HUD surface.
pub trait RealizedHud {
    /// Shows `tree` on the live surface and runs the work it queues.
    fn show(&mut self, tree: &Tree);
    /// Every text the realized card draws, read back from its widgets.
    fn drawn_texts(&self) -> Vec<String>;
    /// What the platform accessibility tree exposes of the HUD: its name, description or the
    /// announcement it made.
    fn accessible_text(&self) -> String;
    /// The mark of Tessera and the sign of a level that the realized card draws, each with its side
    /// in logical pixels, read back from its widgets; the picture of a layout is not one of them.
    fn drawn_symbols(&self) -> Vec<(Symbol, u32)>;
    /// Where the realized window, card and badge stand, in logical pixels of one space whose y
    /// grows downwards, read back from the widgets.
    fn drawn_badge(&self) -> DrawnBadge;
    /// The card the core declares for the window the display gives: a display that cannot blend
    /// gets [`HudCard::without_clear_window`].
    fn look(&self) -> HudCard {
        crate::toolkit::drawn::DrawnValues::DEFAULT.hud
    }
}

/// What a provider reads back about the badge of its realized card.
#[derive(Clone, Copy, Debug)]
pub struct DrawnBadge {
    pub window: Rect,
    pub card: Rect,
    /// The image of the mark, its margins included.
    pub badge: Rect,
    /// The top of the highest thing the card draws inside it: text, sign, thumbnail or button.
    pub content_top: i32,
}

/// The badge stands where the core says, the window does not cut it, and the content starts
/// under the free space the core declares.
fn assert_badge(hud: &impl RealizedHud, look: HudCard) {
    let drawn = hud.drawn_badge();
    assert_eq!(
        Some(drawn.badge),
        look.badge(drawn.card, TextDirection::Ltr),
        "HUD conformance: the badge is not at the core's place on {:?}",
        drawn.card
    );
    assert_eq!(
        drawn.window.intersection(drawn.badge),
        Some(drawn.badge),
        "HUD conformance: the window {:?} cuts the badge",
        drawn.window
    );
    assert!(
        drawn.content_top - drawn.card.y() >= look.padding_top as i32,
        "HUD conformance: the content at {} is too near the badge of {:?}",
        drawn.content_top,
        drawn.card
    );
}

/// The place the HUD notices name.
const PLACE: &str = "Area 1";
const WINDOWS: usize = 3;

fn shows(hud: &mut impl RealizedHud, notice: &HudNotice, localizer: &Localizer) -> Tree {
    let tree = Hud::tree(notice);
    hud.show(&tree);
    let declared: Vec<String> = texts(&tree, localizer).map(|(_, text)| text).collect();
    let drawn = hud.drawn_texts();
    assert!(!drawn.is_empty(), "HUD conformance: the card draws nothing");
    if let Some(layout) = notice.layout {
        let expected = [notice.title.as_deref(), notice.detail.as_deref()];
        assert!(
            drawn
                .iter()
                .map(String::as_str)
                .eq(expected.into_iter().flatten()),
            "HUD conformance: {layout:?} draws {drawn:?} instead of {expected:?}"
        );
    }
    for text in &drawn {
        assert!(
            declared.iter().any(|declared| declared == text),
            "HUD conformance: the card draws {text:?}, which the core tree {declared:?} does not hold"
        );
    }
    assert_eq!(
        hud.accessible_text(),
        spoken_text(&tree, localizer),
        "HUD conformance: the accessible text is not the line the core speaks"
    );
    tree
}

/// Shows a layout card with and without the optional window count: the count is drawn and
/// spoken exactly when the model holds it. Each card draws the mark of Tessera, and the sign of its
/// level when the news is not good.
pub fn assert_hud_conforms(hud: &mut impl RealizedHud, localizer: &Localizer) {
    let count = hud_text(HudMessage::WindowCount(WINDOWS), localizer);
    let with = HudNotice::layout_card(LayoutId::Tall, Some(PLACE), Some(WINDOWS), localizer);
    shows(hud, &with, localizer);
    assert!(
        hud.drawn_texts().iter().any(|text| text.contains(&count)),
        "HUD conformance: the card hides the window count the model holds"
    );
    assert!(
        hud.accessible_text().contains(&count),
        "HUD conformance: the accessible text hides the window count the model holds"
    );
    let without = HudNotice::layout_card(LayoutId::Tall, Some(PLACE), None, localizer);
    shows(hud, &without, localizer);
    assert!(
        !hud.drawn_texts().iter().any(|text| text.contains(&count)),
        "HUD conformance: the card shows a window count the model hides"
    );
    assert!(
        !hud.accessible_text().contains(&count),
        "HUD conformance: the accessible text exposes a window count the model hides"
    );
    let card = hud.look();
    let layout = [(Symbol::BrandMark, BADGE.image)];
    assert_symbols(hud, &layout, "a layout card");
    assert_badge(hud, card);
    for (message, level) in [
        (HudMessage::TilingSwitched(false), None),
        (HudMessage::IgnoredSettings(1), Some(Level::Warning)),
        (HudMessage::SizesUnsaved, Some(Level::Failure)),
    ] {
        shows(hud, &HudNotice::new(message, localizer), localizer);
        let sign = level.map(|level| (Symbol::Level(level), card.sign));
        let declared: Vec<_> = std::iter::once((Symbol::BrandMark, BADGE.image))
            .chain(sign)
            .collect();
        assert_symbols(hud, &declared, "a notice");
        assert_badge(hud, card);
    }
}

fn assert_symbols(hud: &impl RealizedHud, declared: &[(Symbol, u32)], card: &str) {
    let drawn = hud.drawn_symbols();
    assert!(
        drawn.len() == declared.len() && declared.iter().all(|one| drawn.contains(one)),
        "HUD conformance: {card} draws {drawn:?}, the core declares {declared:?}"
    );
}

/// The colour of the body of the approved HUD sign `name`: `hud-warning` or `hud-error`.
pub fn approved_sign(name: &'static str) -> [u8; 3] {
    let sign = Artwork::Status(name)
        .frame(true, None, None, Playback::Still)
        .and_then(|frame| frame.raster(16, 16))
        .expect("the approved sign");
    // This pixel is in the body of both signs, below the exclamation mark.
    let at = (13 * sign.width + 8) * 4;
    [sign.rgba[at], sign.rgba[at + 1], sign.rgba[at + 2]]
}

/// Checks the provider's resolved HUD colors at full visibility, including alpha over the desktop.
/// A solid high-contrast card goes through the same check with its own drawn values.
pub fn assert_hud_notice_contrast(card: HudCard, resolve: impl Fn(ColorSpec) -> HudColor) {
    fn over(ink: HudColor, ground: [f64; 3]) -> [f64; 3] {
        let alpha = f64::from(ink.alpha_percent) / 100.0;
        let rgb = [ink.red, ink.green, ink.blue].map(f64::from);
        std::array::from_fn(|i| rgb[i] * alpha + ground[i] * (1.0 - alpha))
    }

    for desktop in [[0.0; 3], [255.0; 3]] {
        let ground = over(resolve(card.background), desktop);
        for (part, color) in [("title", card.text), ("detail", card.detail)] {
            let ratio = contrast_ratio(over(resolve(color), ground), ground);
            assert!(
                ratio >= AA_NORMAL_TEXT_RATIO,
                "HUD {part} over {desktop:?}: {ratio:.2}:1"
            );
        }
        for (state, fill) in [("rest", HUD_BUTTON.fill), ("hover", HUD_BUTTON.hover)] {
            let button = over(resolve(fill), ground);
            let ratio = contrast_ratio(over(resolve(HUD_BUTTON.text), button), button);
            assert!(
                ratio >= AA_NORMAL_TEXT_RATIO,
                "HUD button at {state} over {desktop:?}: {ratio:.2}:1"
            );
        }
        for name in ["hud-warning", "hud-error"] {
            let ratio = contrast_ratio(approved_sign(name).map(f64::from), ground);
            assert!(ratio >= 3.0, "{name} over {desktop:?}: {ratio:.2}:1");
        }
    }
}

/// Pixel pairs sampled from a realized card, after it is composited over the fixture background.
pub struct PaintedHudContrast {
    pub label: [[u8; 3]; 2],
    pub drawing: [[u8; 3]; 2],
}

/// Measure both requirements on each installed theme and accent. The callback must render the
/// requested case and sample its pixels, rather than returning palette declarations.
pub fn assert_painted_hud_contrast(
    mut paint: impl FnMut(ColorScheme, [u8; 3]) -> PaintedHudContrast,
) {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for accent in [[255, 236, 0], [40, 0, 60], [220, 38, 38], [255, 149, 0]] {
            let sample = paint(scheme, accent);
            for (part, [ink, fill], limit) in [
                ("button label", sample.label, AA_NORMAL_TEXT_RATIO),
                ("layout drawing", sample.drawing, 3.0),
            ] {
                let ratio = contrast_ratio(ink.map(f64::from), fill.map(f64::from));
                assert!(
                    ratio >= limit,
                    "{scheme:?} {accent:?} {part}: {ratio:.2}:1 (pixels {ink:?} on {fill:?}, requires {limit}:1)"
                );
            }
        }
    }
}

/// Sample a label crop that contains the glyphs and their fill, but no outline or corners.
/// The fill occupies most pixels; the glyph pixel with the strongest contrast is the ink sample.
pub fn painted_label_pair(pixels: impl IntoIterator<Item = [u8; 3]>) -> [[u8; 3]; 2] {
    let mut counts = std::collections::BTreeMap::<[u8; 3], usize>::new();
    for pixel in pixels {
        *counts.entry(pixel).or_default() += 1;
    }
    let (&fill, _) = counts
        .iter()
        .max_by_key(|(_, count)| *count)
        .expect("label pixels");
    let ratio = |pixel: &[u8; 3]| contrast_ratio(pixel.map(f64::from), fill.map(f64::from));
    let ink = counts
        .into_keys()
        .max_by(|left, right| ratio(left).total_cmp(&ratio(right)))
        .expect("label ink");
    [ink, fill]
}

/// An injected clock: the callbacks the driver schedules run only when the test steps them.
#[derive(Default)]
pub struct ManualTimers {
    every: RefCell<Vec<Box<dyn FnMut() -> bool>>>,
    once: RefCell<Vec<Box<dyn FnOnce()>>>,
}

impl ManualTimers {
    /// Runs every repeating callback once, as one frame interval passing; one that answers
    /// `false` stops. Answers whether any is still scheduled.
    pub fn tick(&self) -> bool {
        let mut every = std::mem::take(&mut *self.every.borrow_mut());
        every.retain_mut(|callback| callback());
        let pending = !every.is_empty();
        self.every.borrow_mut().extend(every);
        pending
    }

    /// Runs every one-shot callback, as their delays passing.
    pub fn fire_once(&self) {
        let once = std::mem::take(&mut *self.once.borrow_mut());
        for callback in once {
            callback();
        }
    }
}

impl Timers for ManualTimers {
    fn every(&self, _interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        self.every.borrow_mut().push(callback);
    }
    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(crate::WakeRegistration, crate::WakeTrigger), UiRuntimeError> {
        Err(UiRuntimeError::Unsupported)
    }
    fn once_after(&self, _delay: Duration, callback: Box<dyn FnOnce()>) {
        self.once.borrow_mut().push(callback);
    }
}

struct FullMotion;
impl EnvironmentAppearance for FullMotion {
    fn color_scheme(&self) -> ColorScheme {
        ColorScheme::Light
    }
}

/// How far a realized opacity may stray from the timeline's: one step of an 8-bit alpha.
const OPACITY_TOLERANCE: f64 = 1.0 / 255.0;

/// Triggers `driver`, which owns the provider's native HUD layer, under an injected clock and
/// compares the opacity read back from the native window (`realized`, `None` while it is not
/// shown) with the core timeline after every frame, through the fade, the hold and the hide.
pub fn assert_hud_plays_timeline<L: HudWindowLayer + 'static>(
    driver: &HudDriver<L>,
    card: HudCard,
    hold: Duration,
    realized: impl Fn(&L) -> Option<f64>,
) {
    let timers = Rc::new(ManualTimers::default());
    let bounds = Rect::new(0, 0, 320, 120).expect("a HUD card has room");
    let mut reference = HudTimeline::new(card, hold);
    reference.trigger();
    driver.trigger(bounds, timers.as_ref(), &FullMotion);
    let compare = |frame: usize, reference: &HudTimeline| {
        let shown = driver.with_layer(&realized);
        let expected = reference.is_visible().then(|| reference.opacity());
        let agrees = match (shown, expected) {
            (Some(shown), Some(expected)) => (shown - expected).abs() <= OPACITY_TOLERANCE,
            (None, None) => true,
            (Some(shown), None) => shown <= OPACITY_TOLERANCE,
            (None, Some(_)) => false,
        };
        assert!(
            agrees,
            "HUD timeline: frame {frame} shows opacity {shown:?}, the core timeline {expected:?}"
        );
    };
    compare(0, &reference);
    let frame_interval = HudDriver::<L>::DEFAULT_FRAME_INTERVAL;
    let mut frame = 0;
    loop {
        let pending = timers.tick();
        frame += 1;
        reference.advance(frame_interval);
        compare(frame, &reference);
        if !pending {
            break;
        }
        assert!(frame < 100_000, "HUD timeline: the HUD never hides");
    }
    // Without a fade the driver holds through a one-shot delay, then hides.
    timers.fire_once();
    reference.hide();
    compare(frame + 1, &reference);
}
