// SPDX-License-Identifier: GPL-3.0-or-later
//! Short-lived heads-up display for layout, scope, and geometry feedback.
//!
//! [`hud_text`] is pure and testable without a display; [`Hud`] holds the
//! surface drawn by the selected UI provider ([`HudSurface`]), a single window
//! that hides itself after a short timeout. The HUD reports what the backend
//! reconciled; it never issues geometry itself.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;

use crate::toolkit::component::{TextRef, Tree, TreeNode};
use crate::toolkit::drawn::DrawnValues;

mod appearance;
mod bad_news;
mod badge;
mod card;
mod lifetime;
mod message;
mod notice;
mod place;
mod shadow;
mod swap_copy;
#[cfg(test)]
mod tests;
mod timeline;

pub use appearance::{HUD_SCHEME, center_hud_fields, hud_picture_scheme};
pub use badge::{
    BADGE, BADGE_ICON_NAME, BADGE_RAISE_MS, BADGE_RGBA, BADGE_RGBA_SIDE, Badge, BadgeRoom,
};
pub use card::{
    HUD_BUTTON, HUD_CARD, HUD_CARD_MATERIAL_FILL, HudButton, HudCard, HudColor, LINES_GAP,
};
pub use lifetime::{
    HudGeneration, HudLoad, UNOPENED_WINDOW, expiry_after, screen_holds_work_area,
    session_placement,
};
pub use message::{HudMessage, hud_text};
pub use notice::{
    HudNotice, HudPictureSource, HudPlacement, NativeWindow, NoticeAction, Reorganized,
    RestoreOutcome,
};
pub use place::{
    HudFit, HudScreen, SWAP_ARROW_WIDTH, SWAP_CARD_CLEARANCE, SWAP_CARD_PADDING_BOTTOM,
    SWAP_CARD_PADDING_TOP, SWAP_CARD_PADDING_X, SWAP_CARD_WIDTH, SWAP_PICTURE_ASPECT,
    SWAP_PICTURE_GAP, SWAP_PICTURE_MIN_WIDTH, centered_origin, fit_card, fit_swap_card, hud_screen,
    swap_arrow, swap_picture_width,
};
pub use shadow::card_shadow;
pub use swap_copy::swap_conflict_text;
pub use timeline::{
    HudDriver, HudPhase, HudStep, HudTimeline, HudWindowLayer, SwapContentTimeline,
    paint_hud_layer_card,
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
    "hud-spoken",
    "hud-spoken-warning",
    "hud-spoken-error",
    "hud-notified-error",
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
    "hud-first-arrangement",
    "hud-tiling-left-off",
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
    "hud-new-version",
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

/// Whether a card may be activated or take the keyboard focus. A press with the pointer never
/// does that. A request with the pointer elsewhere, as a screen reader makes it, may.
pub const fn card_may_take_focus(pointer_on_card: bool) -> bool {
    !pointer_on_card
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
    /// Runs a move once the manager can accept it. Synchronous surfaces are ready on return.
    fn after_map(&self, place: Box<dyn FnOnce()>) {
        place();
    }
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
pub struct Hud {
    surface: Box<dyn HudSurface>,
    /// The display time the user chose.
    timeout: Cell<Duration>,
    /// The time the surface holds now.
    held: Cell<Duration>,
    /// Whether the last card has an action.
    pressable: Cell<bool>,
    /// The least time a card with an action stays.
    action_timeout: Duration,
}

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
        drawn: DrawnValues,
    ) -> Self {
        Self {
            surface: app.hud().create_hud(timeout, localizer, drawn),
            timeout: Cell::new(timeout),
            held: Cell::new(timeout),
            pressable: Cell::new(false),
            action_timeout: action_timeout(&drawn),
        }
    }

    /// Wraps a surface a provider (or a test double) already built, for the default time.
    pub fn from_surface(surface: Box<dyn HudSurface>) -> Self {
        Self {
            surface,
            timeout: Cell::new(HUD_TIMEOUT),
            held: Cell::new(HUD_TIMEOUT),
            pressable: Cell::new(false),
            action_timeout: action_timeout(&DrawnValues::DEFAULT),
        }
    }

    /// Destroys the HUD surface.
    pub fn destroy(&self) {
        self.surface.destroy();
    }
    /// The input of the current surface, when available.
    pub fn input(&self) -> Option<&HudInput> {
        self.surface.input()
    }
    /// Shows the announcement on this surface. A card with an action stays long enough to press.
    pub fn show(&self, tree: &Tree) {
        self.show_for(tree, false);
    }

    pub(crate) fn show_for(&self, tree: &Tree, hold_longer: bool) {
        self.pressable
            .set(hold_longer || tree.nodes().any(|node| node.action.is_some()));
        self.hold();
        self.surface.show(tree);
    }
    /// The display time the user chose. It does not shorten a card with an action.
    pub fn set_timeout(&self, timeout: Duration) {
        self.timeout.set(timeout);
        self.hold();
    }
    /// Gives the surface the time of the last card, when it holds another one.
    fn hold(&self) {
        let chosen = self.timeout.get();
        let time = if self.pressable.get() {
            chosen.max(self.action_timeout)
        } else {
            chosen
        };
        if self.held.replace(time) != time {
            self.surface.set_timeout(time);
        }
    }
    /// How the HUD is placed; see [`HudSurface::placement`].
    pub fn placement(&self) -> HudPlacement {
        self.surface.placement()
    }
    pub(crate) fn after_map(&self, place: Box<dyn FnOnce()>) {
        self.surface.after_map(place);
    }
    /// Tells the HUD which work area to appear on; see [`HudSurface::place_within`].
    pub fn place_within(&self, area: Rect) {
        self.surface.place_within(area);
    }
}

fn action_timeout(drawn: &DrawnValues) -> Duration {
    Duration::from_millis(drawn.notice.action_timeout_ms.into())
}

/// A surface binds the session queue once and arms a fresh target on each show.
#[derive(Default)]
pub struct HudInput {
    callback: RefCell<Option<crate::tray::TrayActionCallback>>,
    current: RefCell<HudPress>,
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
        let buttons = tree
            .nodes()
            .filter_map(|node| Some((node.id.clone(), node.action.clone()?, node.text.clone()?)))
            .collect::<Vec<_>>();
        let callback = if buttons.is_empty() {
            None
        } else {
            self.callback.borrow().clone()
        };
        let press = HudPress {
            buttons: buttons.into(),
            callback: std::sync::Arc::new(std::sync::Mutex::new(callback)),
        };
        self.current.replace(press.clone());
        press
    }
}

/// A presentation owns one callback shared by its named controls.
#[derive(Default, Clone)]
pub struct HudPress {
    buttons: std::sync::Arc<
        [(
            crate::toolkit::id::NodeId,
            crate::tray::TrayAction,
            crate::toolkit::component::TextRef,
        )],
    >,
    callback: std::sync::Arc<std::sync::Mutex<Option<crate::tray::TrayActionCallback>>>,
}

impl std::fmt::Debug for HudPress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HudPress")
            .field("enabled", &self.enabled())
            .finish()
    }
}

impl HudPress {
    pub fn enabled(&self) -> bool {
        self.callback
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }
    pub fn cancel(&self) {
        self.callback
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
    }
    pub fn activate(&self) -> bool {
        self.activate_button(0)
    }
    pub fn labels(&self, localizer: &tessera_i18n::Localizer) -> Vec<String> {
        self.buttons
            .iter()
            .map(|(_, _, label)| label.resolve(localizer))
            .collect()
    }
    pub fn control(&self, event: crate::toolkit::event::UiEvent) -> bool {
        use crate::{preferences::edit::Edit, toolkit::event::UiEvent};
        let UiEvent::Control {
            node,
            input: Edit::Press,
        } = event
        else {
            return false;
        };
        self.buttons
            .iter()
            .position(|(id, _, _)| *id == node)
            .is_some_and(|i| self.activate_button(i))
    }
    pub fn activate_button(&self, index: usize) -> bool {
        self.activate_button_dismissing(index, || {})
    }

    fn activate_button_dismissing(&self, index: usize, dismiss: impl FnOnce()) -> bool {
        let Some((_, action, _)) = self.buttons.get(index) else {
            return false;
        };
        let callback = self
            .callback
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(callback) = callback {
            dismiss();
            callback(action.clone());
            true
        } else {
            false
        }
    }
}
