// SPDX-License-Identifier: GPL-3.0-or-later
//! The badge on the top edge of a card, in a see-through panel over the card's own.
//!
//! The card's panel keeps its size, its mask and the shadow the system cuts from its shape. This
//! one is as wide as the card and higher by the room the core states, and takes no click, so the
//! room and the badge leave the pointer to the window below.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAccessibility, NSBackingStoreType, NSColor, NSPanel, NSView, NSWindow,
    NSWindowAnimationBehavior, NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_quartz_core::CALayer;
use tessera_core::geometry::Rect;
use tessera_i18n::TextDirection;
use tessera_ui::hud::{BADGE, HudCard};

pub(super) struct BadgeWindow {
    pub(super) panel: Retained<NSPanel>,
    root: Retained<NSView>,
}

impl BadgeWindow {
    pub(super) fn new(mtm: MainThreadMarker) -> Self {
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            NSRect::ZERO,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: this value owns the retained panel.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setIgnoresMouseEvents(true);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        // The badge has the shadow of the core, not the one of a window.
        panel.setHasShadow(false);
        panel.setHidesOnDeactivate(false);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setAccessibilityElement(false);
        let root = NSView::new(mtm);
        root.setWantsLayer(true);
        panel.setContentView(Some(&root));
        Self { panel, root }
    }

    /// Shows `image` alone, with the shadow of the badge.
    pub(super) fn hold(&self, image: &NSView) {
        // SAFETY: `superview` only reads the view's parent, on the main thread.
        if unsafe { image.superview() }.as_deref() == Some(&*self.root) {
            return;
        }
        for earlier in self.root.subviews().iter() {
            earlier.removeFromSuperview();
        }
        self.root.addSubview(image);
        image.setTranslatesAutoresizingMaskIntoConstraints(true);
        image.setWantsLayer(true);
        if let Some(layer) = image.layer() {
            let shadow = BADGE.shadow;
            let color = crate::thumbnail::srgb([shadow.red, shadow.green, shadow.blue], 1.0);
            layer.setShadowColor(Some(&color.CGColor()));
            layer.setShadowOpacity(f32::from(shadow.alpha_percent) / 100.0);
            // The layer has y up, the offset of the core is down.
            layer.setShadowOffset(NSSize::new(0.0, -f64::from(BADGE.shadow_offset_y)));
            // A CSS blur spreads twice as far as a layer's shadow radius.
            layer.setShadowRadius(f64::from(BADGE.shadow_blur) / 2.0);
        }
    }

    /// Puts the panel over `card` and the image where the core says. Both panels start at the
    /// same bottom left corner.
    pub(super) fn place(&self, card: &NSWindow, look: &HudCard, direction: TextDirection) {
        let mut frame = card.frame();
        let height = frame.size.height;
        let place = Rect::new(0, 0, frame.size.width as u32, height as u32)
            .and_then(|card| look.badge(card, direction));
        frame.size.height += f64::from(look.badge_room());
        self.panel.setFrame_display(frame, false);
        if let (Some(place), Some(image)) = (place, self.root.subviews().firstObject()) {
            let side = NSSize::new(f64::from(place.width()), f64::from(place.height()));
            image.setFrame(NSRect::new(
                NSPoint::new(
                    f64::from(place.x()),
                    height - f64::from(place.y()) - side.height,
                ),
                side,
            ));
        }
    }

    /// Brings the panel to the screen with `card`, which is on it.
    pub(super) fn show_on(&self, card: &NSWindow) {
        if self.panel.parentWindow().is_none() {
            self.panel.setLevel(card.level());
            self.panel.setCollectionBehavior(card.collectionBehavior());
            // SAFETY: the panel is a live window that is not a child of any other.
            unsafe { card.addChildWindow_ordered(&self.panel, NSWindowOrderingMode::Above) };
        }
    }

    pub(super) fn layer(&self) -> Option<Retained<CALayer>> {
        self.root.layer()
    }
}

/// Takes `card` and its badge off the screen.
pub(super) fn take_away(card: &NSWindow) {
    for badge in card.childWindows().iter().flat_map(|all| all.iter()) {
        card.removeChildWindow(&badge);
        badge.orderOut(None);
    }
    card.orderOut(None);
}
