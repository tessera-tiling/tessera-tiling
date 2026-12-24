// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The keyboard focus ring of the preferences window: the core's `Focus` colour (3:1 on the
//! window in both schemes, WCAG 2.4.7 / 1.4.11) drawn once as a layer on the focused control,
//! where AppKit's own indicator is a soft, alpha-drawn blue of about 2.4:1. The control keeps
//! its native ring *shape* (`focusRingMaskBounds`, its own corner radius) and loses only the
//! system paint. The layer is static: nothing animates, so Reduce Motion needs no branch.
//! Increase Contrast thickens the stroke.

use std::cell::{Cell, RefCell};

use objc2::Message;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearanceCustomization, NSEvent, NSEventType, NSFocusRingType, NSResponder, NSTableView,
    NSTextField, NSTextView, NSView, NSWindow, NSWorkspace,
};
use objc2_foundation::NSString;
use objc2_quartz_core::{CALayer, CATransaction};
use tessera_ui::toolkit::focus_ring::{self, InBox, Ringed};

/// The name of the ring layer, which the conformance test finds it by.
const RING_LAYER: &str = "tessera-focus-ring";

thread_local! {
    /// The one ring layer: the keyboard focus is in one control at a time.
    static RING: RefCell<Option<Retained<CALayer>>> = const { RefCell::new(None) };
    /// Whether the last input of the person was a key.
    static BY_KEY: Cell<bool> = const { Cell::new(false) };
}

/// Notes whether the person works with the keyboard or the mouse, before `event` does its work.
pub(super) fn follow_input(window: &NSWindow, event: &NSEvent) {
    let by_key = match event.r#type() {
        NSEventType::KeyDown => true,
        NSEventType::LeftMouseDown | NSEventType::RightMouseDown | NSEventType::OtherMouseDown => {
            false
        }
        _ => return,
    };
    if BY_KEY.replace(by_key) != by_key {
        update(window, window.firstResponder().as_deref());
    }
}

/// The control that holds the focus: a text field is focused through its field editor, a
/// text view that lives inside it.
fn focused_control(responder: &NSResponder) -> Option<Retained<NSView>> {
    let view = responder.downcast_ref::<NSView>()?;
    if view.downcast_ref::<NSTextView>().is_none() {
        return Some(view.retain());
    }
    let mut up = Some(view.retain());
    while let Some(candidate) = up {
        if candidate.downcast_ref::<NSTextField>().is_some() {
            return Some(candidate);
        }
        // SAFETY: a plain getter of a view of the window, on the main thread.
        up = unsafe { candidate.superview() };
    }
    Some(view.retain())
}

/// Where `row` stands in the round box that cuts it; `None` when no box over it does.
fn place_in_box(row: &NSView) -> Option<InBox> {
    // SAFETY: plain getters of views of the window, on the main thread.
    let mut up = unsafe { row.superview() };
    while let Some(view) = up {
        if let Some(layer) = view.layer()
            && layer.masksToBounds()
            && layer.cornerRadius() > 0.0
        {
            let (all, frame) = (
                view.bounds(),
                row.convertRect_toView(row.bounds(), Some(&view)),
            );
            let below = frame.origin.y - all.origin.y;
            let above = all.size.height - below - frame.size.height;
            return Some(InBox {
                radius: layer.cornerRadius(),
                beside: frame.origin.x - all.origin.x,
                to_end: below.abs().min(above.abs()),
            });
        }
        // SAFETY: as above.
        up = unsafe { view.superview() };
    }
    None
}

/// Moves the ring to the control `responder` is, or removes it when the focus is on none.
/// Called by the window after every `makeFirstResponder:`. Main thread only.
pub(super) fn update(window: &NSWindow, responder: Option<&NSResponder>) {
    RING.with_borrow(|ring| {
        if let Some(ring) = ring {
            ring.removeFromSuperlayer();
        }
    });
    let Some(control) = responder.and_then(focused_control) else {
        return;
    };
    control.setFocusRingType(NSFocusRingType::None);
    // A source list shows the focus through its selected row; a ring would frame the list.
    if control.downcast_ref::<NSTableView>().is_some() {
        return;
    }
    let ringed = if crate::peers::is_list_row(&control) {
        Ringed::ListRow
    } else if crate::peers::is_main_action(&control) {
        Ringed::Filled
    } else {
        Ringed::Control
    };
    if !ringed.shows(BY_KEY.get()) {
        return;
    }
    let outset = ringed.outset();
    control.setWantsLayer(true);
    // The ring sits outside the control: a bezel that clips to its bounds would hide it.
    control.setClipsToBounds(false);
    let Some(host) = control.layer() else {
        return;
    };
    let dark = crate::thumbnail::is_dark(&window.effectiveAppearance());
    let stroke_color = crate::thumbnail::srgb(focus_ring::color(dark), 1.0);
    let wide = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
    // A control that declares no ring mask (most do not) is ringed around its whole bounds.
    let declared = control.focusRingMaskBounds();
    let mask = if declared.size.width > 0.0 && declared.size.height > 0.0 {
        declared
    } else {
        control.bounds()
    };
    let frame = objc2_core_foundation::CGRect::new(
        objc2_core_foundation::CGPoint::new(mask.origin.x - outset, mask.origin.y - outset),
        objc2_core_foundation::CGSize::new(
            mask.size.width + 2.0 * outset,
            mask.size.height + 2.0 * outset,
        ),
    );
    let radius = ringed.corner(
        host.cornerRadius(),
        frame.size.height,
        place_in_box(&control),
    );
    // No implicit animation: the ring is there the frame the focus is.
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    let ring = RING.with_borrow_mut(|slot| {
        slot.get_or_insert_with(|| {
            let layer = CALayer::new();
            layer.setName(Some(&NSString::from_str(RING_LAYER)));
            layer
        })
        .clone()
    });
    ring.setFrame(frame);
    ring.setCornerRadius(radius);
    ring.setBorderWidth(focus_ring::width(wide));
    ring.setBorderColor(Some(&stroke_color.CGColor()));
    host.addSublayer(&ring);
    // The parts of a row stand under the ring that runs inside it.
    ring.setZPosition(1.0);
    CATransaction::commit();
}
