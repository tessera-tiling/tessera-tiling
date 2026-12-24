// SPDX-License-Identifier: GPL-3.0-or-later
//! The face of a push button: the fill, border and shadow the
//! core declares, on the layer of the system's own button, which keeps its size and its title.

use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAppearanceCustomization, NSButton, NSColor, NSPopUpButton, NSTextAlignment, NSView,
};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSEdgeInsets, NSString};
use tessera_ui::toolkit::drawn::{ControlFace, DrawnValues, SchemeValues};

use super::helpers::spec_color;

pub(super) struct FaceIvars {
    drawn: Rc<DrawnValues>,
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
            paint_face(self, self.ivars());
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
    pub(super) fn new(mtm: MainThreadMarker, drawn: Rc<DrawnValues>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(FaceIvars { drawn });
        // SAFETY: `this` is a freshly allocated `NSButton` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        this.setTitle(&NSString::new());
        // The system bezel would cover the face, and a bezel that shows only under the pointer
        // draws the title as if the button were off.
        this.setBordered(false);
        this.setAlignment(NSTextAlignment::Center);
        // The system still dims this ink when the button is off.
        this.setContentTintColor(Some(&NSColor::labelColor()));
        this.setWantsLayer(true);
        paint_face(&this, this.ivars());
        this
    }
}

/// Draws the face of a push button on the layer of `view`.
fn paint_face(view: &NSView, ivars: &FaceIvars) {
    let dark = crate::thumbnail::is_dark(&view.effectiveAppearance());
    let scheme: &SchemeValues = if dark {
        &ivars.drawn.dark
    } else {
        &ivars.drawn.light
    };
    let face: ControlFace = scheme.button_face;
    let radius = ivars.drawn.control_radius;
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
            paint_face(self, self.ivars());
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
        let this = Self::alloc(mtm).set_ivars(FaceIvars { drawn });
        // SAFETY: `this` is a freshly allocated `NSPopUpButton` subclass.
        let this: Retained<Self> = unsafe {
            msg_send![super(this), initWithFrame: objc2_foundation::NSRect::ZERO, pullsDown: true]
        };
        // The system bezel would cover the face: the layer is what rests.
        this.setBordered(false);
        this.setWantsLayer(true);
        paint_face(&this, this.ivars());
        this
    }
}
