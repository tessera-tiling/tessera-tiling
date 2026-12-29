// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD: a frameless, always-on-top card that shows one line and goes away by itself.
//!
//! On X11 it is a `Tool` window with the stays-on-top hint; on a Wayland compositor a plain
//! window cannot be placed or kept above, so the HUD is a layer-shell overlay
//! (`qml/HudLayer.qml`, `org.kde.layershell`), which also takes no keyboard focus. Where the
//! layer-shell module is not installed the plain window is the fallback.
//!
//! The core decides where the card goes and how wide its text may be ([`fit_card`]), and the
//! composition root picks the screen and hands its work area over ([`HudSurface::place_within`]);
//! [`show_card`] lets Qt wrap and measure the text, and sets the rectangle the core answers
//! with. The QML places and wraps nothing, and the library picks no screen.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tessera_core::geometry::{Point, Rect};
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::HudSurface;
use tessera_ui::hud::{
    BADGE, HUD_BUTTON, HudCard, HudColor, HudDriver, HudPlacement, HudWindowLayer, NativeWindow,
    fit_card,
};
use tessera_ui::preview::PreviewRect;
use tessera_ui::preview::tiles::hud_tiles;
use tessera_ui::toolkit::component::{Miniature, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::names::{ColorSpec, DrawnText};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::{Timers, UiRuntimeError, WakeRegistration, WakeTrigger};

use crate::peers::factory::QtFactory;
use crate::platform::shim::{self, Root};
use crate::preferences::pictures::diagram::sign_json;
use crate::runtime::Failures;

mod card;
mod layer;
pub use card::*;
pub use layer::*;

/// The plain window, and the layer-shell one built on it.
pub const HUD_URL: &str = "qrc:/qt/qml/app/tesseratiling/tessera/qml/HudWindow.qml";
pub const HUD_LAYER_URL: &str = "qrc:/qt/qml/app/tesseratiling/tessera/qml/HudLayer.qml";

/// `objectName` of the HUD window, which the shim reads properties through.
const OBJECT_NAME: &str = "hud";
/// The card inside the window, which holds the card's style properties.
const CARD_OBJECT_NAME: &str = "card";

struct QtTimers;

impl Timers for QtTimers {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        shim::every(interval, callback);
    }

    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError> {
        Err(UiRuntimeError::Unsupported)
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        shim::once(delay, callback);
    }
}

/// The Qt HUD surface.
pub struct QtHud {
    input: tessera_ui::hud::HudInput,
    root: Rc<RefCell<Option<Rc<shim::GuardedRoot>>>>,
    load: tessera_ui::hud::HudLoad,
    timeout: RefCell<Duration>,
    driver: HudDriver<QtHudLayer>,
    /// The work area [`HudSurface::place_within`] last handed over; none until then.
    area: Cell<Option<Rect>>,
    failures: Failures,
    /// Words the text of the tree the core hands over.
    localizer: Arc<Localizer>,
    /// The drawn values the tree is realized with and the window is dressed in.
    drawn: DrawnValues,
    /// The peers the tree of the notice makes: the HUD is realized by the factory, like every
    /// other surface of the library.
    realizer: Rc<RefCell<Realizer<QtFactory>>>,
    shown: Rc<RefCell<Option<(Tree, DrawnValues)>>>,
    comparison_worker: ComparisonWorker,
}

impl QtHud {
    pub(crate) fn new(
        timeout: Duration,
        failures: Failures,
        localizer: Arc<Localizer>,
        drawn: DrawnValues,
    ) -> Self {
        Self {
            input: Default::default(),
            root: Rc::new(RefCell::new(None)),
            load: Default::default(),
            timeout: RefCell::new(timeout),
            driver: HudDriver::new(QtHudLayer::headless(), drawn.hud, timeout),
            area: Cell::new(None),
            failures,
            localizer,
            drawn,
            realizer: Rc::new(RefCell::new(Realizer::new(QtFactory::new(Rc::new(|_| {}))))),
            shown: Rc::new(RefCell::new(None)),
            comparison_worker: ComparisonWorker::default(),
        }
    }

    /// A HUD of its own, outside a runtime: what failed is kept by no one.
    #[doc(hidden)]
    #[must_use]
    pub fn detached(timeout: Duration, localizer: Arc<Localizer>, drawn: DrawnValues) -> Self {
        Self::new(timeout, Failures::default(), localizer, drawn)
    }

    /// Borrows the neutral [`HudDriver`] driving this surface's fade/hold lifecycle.
    #[must_use]
    pub const fn driver(&self) -> &HudDriver<QtHudLayer> {
        &self.driver
    }

    #[cfg(feature = "probe")]
    #[doc(hidden)]
    pub fn window_root(&self) -> Option<Root> {
        self.root.borrow().as_ref().and_then(|root| root.get())
    }

    /// The content of the card, as the factory realized the tree of the notice; `None` when the
    /// tree does not realize, which is recorded as a failure of the HUD.
    fn content(&self, tree: &Tree, drawn: &DrawnValues) -> Option<CardContent> {
        let mut realizer = self.realizer.borrow_mut();
        if let Err(error) = realizer.realize(tree, drawn, &self.localizer, Placement::Containers) {
            self.failures
                .record(tessera_i18n::ids::ERROR_UI_QT_HUD_OPEN, &error.to_string());
            return None;
        }
        Some(card_content_of(
            realizer.factory(),
            tree,
            drawn,
            &self.localizer,
        ))
    }

    /// The window, loaded on first use.
    fn window(&self) -> Option<Root> {
        if let Some(root) = self.root.borrow().as_ref().and_then(|root| root.get()) {
            return Some(root);
        }
        let root = self.load.attempt(|| {
            load_window(&self.drawn).or_else(|| {
                self.failures
                    .record(tessera_i18n::ids::ERROR_UI_QT_HUD_OPEN, HUD_URL);
                None
            })
        })?;
        let guarded = Rc::new(shim::GuardedRoot::new(root));
        self.root.replace(Some(Rc::clone(&guarded)));
        let window = Rc::downgrade(&self.root);
        let shown = Rc::downgrade(&self.shown);
        let realizer = Rc::downgrade(&self.realizer);
        let localizer = self.localizer.clone();
        let card = self.drawn.hud;
        tessera_ui::plugin::connect_accent_changed(move |_| {
            if let Some(root) = window
                .upgrade()
                .and_then(|window| window.borrow().as_ref().and_then(|root| root.get()))
            {
                for (property, color) in tile_colors(card) {
                    root.set_text(CARD_OBJECT_NAME, property, &qml_color(color));
                }
                card::refresh_comparison(None);
            }
            let window = window.clone();
            let shown = shown.clone();
            let localizer = localizer.clone();
            let realizer = realizer.clone();
            shim::once(
                Duration::ZERO,
                Box::new(move || {
                    let (Some(root), Some(shown), Some(realizer)) = (
                        window.upgrade().and_then(|window| {
                            window.borrow().as_ref().and_then(|root| root.get())
                        }),
                        shown.upgrade(),
                        realizer.upgrade(),
                    ) else {
                        return;
                    };
                    let shown = shown.borrow();
                    let Some((tree, drawn)) = shown.as_ref() else {
                        return;
                    };
                    let appearance = crate::platform::QtEnvironmentAppearance::new(
                        None,
                        None,
                        false,
                        root.text_of(OBJECT_NAME, "moreContrast").as_deref() == Some("true"),
                    );
                    let drawn = drawn.for_notice(&appearance);
                    let realizer = realizer.borrow();
                    if let Some(artwork) =
                        card_content_of(realizer.factory(), tree, &drawn, &localizer).artwork
                    {
                        root.set_text(OBJECT_NAME, "updatedArtwork", &artwork.to_string());
                    }
                }),
            );
        });
        self.driver.with_layer_mut(|layer| layer.attach(guarded));
        Some(root)
    }
}

impl Drop for QtHud {
    fn drop(&mut self) {
        self.driver.destroy();
        if let Some(root) = self.root.borrow().as_ref().and_then(|root| root.get()) {
            card::forget_comparison(root);
        }
    }
}

impl HudSurface for QtHud {
    /// Realizes the tree of a notice ([`tessera_ui::Hud::tree`]) in the card: the factory makes
    /// the peers, each line goes to the text its drawn style names, the root's text is what a
    /// screen reader hears, and the thumbnail draws the miniature the core declared. Its text is
    /// resolved here, so a language switch hands over no new tree.
    fn input(&self) -> Option<&tessera_ui::hud::HudInput> {
        Some(&self.input)
    }
    fn show(&self, tree: &Tree) {
        let press = self.input.arm(tree);
        let Some(root) = self.window() else {
            return;
        };
        let asks = |property| root.text_of(OBJECT_NAME, property).as_deref() == Some("true");
        let appearance = crate::platform::QtEnvironmentAppearance::new(
            None,
            None,
            asks("lessMotion"),
            asks("moreContrast"),
        );
        let mut drawn = self.drawn.for_notice(&appearance);
        // Asked for each card: xfwm4 starts and stops compositing between two of them.
        if !shim::composited() {
            drawn.hud = drawn.hud.without_clear_window(tessera_ui::Platform::Linux);
        }
        dress(root, &drawn);
        let Some(content) = self.content(tree, &drawn) else {
            return;
        };
        self.shown.replace(Some((tree.clone(), self.drawn)));
        root.set_text(
            "hud",
            "pointerMode",
            if press.enabled() { "button" } else { "" },
        );
        root.set_text(
            "hud",
            "buttonLabels",
            &serde_json::json!(press.labels(&self.localizer)).to_string(),
        );
        root.set_text(
            "hud",
            "speak",
            if tree.root().live.is_some() {
                "true"
            } else {
                "false"
            },
        );
        TARGET.with(|target| target.replace(Some(Rc::new(self.driver.on_indexed_press(press)))));
        let milliseconds = if *self.timeout.borrow() == Duration::MAX {
            -1
        } else {
            i32::try_from(self.timeout.borrow().as_millis()).unwrap_or(i32::MAX)
        };
        let direction = self.localizer.text_direction();
        show_card(
            &self.comparison_worker,
            root,
            &content,
            &drawn,
            direction,
            self.area.get(),
            milliseconds,
        );
        card::set_comparison_base(root, self.drawn);
        if let Some(bounds) = self.area.get() {
            self.driver.trigger(bounds, &QtTimers, &appearance);
        } else {
            self.driver.hide();
        }
    }

    /// The work area of the output that holds the focus, which the next announcement is fitted
    /// to and placed on.
    fn place_within(&self, area: Rect) {
        self.area.set(Some(area));
    }

    fn destroy(&self) {
        self.shown.replace(None);
        if let Some(root) = self.root.borrow().as_ref().and_then(|root| root.get()) {
            card::forget_comparison(root);
        }
        self.input.current().cancel();
        self.driver.destroy();
        if let Some(root) = self.root.borrow().as_ref().and_then(|root| root.get()) {
            root.invoke("dismiss");
        }
    }

    fn set_timeout(&self, timeout: Duration) {
        *self.timeout.borrow_mut() = timeout;
        self.driver.set_hold_duration(timeout);
    }

    /// X11: the window the backend moves. Wayland: the layer-shell surface anchors
    /// itself; without the layer-shell module nothing can place the window.
    fn placement(&self) -> HudPlacement {
        let Some(root) = self.root.borrow().as_ref().and_then(|root| root.get()) else {
            return HudPlacement::Unsupported;
        };
        if on_wayland() {
            return if root.has_layer_shell() {
                HudPlacement::Surface
            } else {
                HudPlacement::Unsupported
            };
        }
        let id = root.window_id();
        if id == 0 {
            return HudPlacement::Unsupported;
        }
        let pixels = |property: &str| {
            root.text_of(OBJECT_NAME, property)
                .and_then(|text| text.parse::<f64>().ok())
                .map_or(0, |value| value.round().max(0.0) as u32)
        };
        HudPlacement::WindowManager(NativeWindow {
            id,
            width: pixels("pixelWidth"),
            height: pixels("pixelHeight"),
        })
    }
}

#[cfg(test)]
mod tests;

type IndexedPress = Rc<dyn Fn(usize)>;

thread_local! {
    static TARGET: RefCell<Option<IndexedPress>> = RefCell::default();
}

pub(crate) fn activate_notice(index: u32) {
    if let Some(press) = TARGET.with(|target| target.borrow().clone()) {
        press(index as usize);
    }
}
