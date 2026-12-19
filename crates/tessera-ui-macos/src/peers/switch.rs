// SPDX-License-Identifier: GPL-3.0-or-later
//! The switch and the caption of one a row does not title.

use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAppearanceCustomization, NSButton, NSControlSize, NSControlStateValueOff, NSSwitch,
};
use objc2_core_foundation::CGRect;
use objc2_foundation::NSString;
use objc2_quartz_core::CALayer;
use tessera_ui::toolkit::component::{Look, NodeKind};
use tessera_ui::toolkit::drawn::{ControlFace, DrawnValues};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::names::ControlSize;

use super::factory::AppKitFactory;
use super::helpers::spec_color;
use super::native::{Built, Native};
use super::peer::AppKitPeer;
use super::target::ControlTarget;
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};

struct BoxIvars {
    drawn: Rc<DrawnValues>,
    face: Retained<CALayer>,
}

// The check box of a captioned one: the system's own, with the core's face over its box
// while unchecked. The caption stays the system's, so the face covers the box alone.
define_class!(
    // SAFETY: `NSButton` is subclassed on the main thread; the ivars are plain values.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraCaptionedBox"]
    #[ivars = BoxIvars]
    struct CaptionedBox;

    impl CaptionedBox {
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            // SAFETY: NSView's own method, no arguments.
            let _: () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            self.paint();
        }

        #[unsafe(method(setState:))]
        fn set_state(&self, state: isize) {
            // SAFETY: NSButton's own method; `state` is the NSInteger it takes.
            let _: () = unsafe { msg_send![super(self), setState: state] };
            self.paint();
        }

        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: NSView's own method, no arguments.
            let _: () = unsafe { msg_send![super(self), layout] };
            self.paint();
        }
    }
);

/// The face over the box of a captioned check box: the core's, while unchecked; a checked box
/// keeps the system's accent-filled one.
fn box_face(drawn: &DrawnValues, dark: bool, unchecked: bool) -> Option<ControlFace> {
    let scheme = if dark { &drawn.dark } else { &drawn.light };
    unchecked.then_some(scheme.checkbox_face)
}

impl CaptionedBox {
    fn new(mtm: MainThreadMarker, drawn: Rc<DrawnValues>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(BoxIvars {
            drawn,
            face: CALayer::new(),
        });
        // SAFETY: a freshly allocated `NSButton` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        this.setButtonType(objc2_app_kit::NSButtonType::Switch);
        this.setTitle(&NSString::new());
        this.setWantsLayer(true);
        if let Some(layer) = this.layer() {
            layer.addSublayer(&this.ivars().face);
        }
        this.paint();
        this
    }

    fn paint(&self) {
        let ivars = self.ivars();
        let layer = &ivars.face;
        let dark = crate::thumbnail::is_dark(&self.effectiveAppearance());
        let face = box_face(&ivars.drawn, dark, self.state() == NSControlStateValueOff);
        layer.setHidden(face.is_none());
        let Some(face) = face else { return };
        // The box the system draws is the image of the cell.
        let bounds = self.bounds();
        let rect: CGRect = self
            .cell()
            .map_or(CGRect::ZERO, |cell| cell.imageRectForBounds(bounds));
        layer.setFrame(rect);
        layer.setZPosition(10.0);
        self.effectiveAppearance()
            .performAsCurrentDrawingAppearance(&block2::RcBlock::new(|| {
                layer.setBackgroundColor(Some(&spec_color(face.fill).CGColor()));
                layer.setBorderColor(Some(&spec_color(face.border).CGColor()));
            }));
        layer.setCornerRadius(f64::from(ivars.drawn.checkbox_radius));
        layer.setBorderWidth(face.border_width);
    }
}

impl AppKitFactory {
    /// A switch with its caption after it, in a line.
    fn captioned(&mut self, node: &ResolvedNode, switch: Retained<NSSwitch>) -> AppKitPeer {
        let caption = widgets::label(self.mtm, "", false);
        let gap = self.gap_of(node);
        let outer = stack::stack(self.mtm, stack::Axis::Horizontal, gap);
        outer.addArrangedSubview(&switch);
        outer.addArrangedSubview(&caption);
        let target = ControlTarget::wire(&switch, node, NodeKind::Switch, &self.events, None);
        let built = Built {
            native: Native::Captioned {
                outer,
                switch,
                caption,
            },
            slot: None,
            owner: Some(Box::new(target)),
        };
        self.peer(node, NodeKind::Switch, built)
    }

    pub(super) fn realize_switch(&mut self, node: &ResolvedNode) -> AppKitPeer {
        // A switch the page draws as a check box is the system's check box; a plain one keeps
        // no caption of its own (`apply` leaves its title empty), a captioned one shows its
        // text beside the box.
        if matches!(node.look, Look::Checkbox | Look::CaptionedCheckbox) {
            // The core's face covers the box alone, never the frame the row stretches.
            let check = CaptionedBox::new(self.mtm, node.drawn.clone());
            return self.reporting(node, NodeKind::Switch, Retained::into_super(check));
        }
        let switch = NSSwitch::new(self.mtm);
        // The size class the node names is the size of the control.
        if node.control_size == ControlSize::Compact {
            switch.setControlSize(NSControlSize::Small);
        }
        // The switch of a row leaves its caption to the title of the row; one the row does not
        // title says what it turns beside itself.
        if !node.row_captions {
            return self.captioned(node, switch);
        }
        self.reporting(node, NodeKind::Switch, switch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An unchecked captioned box takes the core's face of each theme; a checked one takes none.
    #[test]
    fn an_unchecked_captioned_box_takes_the_core_face_and_a_checked_one_none() {
        let drawn = DrawnValues::DEFAULT;
        assert_eq!(
            box_face(&drawn, false, true),
            Some(drawn.light.checkbox_face)
        );
        assert_eq!(box_face(&drawn, true, true), Some(drawn.dark.checkbox_face));
        assert_ne!(drawn.light.checkbox_face, drawn.dark.checkbox_face);
        assert_eq!(box_face(&drawn, false, false), None);
        assert_eq!(box_face(&drawn, true, false), None);
    }
}
