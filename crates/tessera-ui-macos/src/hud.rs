// SPDX-License-Identifier: GPL-3.0-or-later
//! Native `NSPanel` HUD behind [`crate::AppKitHudSurface`]: a borderless, non-activating,
//! click-through floating panel whose content is the system's dark HUD material, rounded by
//! its mask, with the window's own shadow. The badge stands over it in a panel of its own.
//!
//! The card is the stack the factory realizes the HUD tree in: the thumbnail and the title
//! over the smaller detail line are the peers of their nodes, padded and spaced by
//! [`HudCard`], so the panel is as wide as its content. The core decides the rest: the
//! area (the work area the core picks and `place_within` hands over; this picks no screen),
//! the room the text wraps in and the card's rectangle (`fit_card`, from the text this
//! measures); the panel obeys it, faded and scaled in, and hidden by a run-loop
//! timer. With "Reduce transparency" on, AppKit draws the material solid by itself. The text
//! takes the card's fixed colours (white, white at 70 %), not the material's. Off macOS the
//! surface is inert.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

pub mod paint;
#[cfg(target_os = "macos")]
pub use paint::AppKitVectorPainter;

use std::time::Duration;

use tessera_core::geometry::Rect as Area;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudPlacement, HudSurface};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;

/// AppKit implementation of [`HudSurface`]. Main-thread only: the `PhantomData` keeps it
/// `!Send` on every target, so handing it to a worker fails to compile. Built off the main
/// thread (or off macOS) it shows nothing.
pub struct AppKitHudSurface {
    #[cfg(target_os = "macos")]
    panel: Option<imp::Realized>,
    input: tessera_ui::hud::HudInput,
    main_thread_only: std::marker::PhantomData<*const ()>,
}

impl AppKitHudSurface {
    /// The HUD, hidden until a notice is shown. `localizer` is the language its texts are
    /// resolved in; `drawn` is what its card is drawn with.
    pub fn new(
        timeout: Duration,
        localizer: std::sync::Arc<Localizer>,
        drawn: DrawnValues,
    ) -> Self {
        #[cfg(not(target_os = "macos"))]
        let _ = (timeout, localizer, drawn);
        Self {
            #[cfg(target_os = "macos")]
            panel: imp::Realized::new(timeout, &localizer, drawn),
            input: Default::default(),
            main_thread_only: std::marker::PhantomData,
        }
    }
}

impl HudSurface for AppKitHudSurface {
    /// Realizes `tree` in the card, then shows the panel and schedules its hiding.
    fn input(&self) -> Option<&tessera_ui::hud::HudInput> {
        Some(&self.input)
    }
    fn show(&self, tree: &Tree) {
        let press = self.input.arm(tree);
        #[cfg(target_os = "macos")]
        if let Some(panel) = &self.panel {
            panel.present(tree, press);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (tree, press);
    }

    fn destroy(&self) {
        self.input.current().cancel();
        #[cfg(target_os = "macos")]
        if let Some(panel) = &self.panel {
            panel.hide();
        }
    }

    fn set_timeout(&self, timeout: Duration) {
        #[cfg(target_os = "macos")]
        if let Some(panel) = &self.panel {
            panel.set_timeout(timeout);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = timeout;
    }

    fn placement(&self) -> HudPlacement {
        HudPlacement::Surface
    }

    fn place_within(&self, area: Area) {
        #[cfg(target_os = "macos")]
        if let Some(panel) = &self.panel {
            panel.place_at(area);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = area;
    }
}

#[cfg(target_os = "macos")]
pub use imp::{ComparisonProbe, HudWindow, NativeHud, notice_title_for_test};

#[cfg(target_os = "macos")]
mod badge;
#[cfg(target_os = "macos")]
mod imp;
#[cfg(target_os = "macos")]
pub(crate) mod panel;
