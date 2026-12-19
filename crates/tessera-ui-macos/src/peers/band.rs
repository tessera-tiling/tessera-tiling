// SPDX-License-Identifier: GPL-3.0-or-later
//! The stack of a banner: the band the core declares, drawn again whenever its appearance
//! changes. A layer keeps the `CGColor` it was given, resolved once in the appearance current
//! then, so a fill and a bar set at the first draw stay the light ones when the reader turns
//! the window dark, while the text (a dynamic colour) follows and is lost on the old fill.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSLayoutAttribute, NSStackView, NSUserInterfaceLayoutOrientation};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Measure;

/// What the band was last drawn from: drawn again from this when the appearance changes.
#[derive(Clone, Copy)]
struct Drawn {
    bar: Option<Measure>,
    level: Level,
    values: DrawnValues,
}

pub(super) struct BandIvars {
    drawn: RefCell<Option<Drawn>>,
}

define_class!(
    // SAFETY: `NSStackView` is subclassed on the main thread; the ivar is plain values.
    #[unsafe(super(NSStackView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraBandStack"]
    #[ivars = BandIvars]
    pub(super) struct BandStack;

    impl BandStack {
        // SAFETY: the signature below is that of `NSView`.
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn view_did_change_effective_appearance(&self) {
            // SAFETY: forwarding to `NSStackView` keeps its own handling.
            unsafe {
                let _: () = msg_send![super(self), viewDidChangeEffectiveAppearance];
            }
            self.redraw();
        }
    }
);

impl BandStack {
    /// A stack made as any other, whose fill and bar follow the appearance it is shown in.
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(BandIvars {
            drawn: RefCell::new(None),
        });
        // SAFETY: `this` is a freshly allocated subclass of `NSStackView`.
        let stack: Retained<Self> = unsafe { msg_send![super(this), init] };
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setAlignment(NSLayoutAttribute::Leading);
        stack.setSpacing(0.0);
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        stack
    }

    /// Draws the band from the values and keeps them for the next appearance.
    pub(super) fn draw(&self, bar: Option<Measure>, level: Level, values: &DrawnValues) {
        *self.ivars().drawn.borrow_mut() = Some(Drawn {
            bar,
            level,
            values: *values,
        });
        self.redraw();
    }

    fn redraw(&self) {
        let drawn = *self.ivars().drawn.borrow();
        if let Some(Drawn { bar, level, values }) = drawn {
            crate::preferences::toast::draw_band(self, bar, level, &values);
        }
    }
}
