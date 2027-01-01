// SPDX-License-Identifier: GPL-3.0-or-later
//! A group of chips the core draws as one segmented control (`Look::Segmented`): one
//! `NSSegmentedControl` that selects one segment at a time.
//!
//! Each chip keeps a peer of its own, a button that is never on screen: the realizer adds,
//! moves, updates and removes it like any chip, in a stack the control keeps, and a click on a
//! segment reports the press of its chip. The button only carries the order and the action;
//! the letter, the selection and the enabled state of a segment are those of the chip's node,
//! which the peer hands to the chip (`Segment::show`). The control shows one segment per
//! chip of the stack, in its order, and shows the core's state again after a click until the
//! tree answers.

use std::cell::{Cell, RefCell};

use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBezierPath, NSButton, NSButtonType, NSColor, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName, NSSegmentedControl, NSStackView, NSStringDrawing,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSDictionary, NSString};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::segment_widths;
use tessera_ui::toolkit::names::Color;

use super::factory::AppKitFactory;
use super::helpers::{declared_color, dynamic_spec_color, system_color};
use super::native::{Built, Slot};
use super::peer::AppKitPeer;
use crate::preferences::widgets::stack;

pub(super) struct SegmentsIvars {
    /// The buttons of the chips, one per segment, in the order of the tree.
    store: Retained<NSStackView>,
    look: Look,
    /// Whether the segments are equal parts of the width of the control, as the core says.
    shares: Cell<bool>,
}

/// What the control draws itself: the tray, the pill of the chosen segment, the room round a
/// letter and the radius of the tray.
struct Look {
    selected_ink: Option<Retained<NSColor>>,
    tray: Retained<NSColor>,
    pill: Retained<NSColor>,
    /// The outline inside the edge of a chosen permission level.
    outline: Option<Retained<NSColor>>,
    padding: f64,
    radius: f64,
}

define_class!(
    // SAFETY: `NSSegmentedControl` is subclassed on the main thread; the ivar is a stack the
    // control owns, which `Drop` only releases.
    #[unsafe(super(NSSegmentedControl))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraSegments"]
    #[ivars = SegmentsIvars]
    pub(super) struct Segments;

    impl Segments {
        /// The user clicked a segment: its chip reports the press.
        #[unsafe(method(pick:))]
        fn pick(&self, _sender: Option<&AnyObject>) {
            let chip = usize::try_from(self.selectedSegment())
                .ok()
                .and_then(|at| self.chips().nth(at));
            // The segments show the core's state, not the click, until the tree answers.
            self.sync();
            if let Some(chip) = chip {
                // SAFETY: the action and the target are the ones the chip was wired with.
                unsafe {
                    chip.sendAction_to(chip.action(), chip.target().as_deref());
                }
            }
        }

        /// A tray, one white pill under the chosen segment and the letters: the chosen one in
        /// bold, with no divider between two segments.
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: CGRect) {
            self.paint();
        }

        /// As wide as its segments are, on as many lines as the room it has asks for (the core
        /// declares the group `wrap`), each as high as the system draws the control.
        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> CGSize {
            // SAFETY: forwarding to `NSSegmentedControl` for the height it draws.
            let base: CGSize = unsafe { msg_send![super(self), intrinsicContentSize] };
            let room = self.frame().size.width;
            let room = if room > 0.0 { room } else { f64::INFINITY };
            let placed = Self::placement(self.own_widths(), room);
            let lines = placed.last().map_or(1, |(line, ..)| line + 1);
            let width = placed.iter().map(|(_, left, width)| left + width);
            CGSize::new(width.fold(0.0, f64::max), base.height * lines as f64)
        }

        /// The segments that share the line follow its width.
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: CGSize) {
            // SAFETY: `setFrameSize:` is NSView's own method and takes one size.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.spread();
        }

        /// The buttons that carry the order and the action of the chips, for the host tests.
        #[unsafe(method_id(tesseraHiddenChips))]
        fn hidden_chips(&self) -> Retained<objc2_foundation::NSArray<objc2_app_kit::NSView>> {
            self.ivars().store.arrangedSubviews()
        }

        /// Where the segment `at` is drawn in the control, for the host tests.
        #[unsafe(method(tesseraCellAt:))]
        fn cell_at(&self, at: isize) -> CGRect {
            let bounds = self.bounds();
            usize::try_from(at)
                .ok()
                .and_then(|at| self.cells(bounds.size).get(at).copied())
                .unwrap_or(CGRect::ZERO)
        }
    }
);

pub(super) fn permission_colors(dark: bool, chosen: bool, text: [u8; 3]) -> ([u8; 3], [u8; 3]) {
    super::controls::accent_paint(dark, super::controls::card_rgb(dark)).permission(chosen, text)
}

fn level_edge(dark: bool) -> [u8; 3] {
    super::controls::accent_paint(dark, super::controls::card_rgb(dark)).level_edge(None)
}

impl Segments {
    fn new(mtm: MainThreadMarker, drawn: &DrawnValues, levels: bool) -> Retained<Self> {
        let store = stack::stack(mtm, stack::Axis::Horizontal, 0.0);
        let fill = drawn.card.fill;
        let look = Look {
            selected_ink: levels.then(|| {
                declared_color(|dark| permission_colors(dark, true, Color::Text.srgb(dark)).1)
            }),
            tray: system_color(if levels {
                drawn.levels().0
            } else {
                Color::Inset
            }),
            pill: if levels {
                declared_color(|dark| permission_colors(dark, true, Color::Text.srgb(dark)).0)
            } else {
                dynamic_spec_color(move |dark| if dark { fill.dark } else { fill.light })
            },
            outline: levels.then(|| declared_color(level_edge)),
            padding: f64::from(drawn.chip.padding_inline),
            radius: f64::from(drawn.control_radius),
        };
        let this = Self::alloc(mtm).set_ivars(SegmentsIvars {
            store,
            look,
            shares: Cell::new(false),
        });
        // SAFETY: `this` is a freshly allocated `NSSegmentedControl` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        this.setSelectedSegmentBezelColor(Some(&this.ivars().look.pill));
        // SAFETY: the control is its own target and outlives its use of it; `pick:` takes the
        // sender, as an action does.
        unsafe {
            this.setTarget(Some(&this));
            this.setAction(Some(sel!(pick:)));
        }
        this
    }

    /// The chips of the stack, in the order of the tree: the stack holds nothing else, and a
    /// view that is not a chip is skipped, so the index of a segment is the index of its chip.
    fn chips(&self) -> impl Iterator<Item = Retained<Segment>> {
        self.ivars()
            .store
            .arrangedSubviews()
            .into_iter()
            .filter_map(|view| view.downcast::<Segment>().ok())
    }

    /// Shows one segment per chip, as the chip's node says: its letter, whether it is on and
    /// whether it is enabled.
    fn sync(&self) {
        self.setSegmentCount(isize::try_from(self.chips().count()).unwrap_or(isize::MAX));
        self.setSelectedSegment(-1);
        for (at, chip) in (0..).zip(self.chips()) {
            let shown = chip.ivars().shown.borrow();
            if let Some(label) = &shown.label {
                self.setLabel_forSegment(label, at);
            }
            self.setEnabled_forSegment(shown.enabled, at);
            if shown.on {
                self.setSelected_forSegment(true, at);
            }
        }
        self.spread();
        self.invalidateIntrinsicContentSize();
    }

    /// Whether the segments are equal parts of the width of the control.
    pub(super) fn shares_line(&self) -> bool {
        self.ivars().shares.get()
    }

    /// Takes from the core whether the segments are equal parts of the width of the control.
    pub(super) fn share_line(&self, shares: bool) {
        if self.ivars().shares.replace(shares) != shares {
            self.spread();
            self.invalidateIntrinsicContentSize();
        }
    }

    /// The width every segment needs by itself: its letter in bold, so choosing it moves nothing,
    /// the padding of a chip on both sides, and never under the least of its node.
    fn own_widths(&self) -> Vec<f64> {
        self.chips()
            .map(|chip| {
                let shown = chip.ivars().shown.borrow();
                self.fitting(shown.label.as_deref()).max(shown.least)
            })
            .collect()
    }

    /// Gives every segment its own width, or its part of the line where they share it.
    fn spread(&self) {
        let own = self.own_widths();
        let room = self.frame().size.width;
        let widths = if self.shares_line() && room > 0.0 {
            // The casts saturate at the ends of `i32`.
            let own: Vec<i32> = own.iter().map(|width| width.ceil() as i32).collect();
            segment_widths(&own, room.floor() as i32, 0)
                .into_iter()
                .map(f64::from)
                .collect()
        } else {
            own
        };
        for (at, width) in (0..).zip(widths) {
            if self.widthForSegment(at) != width {
                self.setWidth_forSegment(width, at);
            }
        }
        objc2_app_kit::NSView::setNeedsDisplay(self, true);
    }

    /// The width every segment has now.
    fn widths(&self) -> Vec<f64> {
        (0..self.segmentCount())
            .map(|at| self.widthForSegment(at))
            .collect()
    }

    /// The line, the left edge and the width of segments of `widths` when the lines are `room` wide:
    /// a segment that does not fit the line goes to the next, and a segment is never cut.
    fn placement(widths: Vec<f64>, room: f64) -> Vec<(usize, f64, f64)> {
        let (mut line, mut left) = (0, 0.0);
        widths
            .into_iter()
            .map(|width| {
                if left > 0.0 && left + width > room {
                    line += 1;
                    left = 0.0;
                }
                left += width;
                (line, left - width, width)
            })
            .collect()
    }

    /// The cell of every segment in a control of `size`, the first line at the top.
    fn cells(&self, size: CGSize) -> Vec<CGRect> {
        let placed = Self::placement(self.widths(), size.width);
        let lines = placed.last().map_or(1, |(line, ..)| line + 1) as f64;
        let row = size.height / lines;
        let origin = self.bounds().origin;
        placed
            .into_iter()
            .map(|(line, left, width)| {
                let line = if self.isFlipped() {
                    line as f64
                } else {
                    lines - 1.0 - line as f64
                };
                CGRect::new(
                    CGPoint::new(origin.x + left, origin.y + line * row),
                    CGSize::new(width, row),
                )
            })
            .collect()
    }

    fn fitting(&self, label: Option<&NSString>) -> f64 {
        label.map_or(0.0, |label| {
            // SAFETY: the attributes hold the types AppKit documents for its keys.
            unsafe {
                label.sizeWithAttributes(Some(&attributes(&bold(self), &NSColor::labelColor())))
            }
            .width
            .ceil()
        }) + 2.0 * self.ivars().look.padding
    }

    fn paint(&self) {
        let look = &self.ivars().look;
        let bounds = self.bounds();
        let tray = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            bounds,
            look.radius,
            look.radius,
        );
        look.tray.setFill();
        tray.fill();
        for (at, cell) in (0..).zip(self.cells(bounds.size)) {
            let width = cell.size.width;
            let chosen = self.isSelectedForSegment(at);
            if chosen {
                let pill = |inset: f64| {
                    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                        CGRect::new(
                            CGPoint::new(cell.origin.x + inset, cell.origin.y + inset),
                            CGSize::new(width - 2.0 * inset, cell.size.height - 2.0 * inset),
                        ),
                        look.radius - inset,
                        look.radius - inset,
                    )
                };
                look.pill.setFill();
                let path = pill(2.0);
                path.fill();
                if let Some(outline) = &look.outline {
                    let line = tessera_ui::toolkit::design_values::DesignValues::LEVEL_OUTLINE_PX;
                    let path = pill(2.0 + line / 2.0);
                    outline.setStroke();
                    path.setLineWidth(line);
                    path.stroke();
                } else {
                    NSColor::separatorColor().setStroke();
                    path.setLineWidth(0.5);
                    path.stroke();
                }
            }
            let Some(label) = self.labelForSegment(at) else {
                continue;
            };
            let font = if chosen { bold(self) } else { regular(self) };
            let ink = if self.isEnabledForSegment(at) {
                if chosen {
                    look.selected_ink
                        .clone()
                        .unwrap_or_else(NSColor::labelColor)
                } else {
                    NSColor::labelColor()
                }
            } else {
                NSColor::disabledControlTextColor()
            };
            let attributes = attributes(&font, &ink);
            // SAFETY: the attributes hold the types AppKit documents for its keys; called on the
            // main thread inside `drawRect:`.
            unsafe {
                let extent = label.sizeWithAttributes(Some(&attributes));
                label.drawAtPoint_withAttributes(
                    CGPoint::new(
                        cell.origin.x + (width - extent.width) / 2.0,
                        cell.origin.y + (cell.size.height - extent.height) / 2.0,
                    ),
                    Some(&attributes),
                );
            }
        }
    }
}

fn regular(control: &Segments) -> Retained<NSFont> {
    NSFont::systemFontOfSize(
        control
            .font()
            .map_or(NSFont::smallSystemFontSize(), |font| font.pointSize()),
    )
}

fn bold(control: &Segments) -> Retained<NSFont> {
    NSFont::boldSystemFontOfSize(
        control
            .font()
            .map_or(NSFont::smallSystemFontSize(), |font| font.pointSize()),
    )
}

fn attributes(font: &NSFont, ink: &NSColor) -> Retained<NSDictionary<NSString, AnyObject>> {
    // SAFETY: the keys are AppKit constants and the values the types they name.
    unsafe {
        NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[
                AsRef::<AnyObject>::as_ref(font),
                AsRef::<AnyObject>::as_ref(ink),
            ],
        )
    }
}

/// What a chip's node says of its segment: the projection the control draws.
#[derive(Default)]
struct Shown {
    /// `None` until the chip's node has been applied.
    label: Option<Retained<NSString>>,
    on: bool,
    enabled: bool,
    /// The least width the core gives the segment.
    least: f64,
}

pub(super) struct SegmentIvars {
    owner: Weak<Segments>,
    shown: RefCell<Shown>,
}

define_class!(
    // SAFETY: `NSButton` is subclassed on the main thread; the ivar is a weak reference that
    // `Drop` only releases. Each override calls the superclass first.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraSegment"]
    #[ivars = SegmentIvars]
    pub(super) struct Segment;

    impl Segment {
        /// Added to the stack, moved in it or removed: the segments follow.
        #[unsafe(method(viewDidMoveToSuperview))]
        fn moved(&self) {
            // SAFETY: as above.
            let _: () = unsafe { msg_send![super(self), viewDidMoveToSuperview] };
            self.changed();
        }
    }
);

impl Segment {
    fn new(mtm: MainThreadMarker, owner: &Retained<Segments>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(SegmentIvars {
            owner: Weak::from_retained(owner),
            shown: RefCell::new(Shown::default()),
        });
        // SAFETY: `this` is a freshly allocated `NSButton` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        this.setButtonType(NSButtonType::PushOnPushOff);
        this
    }

    /// Takes the letter, the selection and the enabled state of the chip's node, and shows
    /// them in the control.
    pub(super) fn show(&self, label: &str, on: bool, enabled: bool, least: f64) {
        *self.ivars().shown.borrow_mut() = Shown {
            label: Some(NSString::from_str(label)),
            on,
            enabled,
            least,
        };
        self.changed();
    }

    fn changed(&self) {
        if let Some(owner) = self.ivars().owner.load() {
            owner.sync();
        }
    }
}

impl AppKitFactory {
    /// The group of chips the core declares segmented: the control, whose stack takes the
    /// chips.
    pub(super) fn realize_segments(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let segments = Segments::new(
            self.mtm,
            &node.drawn,
            node.look == tessera_ui::toolkit::component::Look::Levels,
        );
        let store = segments.ivars().store.clone();
        let built = Built::view(Retained::into_super(segments)).with_slot(Slot::Stack(store));
        self.peer(node, NodeKind::Group, built)
    }

    /// A chip of a segmented group: its segment. `None` when the group above is not one.
    pub(super) fn realize_segment(&mut self, node: &ResolvedNode) -> Option<AppKitPeer> {
        let owner = self
            .scene
            .borrow()
            .views
            .get(node.parent.as_ref()?)?
            .clone()
            .downcast::<Segments>()
            .ok()?;
        let chip = Segment::new(self.mtm, &owner);
        Some(self.reporting(node, NodeKind::Chip, Retained::into_super(chip)))
    }
}

/// The track, selection, selected text and outline used by the native segment painter.
#[doc(hidden)]
pub fn segment_colors(peer: &super::PeerRecord) -> Option<[Retained<NSColor>; 4]> {
    let control = peer.object.as_deref()?.downcast_ref::<Segments>()?;
    let look = &control.ivars().look;
    Some([
        look.tray.clone(),
        look.pill.clone(),
        look.selected_ink.clone()?,
        look.outline.clone()?,
    ])
}
