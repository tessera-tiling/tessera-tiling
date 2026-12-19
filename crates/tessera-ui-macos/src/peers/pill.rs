// SPDX-License-Identifier: GPL-3.0-or-later
//! The stack of a toast: a pill whose ends are as round as the drawn radius asks and no rounder
//! than its own height allows.

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSLayoutAttribute, NSStackView, NSStackViewSpacingUseDefault, NSUserInterfaceLayoutOrientation,
};

pub(super) struct PillIvars {
    radius: Cell<f64>,
}

define_class!(
    // SAFETY: `NSStackView` is subclassed on the main thread; the ivar is a plain number.
    #[unsafe(super(NSStackView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPillStack"]
    #[ivars = PillIvars]
    pub(super) struct PillStack;

    impl PillStack {
        // SAFETY: the signature below is that of `NSView`.
        #[unsafe(method(layout))]
        fn layout(&self) {
            self.keep_gap();
            // SAFETY: forwarding to `NSStackView` keeps its own layout.
            unsafe {
                let _: () = msg_send![super(self), layout];
            }
            self.round();
        }
    }
);

impl PillStack {
    /// A stack made as any other, whose ends round to the radius it is given at most.
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PillIvars {
            radius: Cell::new(0.0),
        });
        // SAFETY: `this` is a freshly allocated subclass of `NSStackView`.
        let stack: Retained<Self> = unsafe { msg_send![super(this), init] };
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setAlignment(NSLayoutAttribute::Leading);
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        stack
    }

    /// The radius the drawn values ask for: a layer rounds its corners by that radius across and
    /// down apart, so a radius past half the height makes the ends elliptical.
    pub(super) fn set_radius(&self, radius: f64) {
        self.ivars().radius.set(radius);
        self.round();
    }

    /// The parts of a pill stand the drawn gap apart: the room a peer asked for after a part
    /// while the stack still had another spacing is not the toast's.
    fn keep_gap(&self) {
        for part in self.arrangedSubviews().iter() {
            if self.customSpacingAfterView(&part) != NSStackViewSpacingUseDefault {
                self.setCustomSpacing_afterView(NSStackViewSpacingUseDefault, &part);
            }
        }
    }

    fn round(&self) {
        if let Some(layer) = self.layer() {
            let half = self.frame().size.height / 2.0;
            layer.setCornerRadius(self.ivars().radius.get().min(half));
        }
    }
}
