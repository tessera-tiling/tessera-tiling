// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD surface of the Windows provider: it resolves the core's `HudParts` into a card placed
//! on the monitor the root picked, and hands it to the WinUI shell, which shows it in a
//! borderless window that never takes the focus.

#[cfg(windows)]
mod badge;
#[cfg(windows)]
mod badge_window;
#[cfg(windows)]
mod colors;
#[cfg(windows)]
pub mod focus_guard;
#[cfg(windows)]
mod overlay;
pub(crate) mod stage;
#[cfg(windows)]
pub(crate) mod window;
#[cfg(windows)]
pub(crate) use badge_window::BadgeWindow;
#[cfg(windows)]
pub use badge_window::{PanelBadge, PanelBadgeInput};
#[cfg(windows)]
#[doc(hidden)]
pub use overlay::show_badges_to_readers;
#[cfg(windows)]
#[doc(hidden)]
pub use window::probe::{ComparisonPin, pin_comparison, retained_comparisons};
#[cfg(windows)]
pub use window::{badge_within, window_within};

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudPlacement;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::{HudSurface, HudWindowLayer};

use crate::error::ErrorLog;
#[cfg(windows)]
use crate::error::Win32UiError;

/// What every handle of one HUD shares.
struct Layer {
    timeout: Cell<Duration>,
    errors: ErrorLog,
    localizer: Arc<Localizer>,
    /// The work area the root last handed over (`place_within`): the only screen the card knows.
    area: Cell<Option<Rect>>,
    /// What the card is drawn with.
    drawn: tessera_ui::toolkit::drawn::DrawnValues,
    /// Counts the cards shown: the window tells two cards apart by it.
    shown: Cell<u64>,
    /// The title of the last card's window: its spoken text.
    title: RefCell<String>,
    /// The layered alpha the card is composed with. The card's window applies it once it
    /// exists, as a frame that comes before the window would otherwise be lost.
    alpha: Arc<AtomicU8>,
    #[cfg(windows)]
    refresh: RefCell<Option<window::RefreshHandle>>,
}

/// The [`HudSurface`] and the Hud peer of the factory: a handle to the card window of the WinUI
/// shell, made on the first card and closed by [`HudSurface::destroy`].
#[derive(Clone)]
pub struct Win32HudSurface {
    input: Rc<tessera_ui::hud::HudInput>,
    layer: Rc<Layer>,
}

impl Win32HudSurface {
    pub fn with_errors(
        timeout: Duration,
        errors: ErrorLog,
        localizer: Arc<Localizer>,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Self {
        Self {
            input: Default::default(),
            layer: Rc::new(Layer {
                timeout: Cell::new(timeout),
                errors,
                localizer,
                area: Cell::new(None),
                drawn,
                shown: Cell::new(0),
                title: RefCell::new(String::new()),
                alpha: Arc::new(AtomicU8::new(u8::MAX)),
                #[cfg(windows)]
                refresh: RefCell::new(None),
            }),
        }
    }
}

impl HudSurface for Win32HudSurface {
    /// Hands the card of `tree` to the shell, which shows it for the timeout.
    fn input(&self) -> Option<&tessera_ui::hud::HudInput> {
        Some(&self.input)
    }
    fn show(&self, tree: &Tree) {
        let press = self.input.arm(tree);
        let Some(parts) = HudParts::of(tree) else {
            return;
        };
        let name = tessera_ui::hud::spoken_text(tree, &self.layer.localizer);
        self.layer.title.replace(name.clone());
        let seq = self.layer.shown.get() + 1;
        self.layer.shown.set(seq);
        #[cfg(windows)]
        {
            use crate::hud::window::{RefreshSource, plan_show, refresh_worker};
            use crate::shell;
            self.layer.refresh.borrow_mut().take();
            let content = (
                name,
                press.labels(&self.layer.localizer),
                tree.root().live.is_some(),
            );
            let Some(card) = plan_show(
                &parts,
                content.clone(),
                &self.layer.localizer,
                &self
                    .layer
                    .drawn
                    .for_notice(&crate::appearance::WindowsEnvironmentAppearance::default()),
                crate::appearance::contrast_theme(),
                self.layer.area.get(),
                self.layer.timeout.get(),
            ) else {
                shell::hide_hud();
                return;
            };
            let mut card = card;
            card.seq = seq;
            card.press = press.clone();
            card.alpha = Arc::clone(&self.layer.alpha);
            let deadline = card.deadline;
            if shell::show_hud(card) {
                if parts.comparison.is_some()
                    && let Some(area) = self.layer.area.get()
                {
                    self.layer.refresh.replace(Some(refresh_worker(
                        RefreshSource {
                            tree: tree.clone(),
                            content,
                            localizer: Arc::clone(&self.layer.localizer),
                            drawn: self.layer.drawn,
                            press,
                            alpha: Arc::clone(&self.layer.alpha),
                            seq,
                            deadline,
                        },
                        area,
                    )));
                }
            } else {
                self.layer.errors.record(Win32UiError::HudOpen(
                    tessera_ui::application::WINUI_HUD_UNAVAILABLE.to_owned(),
                ));
            }
        }
        #[cfg(not(windows))]
        let _ = (parts, name, &self.layer.errors, press);
    }

    fn destroy(&self) {
        self.input.current().cancel();
        #[cfg(windows)]
        self.layer.refresh.borrow_mut().take();
        #[cfg(windows)]
        crate::shell::hide_hud();
    }

    fn set_timeout(&self, timeout: Duration) {
        self.layer.timeout.set(timeout);
    }

    fn placement(&self) -> HudPlacement {
        HudPlacement::Surface
    }

    /// Keeps the work area the root picked for the next card: the surface picks no screen.
    fn place_within(&self, area: Rect) {
        let changed = self.layer.area.replace(Some(area)) != Some(area);
        #[cfg(windows)]
        if changed && let Some(refresh) = self.layer.refresh.borrow().as_ref() {
            refresh.place(area);
        }
        #[cfg(not(windows))]
        let _ = changed;
    }
}

impl HudWindowLayer for Win32HudSurface {
    fn show_at(&mut self, bounds: Rect) {
        self.place_within(bounds);
    }

    /// Composes the card's window at `opacity` (its layered alpha). The card keeps its size:
    /// the scale of the fade is not drawn.
    fn set_presentation(&mut self, opacity: f64, _scale: f64) {
        self.layer.alpha.store(
            (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            Ordering::SeqCst,
        );
        #[cfg(windows)]
        {
            overlay::set_opacity(&self.layer.title.borrow(), opacity);
            overlay::set_opacity(badge_window::TITLE, opacity);
        }
    }

    fn hide(&mut self) {
        self.layer.alpha.store(0, Ordering::SeqCst);
        #[cfg(windows)]
        {
            self.layer.refresh.borrow_mut().take();
            // The window closes on the shell thread: it is clear from now on.
            overlay::set_opacity(&self.layer.title.borrow(), 0.0);
            overlay::set_opacity(badge_window::TITLE, 0.0);
            crate::shell::hide_hud();
        }
    }

    fn destroy(&mut self) {
        HudSurface::destroy(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_the_root_hands_over_is_the_one_the_card_is_drawn_in() {
        let surface = Win32HudSurface::with_errors(
            Duration::from_secs(1),
            ErrorLog::default(),
            Arc::new(Localizer::with_locale("en")),
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        );
        assert_eq!(surface.layer.area.get(), None, "no screen of its own");
        let area = Rect::new(-1280, 0, 1280, 1024).expect("a work area");
        surface.place_within(area);
        assert_eq!(surface.layer.area.get(), Some(area));

        let mut layer = surface;
        let next = Rect::new(0, 0, 1920, 1080).expect("a second work area");
        HudWindowLayer::show_at(&mut layer, next);
        assert_eq!(layer.layer.area.get(), Some(next));
        HudWindowLayer::set_presentation(&mut layer, 0.0, 0.96);
        assert_eq!(
            layer.layer.alpha.load(Ordering::SeqCst),
            0,
            "a frame before the card's window exists is kept for it"
        );
        HudWindowLayer::set_presentation(&mut layer, 0.85, 0.96);
        assert_eq!(layer.layer.alpha.load(Ordering::SeqCst), 217);
        HudWindowLayer::hide(&mut layer);
        assert_eq!(
            layer.layer.alpha.load(Ordering::SeqCst),
            0,
            "a hidden card is clear"
        );
        HudWindowLayer::destroy(&mut layer);
    }
}
