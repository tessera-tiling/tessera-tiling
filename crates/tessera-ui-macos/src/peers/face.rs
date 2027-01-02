// SPDX-License-Identifier: GPL-3.0-or-later
//! The face of a push button: the fill, border and shadow the
//! core declares, on the layer of the system's own button, which keeps its size and its title.

use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAppearanceCustomization, NSButton, NSButtonCell, NSColor, NSEvent, NSEventModifierFlags,
    NSPopUpButton, NSTextAlignment, NSView,
};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSEdgeInsets, NSString};
use tessera_ui::toolkit::drawn::{ControlFace, DrawnValues, SchemeValues};

use super::controls::{accent_paint, card_rgb};
use super::helpers::spec_color;

define_class!(
    // SAFETY: the button is an AppKit object confined to the main thread.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraKeyboardButton"]
    #[ivars = f64]
    pub(super) struct KeyboardButton;

    impl KeyboardButton {
        // Without a bezel the system leaves no room beside the title.
        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> CGSize {
            // SAFETY: `intrinsicContentSize` is NSView's own method and takes no arguments.
            let own: CGSize = unsafe { msg_send![super(self), intrinsicContentSize] };
            CGSize::new(own.width + 2.0 * self.ivars(), own.height)
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let modifiers = NSEventModifierFlags::Shift | NSEventModifierFlags::Control
                | NSEventModifierFlags::Option | NSEventModifierFlags::Command;
            if event.keyCode() == 49 {
                if !event.isARepeat() && !event.modifierFlags().intersects(modifiers) && self.isEnabled() {
                    // SAFETY: the button and its target belong to the main-thread AppKit tree.
                    unsafe { self.performClick(None) };
                }
            } else {
                // SAFETY: `keyDown:` is NSResponder's method and the event is live.
                let _: () = unsafe { msg_send![super(self), keyDown: event] };
            }
        }
    }
);

impl KeyboardButton {
    /// A borderless button that keeps `inline` points of room on each side of its title.
    pub(super) fn new(mtm: MainThreadMarker, inline: f64) -> Retained<Self> {
        // SAFETY: the allocated object is a fresh NSButton subclass.
        let button: Retained<Self> =
            unsafe { msg_send![super(Self::alloc(mtm).set_ivars(inline)), init] };
        button.setTitle(&NSString::new());
        button
    }
}

pub(super) struct FaceIvars {
    drawn: Rc<DrawnValues>,
    /// Whether the face is filled with the accent in force, as the core paints a main action.
    prominent: bool,
}

define_class!(
    // SAFETY: `NSButton` is subclassed on the main thread; the ivars are plain values.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraFaceButton"]
    #[ivars = FaceIvars]
    pub(super) struct FaceButton;

    impl FaceButton {
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            // SAFETY: `viewDidChangeEffectiveAppearance` is NSView's own method and takes no arguments.
            let _: () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            self.paint();
        }

        #[unsafe(method(setEnabled:))]
        fn set_enabled(&self, enabled: bool) {
            // SAFETY: `setEnabled:` is NSControl's own method and takes one flag.
            let _: () = unsafe { msg_send![super(self), setEnabled: enabled] };
            self.paint();
        }

        #[unsafe(method(setKeyEquivalent:))]
        fn set_key_equivalent(&self, key: &NSString) {
            // SAFETY: `setKeyEquivalent:` is NSButton's own method and takes one string.
            let _: () = unsafe { msg_send![super(self), setKeyEquivalent: key] };
            self.take_return();
        }

        #[unsafe(method(viewDidMoveToWindow))]
        fn moved_to_window(&self) {
            // SAFETY: `viewDidMoveToWindow` is NSView's own method and takes no arguments.
            let _: () = unsafe { msg_send![super(self), viewDidMoveToWindow] };
            self.take_return();
        }

        // Without a bezel the system leaves no room beside the title.
        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> CGSize {
            // SAFETY: `intrinsicContentSize` is NSView's own method and takes no arguments.
            let own: CGSize = unsafe { msg_send![super(self), intrinsicContentSize] };
            let room = 2.0 * f64::from(self.ivars().drawn.button_padding_inline);
            CGSize::new(own.width + room, own.height)
        }
    }
);

impl FaceButton {
    pub(super) fn new(
        mtm: MainThreadMarker,
        drawn: Rc<DrawnValues>,
        prominent: bool,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(FaceIvars { drawn, prominent });
        // SAFETY: `this` is a freshly allocated `NSButton` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        this.setTitle(&NSString::new());
        // The system bezel would cover the face, and a bezel that shows only under the pointer
        // draws the title as if the button were off.
        this.setBordered(false);
        this.setAlignment(NSTextAlignment::Center);
        this.setWantsLayer(true);
        this.paint();
        this
    }

    pub(super) fn is_main_action(&self) -> bool {
        self.ivars().prominent
    }

    /// Makes the button that has the Return key the default one of its window, so Return in a text
    /// field presses it too. The system does this only for a button with a bezel.
    fn take_return(&self) {
        let cell = self
            .cell()
            .and_then(|cell| cell.downcast::<NSButtonCell>().ok());
        if let (Some(window), Some(cell)) = (self.window(), cell)
            && self.keyEquivalent().to_string() == "\r"
        {
            window.setDefaultButtonCell(Some(&cell));
        }
    }

    /// Draws the face and hands the title its ink. The system dims that ink when the button is
    /// off, so a main action that is off takes only its fill from the core.
    fn paint(&self) {
        paint_face(self, &self.ivars().drawn);
        if !self.ivars().prominent {
            self.setContentTintColor(Some(&NSColor::labelColor()));
            return;
        }
        let dark = crate::thumbnail::is_dark(&self.effectiveAppearance());
        let paint = accent_paint(dark, card_rgb(dark));
        let ink = crate::thumbnail::srgb(paint.action(true).1, 1.0);
        self.setContentTintColor(Some(&ink));
        if let Some(layer) = self.layer() {
            let fill = crate::thumbnail::srgb(paint.action(self.isEnabled()).0, 1.0);
            layer.setBackgroundColor(Some(&fill.CGColor()));
            layer.setBorderWidth(0.0);
        }
    }
}

/// Draws the face of a push button on the layer of `view`.
pub(super) fn paint_face(view: &NSView, drawn: &DrawnValues) {
    let dark = crate::thumbnail::is_dark(&view.effectiveAppearance());
    let scheme: &SchemeValues = if dark { &drawn.dark } else { &drawn.light };
    let face: ControlFace = scheme.button_face;
    let radius = drawn.control_radius;
    let Some(layer) = view.layer() else { return };
    // Colours resolve in the appearance of the view.
    view.effectiveAppearance()
        .performAsCurrentDrawingAppearance(&block2::RcBlock::new(|| {
            layer.setBackgroundColor(Some(&spec_color(face.fill).CGColor()));
            layer.setBorderColor(Some(&spec_color(face.border).CGColor()));
            layer.setShadowColor(Some(&NSColor::shadowColor().CGColor()));
        }));
    layer.setCornerRadius(f64::from(radius));
    layer.setBorderWidth(face.border_width);
    layer.setShadowOpacity(face.shadow_alpha as f32);
    layer.setShadowRadius(face.shadow_blur);
    // The layer has y up, the face's offset is down.
    layer.setShadowOffset(CGSize::new(0.0, -face.shadow_offset_y));
    layer.setMasksToBounds(false);
}

define_class!(
    // SAFETY: `NSPopUpButton` is subclassed on the main thread; the ivars are plain values.
    #[unsafe(super(NSPopUpButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraFacePopUp"]
    #[ivars = FaceIvars]
    pub(super) struct FacePopUp;

    impl FacePopUp {
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            // SAFETY: `viewDidChangeEffectiveAppearance` is NSView's own method and takes no arguments.
            let _: () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            paint_face(self, &self.ivars().drawn);
        }

        // The bezel-less cell insets its alignment rect by 5 pt; the face is the whole frame.
        #[unsafe(method(alignmentRectInsets))]
        fn alignment_rect_insets(&self) -> NSEdgeInsets {
            NSEdgeInsets { top: 0.0, left: 0.0, bottom: 0.0, right: 0.0 }
        }
    }
);

impl FacePopUp {
    /// A pull-down pop-up with the face of a push button.
    pub(super) fn new(mtm: MainThreadMarker, drawn: Rc<DrawnValues>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(FaceIvars {
            drawn,
            prominent: false,
        });
        // SAFETY: `this` is a freshly allocated `NSPopUpButton` subclass.
        let this: Retained<Self> = unsafe {
            msg_send![super(this), initWithFrame: objc2_foundation::NSRect::ZERO, pullsDown: true]
        };
        // The system bezel would cover the face: the layer is what rests.
        this.setBordered(false);
        this.setWantsLayer(true);
        paint_face(&this, &this.ivars().drawn);
        this
    }
}
