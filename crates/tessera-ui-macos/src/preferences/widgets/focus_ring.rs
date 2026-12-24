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

/// The name of the ring layer, which the conformance test finds it by.
const RING_LAYER: &str = "tessera-focus-ring";
/// The stroke, in points; Increase Contrast widens it.
const STROKE: f64 = 2.0;
const STROKE_INCREASED_CONTRAST: f64 = 3.0;
/// How far the stroke sits outside the control's ring mask. A row of a list has none: the box of
/// the list cuts what lies outside a row, and the next row covers it.
const OUTSET: f64 = 2.0;
/// The corner of a ring around a control that rounds nothing itself.
const FALLBACK_RADIUS: f64 = 6.0;

thread_local! {
    /// The one ring layer: the keyboard focus is in one control at a time.
    static RING: RefCell<Option<Retained<CALayer>>> = const { RefCell::new(None) };
    /// Whether the last input of the person was a key: a row of a list has a ring only then.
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

/// The corner a ring needs to run parallel to the box that cuts `row`: the radius of the box less
/// the room between the two. `None` for a row that touches neither end of a round box.
fn box_corner(row: &NSView) -> Option<f64> {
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
            let beside = frame.origin.x - all.origin.x;
            let below = frame.origin.y - all.origin.y;
            let above = all.size.height - below - frame.size.height;
            // The border of the box may stand between the two.
            let at_an_end = below.abs().min(above.abs()) <= STROKE;
            return at_an_end.then(|| (layer.cornerRadius() - beside).max(0.0));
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
    let row = crate::peers::is_list_row(&control);
    if row && !BY_KEY.get() {
        return;
    }
    let outset = if row { 0.0 } else { OUTSET };
    control.setWantsLayer(true);
    // The ring sits outside the control: a bezel that clips to its bounds would hide it.
    control.setClipsToBounds(false);
    let Some(host) = control.layer() else {
        return;
    };
    let dark = crate::thumbnail::is_dark(&window.effectiveAppearance());
    let [red, green, blue] = crate::peers::accent_rgb(dark);
    let stroke_color = crate::thumbnail::srgb([red, green, blue], 1.0);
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
    let own_radius = host.cornerRadius();
    let radius = if row && let Some(parallel) = box_corner(&control) {
        parallel
    } else if own_radius > 0.0 {
        own_radius + outset
    } else {
        FALLBACK_RADIUS.min(frame.size.height / 2.0)
    };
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
    ring.setBorderWidth(if wide {
        STROKE_INCREASED_CONTRAST
    } else {
        STROKE
    });
    ring.setBorderColor(Some(&stroke_color.CGColor()));
    host.addSublayer(&ring);
    // The parts of a row stand under the ring that runs inside it.
    ring.setZPosition(1.0);
    CATransaction::commit();
}
