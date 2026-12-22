// SPDX-License-Identifier: GPL-3.0-or-later
//! Short-lived heads-up display for layout, scope, and geometry feedback.
//!
//! [`hud_text`] is pure and testable without a display; [`Hud`] holds the
//! surface drawn by the selected UI provider ([`HudSurface`]), a single window
//! that hides itself after a short timeout. The HUD reports what the backend
//! reconciled; it never issues geometry itself.

use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;

use crate::toolkit::component::{TextRef, Tree, TreeNode};

mod card;
mod message;
mod notice;
mod place;
#[cfg(test)]
mod tests;
mod timeline;

pub use card::{HUD_CARD, HUD_CARD_MATERIAL_FILL, HudCard, HudColor};
pub use message::{HudMessage, hud_text};
pub use notice::{
    HudNotice, HudPlacement, NativeWindow, NoticeAction, Reorganized, RestoreOutcome,
};
pub use place::{HudFit, HudScreen, centered_origin, fit_card, hud_screen};
pub use timeline::{
    HudDriver, HudPhase, HudStep, HudTimeline, HudWindowLayer, paint_hud_layer_card,
};

/// HUD display duration: the settings default.
pub const HUD_TIMEOUT: Duration =
    Duration::from_millis(tessera_settings::HUD_DURATION_MS_DEFAULT as u64);

/// Catalog ids the HUD renders. The window title id carries no placeables.
pub const HUD_IDS: &[&str] = &[
    "hud-problem-sizes",
    "hud-problem-disk",
    "hud-problem-held",
    "hud-problem-first",
    "hud-problem-see",
    "hud-problem-keys",
    "hud-problem-settings",
    "hud-problem-start",
    "hud-problem-held-count",
    "hud-problem-count",
    "hud-window-title",
    "hud-layout-changed",
    "hud-layout-changed-in",
    "hud-card-detail",
    "hud-card-detail-layout",
    "hud-scope-changed",
    "hud-arrangement-changed",
    "hud-geometry-adjusted",
    "hud-geometry-rejected",
    "hud-window-count",
    "hud-window-not-placed",
    "hud-mcp-agent-changed",
    "hud-overflow-applied",
    "hud-size-limit-floated",
    "hud-windows-do-not-fit",
    "hud-minimum-size-does-not-fit",
    "hud-resize-clamped",
    "hud-windows-restored",
    "hud-windows-already",
    "hud-windows-empty",
    "hud-windows-unavailable",
    "hud-arrange-tray",
    "hud-reorganized",
    "hud-reorganized-nothing",
    "hud-reorganized-returned",
    "hud-reorganized-waiting",
    "hud-reorganized-blocked",
    "hud-permission-revoked",
    "hud-permission-granted",
    "hud-shortcut-needs-accessibility",
    "hud-focus-follows-mouse-on",
    "hud-focus-follows-mouse-off",
    "hud-tiling-off",
    "hud-tiling-on",
    "hud-new-windows-to-main-on",
    "hud-new-windows-to-main-off",
    "hud-presentation-mode-on",
    "hud-presentation-mode-off",
    "hud-rule-saved",
    "hud-rule-not-saved",
    "hud-monitor-outside-scope",
    "hud-scratchpad-empty",
    "hud-window-maximum",
    "hud-scratchpad-assigned",
    "hud-zoom-on",
    "hud-zoom-off",
    "hud-layout-suggestion",
    "hud-profile-switched",
    "hud-profile-default",
];

/// The text of every node of `tree` that carries one, in tree order, as
/// `localizer` words it: the resolution of the tree's `TextRef`s. The tree is
/// built once ([`Hud::tree`]); a language switch resolves that same tree again.
pub fn texts<'a>(
    tree: &'a Tree,
    localizer: &'a Localizer,
) -> impl Iterator<Item = (&'a TreeNode, String)> + 'a {
    tree.nodes().filter_map(move |node| {
        node.text
            .as_ref()
            .map(|text| (node, text.resolve(localizer)))
    })
}

/// The line a screen reader speaks for `tree`: the text of its root, which [`Hud::tree`] always
/// gives. A tree that names none is spoken as the window title, so a surface passes on what
/// it gets and chooses no text of its own.
pub fn spoken_text(tree: &Tree, localizer: &Localizer) -> String {
    tree.root()
        .text
        .clone()
        .unwrap_or_else(|| TextRef::new(tessera_i18n::ids::HUD_WINDOW_TITLE))
        .resolve(localizer)
}

/// Toolkit-independent surface required by the application HUD facade.
pub trait HudSurface {
    /// Pointer target of a card that can take a press without taking focus.
    fn input(&self) -> Option<&HudInput> {
        None
    }

    /// Shows the announcement `tree` describes ([`Hud::tree`]). Its text is
    /// still `TextRef`s: the surface resolves them with its own `Localizer`
    /// (see [`texts`]), so a language switch hands over no new tree.
    fn show(&self, tree: &Tree);
    fn destroy(&self);
    fn set_timeout(&self, timeout: Duration);
    /// How this surface is placed, read after it was shown. There is no default:
    /// every provider answers for its own surface.
    fn placement(&self) -> HudPlacement;
    /// Asks the surface to appear on `area` the next time it is shown: the work
    /// area (screen-root coordinates, top-left origin) of the screen the core
    /// picked ([`hud_screen`]). The root hands every surface one before every
    /// show, whoever places it: a surface the window manager moves may still
    /// fit its card to the area. Without a screen the root shows nothing, so a
    /// surface never has to pick one. There is no default: every provider
    /// answers for its own surface.
    fn place_within(&self, area: Rect);
}

/// Toolkit-neutral HUD facade used by the composition root.
pub struct Hud(Box<dyn HudSurface>);

impl Hud {
    /// The tree of the HUD `notice` announces, a layout card or a plain text:
    /// what a [`HudSurface`] receives. It is built here, from catalog ids and
    /// their arguments, and handed over as a tree, so a library resolves its
    /// `TextRef`s with its own `Localizer` (see [`texts`]) and a language
    /// switch needs no new tree.
    pub fn tree(notice: &HudNotice) -> Tree {
        crate::toolkit::hud::hud(notice)
    }

    /// Creates the HUD from the selected UI provider, drawn with `drawn`.
    pub fn for_application(
        app: &crate::ApplicationHandle,
        timeout: Duration,
        localizer: std::sync::Arc<tessera_i18n::Localizer>,
        drawn: crate::toolkit::drawn::DrawnValues,
    ) -> Self {
        Self::from_surface(app.hud().create_hud(timeout, localizer, drawn))
    }

    /// Wraps a surface a provider (or a test double) already built.
    pub fn from_surface(surface: Box<dyn HudSurface>) -> Self {
        Self(surface)
    }

    /// Destroys the HUD surface.
    pub fn destroy(&self) {
        self.0.destroy();
    }
    /// The input of the current surface, when available.
    pub fn input(&self) -> Option<&HudInput> {
        self.0.input()
    }
    /// Shows the announcement on this surface.
    pub fn show(&self, tree: &Tree) {
        self.0.show(tree);
    }
    pub fn set_timeout(&self, timeout: Duration) {
        self.0.set_timeout(timeout);
    }
    /// How the HUD is placed; see [`HudSurface::placement`].
    pub fn placement(&self) -> HudPlacement {
        self.0.placement()
    }
    /// Tells the HUD which work area to appear on; see [`HudSurface::place_within`].
    pub fn place_within(&self, area: Rect) {
        self.0.place_within(area);
    }
}

/// A surface binds the session queue once and arms a fresh target on each show.
#[derive(Default)]
pub struct HudInput {
    callback: std::cell::RefCell<Option<crate::tray::TrayActionCallback>>,
    current: std::cell::RefCell<HudPress>,
}

impl HudInput {
    pub fn bind(&self, callback: crate::tray::TrayActionCallback) {
        self.callback.replace(Some(callback));
    }
    pub fn current(&self) -> HudPress {
        self.current.borrow().clone()
    }
    pub fn arm(&self, tree: &Tree) -> HudPress {
        self.current.borrow().cancel();
        let press = HudPress(std::sync::Arc::new(std::sync::Mutex::new(
            tree.root()
                .action
                .clone()
                .zip(self.callback.borrow().clone()),
        )));
        self.current.replace(press.clone());
        press
    }
}

type Activation = (crate::tray::TrayAction, crate::tray::TrayActionCallback);

/// Native events can outlive the card or cross threads. Only the first press wins.
#[derive(Default, Clone)]
pub struct HudPress(std::sync::Arc<std::sync::Mutex<Option<Activation>>>);

impl std::fmt::Debug for HudPress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HudPress")
            .field("enabled", &self.enabled())
            .finish()
    }
}

impl HudPress {
    pub fn enabled(&self) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }
    pub fn cancel(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
    pub fn activate(&self) -> bool {
        let activation = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some((action, callback)) = activation {
            callback(action);
            true
        } else {
            false
        }
    }
}
