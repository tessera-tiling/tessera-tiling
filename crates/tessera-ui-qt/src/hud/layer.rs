// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the HUD window lives: the plain Tool window on X11 or the layer-shell overlay on Wayland, the QML it loads and the screens it reports.

use super::*;

/// The Qt platform plugin of a Wayland session.
pub(super) const WAYLAND: &str = "wayland";

/// Whether the session draws through a Wayland compositor.
pub(super) fn on_wayland() -> bool {
    shim::platform_name().is_some_and(|name| name.starts_with(WAYLAND))
}

/// Loads the HUD window at `url` dressed in the card the core declares: the QML holds no measure
/// or colour of its own.
pub fn load(url: &str, drawn: &DrawnValues) -> Option<Root> {
    let root = shim::load(url)?;
    dress(root, drawn);
    // Whether the window stays above the others is the core's value for the HUD surface.
    let above =
        tessera_ui::toolkit::id::Surface::Hud.stacking() == tessera_ui::stacking::Stacking::Above;
    root.set_text(OBJECT_NAME, "above", &above.to_string());
    Some(root)
}

/// Gives the card of `root` the measures and colours of `drawn`.
pub(super) fn dress(root: Root, drawn: &DrawnValues) {
    for (property, value) in card_numbers(drawn) {
        set_card_number(root, property, value);
    }
    for (property, color) in card_colors(drawn) {
        root.set_text(CARD_OBJECT_NAME, property, &qml_color(color));
    }
}

/// Loads the window the session needs: the layer-shell overlay on Wayland, else (or when the
/// module is missing) the plain window.
pub fn load_window(drawn: &DrawnValues) -> Option<Root> {
    if on_wayland()
        && let Some(root) = load(HUD_LAYER_URL, drawn)
    {
        return Some(root);
    }
    load(HUD_URL, drawn)
}

/// One screen as `HudWindow.screenRects` reports it, in the logical pixels of the desktop.
#[derive(serde::Deserialize)]
pub(super) struct ScreenJson {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) w: u32,
    pub(super) h: u32,
}

/// The screens Qt knows, as the rectangles the work area the core handed over is read against.
pub(super) fn screens(root: Root) -> Vec<Rect> {
    let reported: Vec<ScreenJson> = root
        .text_of(OBJECT_NAME, "screenRects")
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default();
    reported
        .into_iter()
        .filter_map(|screen| Rect::new(screen.x, screen.y, screen.w, screen.h))
        .collect()
}

/// Overlay window layer for Qt/QML driven by [`HudTimeline`].
pub struct QtHudLayer {
    pub(super) root: Option<Rc<shim::GuardedRoot>>,
    pub(super) bounds: Option<Rect>,
    pub(super) opacity: f64,
    pub(super) scale: f64,
    pub(super) visible: bool,
    pub(super) destroyed: bool,
}

impl QtHudLayer {
    /// Creates a layer with no QML window yet; [`QtHudLayer::attach`] hands it the window once
    /// it loads.
    #[must_use]
    pub const fn headless() -> Self {
        Self {
            root: None,
            bounds: None,
            opacity: 0.0,
            scale: 1.0,
            visible: false,
            destroyed: false,
        }
    }

    /// Realizes the timeline on the loaded HUD window `root`.
    pub(super) fn attach(&mut self, root: Rc<shim::GuardedRoot>) {
        self.root = Some(root);
    }

    /// Last placement bounds passed to [`HudWindowLayer::show_at`].
    #[must_use]
    pub const fn bounds(&self) -> Option<Rect> {
        self.bounds
    }

    /// Last opacity passed to [`HudWindowLayer::set_presentation`].
    #[must_use]
    pub const fn opacity(&self) -> f64 {
        self.opacity
    }

    /// Last uniform scale passed to [`HudWindowLayer::set_presentation`].
    #[must_use]
    pub const fn scale(&self) -> f64 {
        self.scale
    }

    /// The opacity the live card shows, read back from the QML window; `None` while the window
    /// is hidden or the layer has none.
    #[must_use]
    pub fn shown_opacity(&self) -> Option<f64> {
        let root = self.root.as_ref()?.get()?;
        if root.text_of(OBJECT_NAME, "visible")? != "true" {
            return None;
        }
        root.text_of(CARD_OBJECT_NAME, "opacity")?.parse().ok()
    }

    /// Whether the layer is currently visible.
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Whether [`HudWindowLayer::destroy`] has been called.
    #[must_use]
    pub const fn is_destroyed(&self) -> bool {
        self.destroyed
    }
}

impl HudWindowLayer for QtHudLayer {
    fn show_at(&mut self, bounds: Rect) {
        if self.destroyed {
            return;
        }
        // The card is fitted and placed by `show_card`; the bounds are the work area it fits in.
        self.bounds = Some(bounds);
        self.visible = true;
    }

    fn set_presentation(&mut self, opacity: f64, scale: f64) {
        if self.destroyed {
            return;
        }
        let clamped_opacity = opacity.clamp(0.0, 1.0);
        self.opacity = clamped_opacity;
        self.scale = scale;
        if let Some(root) = self.root.as_ref().and_then(|root| root.get()) {
            set_card_number(root, "opacity", clamped_opacity);
            set_card_number(root, "scale", scale);
        }
    }

    fn hide(&mut self) {
        self.visible = false;
        if let Some(root) = self.root.as_ref().and_then(|root| root.get()) {
            super::card::forget_comparison(root);
        }
        if let Some(root) = self.root.as_ref().and_then(|root| root.get()) {
            if let Some(key) = root
                .text_of(OBJECT_NAME, "swapCacheKey")
                .filter(|key| !key.is_empty())
            {
                shim::clear_swap_frames(&key);
                root.set_text(OBJECT_NAME, "swapCacheKey", "");
            }
            root.invoke("dismiss");
        }
    }

    fn destroy(&mut self) {
        self.visible = false;
        if let Some(root) = self.root.as_ref().and_then(|root| root.get()) {
            super::card::forget_comparison(root);
        }
        self.destroyed = true;
        if let Some(root) = self.root.take().and_then(|root| root.get()) {
            if let Some(key) = root
                .text_of(OBJECT_NAME, "swapCacheKey")
                .filter(|key| !key.is_empty())
            {
                shim::clear_swap_frames(&key);
                root.set_text(OBJECT_NAME, "swapCacheKey", "");
            }
            root.invoke("dismiss");
        }
    }
}
