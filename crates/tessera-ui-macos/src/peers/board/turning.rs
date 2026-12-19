// SPDX-License-Identifier: GPL-3.0-or-later
//! TurningStack: the row that turns vertical when its room is under what its parts ask for, and places its title in the columns its node declares.

use objc2::AnyThread;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSDragOperation, NSDraggingContext, NSDraggingDestination, NSDraggingInfo, NSDraggingItem,
    NSDraggingSession, NSDraggingSource, NSImage, NSPasteboardItem,
};
use objc2_foundation::{NSArray, NSObjectProtocol, NSString};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::names::Color;

use super::super::helpers::system_color;
use super::*;
use crate::peers::helpers::child;

/// The private pasteboard type a dragged row carries: only a row of this window takes it.
pub(in crate::peers) const DRAGGED_ROW: &str = "app.tesseratiling.row";

/// What a row that turns by its width keeps: whether the node declares that it does, and the
/// width under which it goes vertical (the core's `stack_width`: the width at which the title, the
/// knob and the box of its number fit on one line; `0` while no number has said it). It also keeps
/// the columns the node declares, its title and the width of the title column. A row the reader
/// picks also keeps what a press on it reports.
pub(in crate::peers) struct TurnIvars {
    pub(in crate::peers) turns: Cell<bool>,
    /// Whether the node wraps its parts on lines in the compact form (`Compact::Wrap`): they
    /// share one line while they fit, and stand one under the other when they do not.
    pub(in crate::peers) lines: Cell<bool>,
    pub(in crate::peers) least: Cell<f64>,
    /// The layout the node declares, which the core reads for the form of the row.
    pub(in crate::peers) layout: Cell<LayoutSpec>,
    /// The axis the node's flow runs along, as the core resolves it.
    pub(in crate::peers) axis: Cell<Axis>,
    /// Whether the node has a text of its own, which holds its place in the line even when the
    /// text is empty (the core's titled row).
    pub(in crate::peers) titled: Cell<bool>,
    /// Whether the row's description stands right after its title (the core's `describes_row`).
    pub(in crate::peers) described: Cell<bool>,
    pub(in crate::peers) title: Retained<NSTextField>,
    /// The parts that span the whole line in the compact form.
    pub(in crate::peers) spans: RefCell<Vec<Retained<NSView>>>,
    pub(in crate::peers) column: Retained<NSLayoutConstraint>,
    pub(in crate::peers) press: RefCell<Option<CardPress>>,
    /// What the row is filled with while the core says it is selected.
    pub(in crate::peers) fill: Cell<Option<Tint>>,
    /// Whether the reader can drag the row onto another row of its list.
    pub(in crate::peers) drags: Cell<bool>,
    /// The edge of the row a dragged row would land at while it hovers: `Some(true)` after the
    /// row, `Some(false)` before it.
    pub(in crate::peers) drop_after: Cell<Option<bool>>,
}

define_class!(
    // SAFETY: `NSStackView` is subclassed on the main thread; the ivars are plain numbers, the
    // title and its width constraint, released with the view on the main thread, and the press,
    // a node id and the sink of events, with no `Drop` that reaches AppKit.
    #[unsafe(super(NSStackView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraTurningStack"]
    #[ivars = TurnIvars]
    pub(in crate::peers) struct TurningStack;

    impl TurningStack {
        // SAFETY: the signature below is that of `NSView`.
        #[unsafe(method(layout))]
        fn layout(&self) {
            let ivars = self.ivars();
            if ivars.turns.get() && ivars.least.get() > 0.0 {
                let (orientation, alignment) = if self.form() == RowForm::Stacked {
                    (
                        NSUserInterfaceLayoutOrientation::Vertical,
                        NSLayoutAttribute::Leading,
                    )
                } else {
                    (
                        NSUserInterfaceLayoutOrientation::Horizontal,
                        NSLayoutAttribute::CenterY,
                    )
                };
                if self.orientation() != orientation {
                    self.setOrientation(orientation);
                    self.setAlignment(alignment);
                }
            }
            if ivars.lines.get() {
                // shortcut: AppKit has no wrapping stack; two lines at most, the parts all on
                // one or all on their own. Upgrade when a row wraps three parts unevenly.
                let (orientation, alignment) = if self.parts_fit() {
                    (
                        NSUserInterfaceLayoutOrientation::Horizontal,
                        NSLayoutAttribute::CenterY,
                    )
                } else {
                    (
                        NSUserInterfaceLayoutOrientation::Vertical,
                        NSLayoutAttribute::Leading,
                    )
                };
                if self.orientation() != orientation {
                    self.setOrientation(orientation);
                    self.setAlignment(alignment);
                }
            }
            self.fit_title();
            // SAFETY: forwarding to `NSStackView` keeps its own layout.
            unsafe {
                let _: () = msg_send![super(self), layout];
            }
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, dirty: CGRect) {
            if let Some(tint) = self.ivars().fill.get() {
                // Drawn here, not kept as a colour: the tint follows the appearance of the draw.
                super::super::helpers::tinted(tint).setFill();
                NSRectFill(self.bounds());
            }
            // SAFETY: forwarding to `NSStackView` keeps what it draws.
            unsafe {
                let _: () = msg_send![super(self), drawRect: dirty];
            }
            if let Some(after) = self.ivars().drop_after.get() {
                let bounds = self.bounds();
                let line = f64::from(AppKitTable.metric(Measure::DropLine));
                // The bottom edge is at the origin unless the view is flipped.
                let y = if after != self.isFlipped() {
                    0.0
                } else {
                    bounds.size.height - line
                };
                system_color(Color::Accent).setFill();
                NSRectFill(CGRect::new(
                    CGPoint::new(0.0, y),
                    CGSize::new(bounds.size.width, line),
                ));
            }
        }

        // A row the reader can drag leaves with the pointer.
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if self.ivars().drags.get() {
                self.begin_drag(event);
                return;
            }
            // SAFETY: a row nobody drags passes the drag on, as `NSStackView` does.
            unsafe {
                let _: () = msg_send![super(self), mouseDragged: event];
            }
        }

        /// A press on a row the reader picks: a press on its node.
        #[unsafe(method(performClick:))]
        fn perform_click(&self, _sender: Option<&AnyObject>) {
            self.press();
        }

        // A click on the row is a press on it; the controls inside keep theirs.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            // The row takes the focus, so the keys that act on it (Space, Alt and an arrow) reach it.
            if self.ivars().press.borrow().is_some()
                && let Some(window) = self.window()
            {
                window.makeFirstResponder(Some(self));
            }
            if !self.press() {
                // SAFETY: a row nobody picks passes the click on, as `NSStackView` does.
                unsafe {
                    let _: () = msg_send![super(self), mouseDown: event];
                }
            }
        }

        #[unsafe(method(accessibilityPerformPress))]
        fn accessibility_perform_press(&self) -> Bool {
            Bool::new(self.press())
        }

        // Only a row the reader picks offers the press to Accessibility.
        #[unsafe(method(isAccessibilitySelectorAllowed:))]
        fn is_accessibility_selector_allowed(&self, selector: Sel) -> Bool {
            if selector == sel!(accessibilityPerformPress) {
                return Bool::new(self.ivars().press.borrow().is_some());
            }
            // SAFETY: forwarding to `NSStackView` keeps its answer for every other selector.
            unsafe { msg_send![super(self), isAccessibilitySelectorAllowed: selector] }
        }

        // Only a row the reader picks says it answers a click, so a card under it passes the
        // click to the row and keeps the click on any other row.
        #[unsafe(method(respondsToSelector:))]
        fn responds_to_selector(&self, selector: Sel) -> Bool {
            if selector == sel!(performClick:) {
                return Bool::new(self.ivars().press.borrow().is_some());
            }
            // SAFETY: forwarding to `NSStackView` keeps its answer for every other selector.
            unsafe { msg_send![super(self), respondsToSelector: selector] }
        }

        // A row the reader picks takes the keyboard focus: Space and Return press it.
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> Bool {
            Bool::new(self.ivars().press.borrow().is_some())
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            // Alt and an arrow ask to move the row in its list.
            if let Some(arrow) = crate::preferences::widgets::reorder_arrow(
                event.keyCode(),
                event.modifierFlags(),
            ) && let Some(press) = self.ivars().press.borrow().clone()
            {
                (press.events)(UiEvent::Reorder {
                    node: press.id,
                    arrow,
                });
                return;
            }
            // Space (49) and Return (36); any other key goes on.
            if matches!(event.keyCode(), 49 | 36) && self.press() {
                return;
            }
            // SAFETY: forwarding the event to `NSStackView` keeps its own handling.
            unsafe {
                let _: () = msg_send![super(self), keyDown: event];
            }
        }

        // The ring of the keyboard focus runs around the whole row.
        #[unsafe(method(drawFocusRingMask))]
        fn draw_focus_ring_mask(&self) {
            NSBezierPath::fillRect(self.bounds());
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn focus_ring_mask_bounds(&self) -> CGRect {
            self.bounds()
        }
    }

    unsafe impl NSObjectProtocol for TurningStack {}

    unsafe impl NSDraggingSource for TurningStack {
        // A row moves inside the window and nowhere else.
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn source_operation_mask(
            &self,
            _session: &NSDraggingSession,
            context: NSDraggingContext,
        ) -> NSDragOperation {
            if context == NSDraggingContext::WithinApplication {
                NSDragOperation::Move
            } else {
                NSDragOperation::None
            }
        }
    }

    unsafe impl NSDraggingDestination for TurningStack {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.hover(info)
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.hover(info)
        }

        // The pointer left the row, Escape ended the drag, or the row was dropped elsewhere.
        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, _info: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            self.show_drop(None);
        }

        #[unsafe(method(draggingEnded:))]
        fn dragging_ended(&self, _info: &ProtocolObject<dyn NSDraggingInfo>) {
            self.show_drop(None);
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> Bool {
            self.show_drop(None);
            let Some(node) = self.dragged(info).and_then(|source| source.node()) else {
                return Bool::NO;
            };
            // The sink builds the tree again, so the press is read out before it runs.
            let press = self.ivars().press.borrow().clone();
            let Some(press) = press else {
                return Bool::NO;
            };
            (press.events)(UiEvent::Drop {
                node,
                onto: press.id,
            });
            Bool::YES
        }
    }
);

impl TurningStack {
    /// A vertical stack led by `title`, that keeps the orientation its node declares until its
    /// width says the row has to turn.
    pub(in crate::peers) fn new(mtm: MainThreadMarker, title: &NSTextField) -> Retained<Self> {
        let column = title.widthAnchor().constraintEqualToConstant(0.0);
        // The title column gives way to no wish of the text or of the parts.
        column.setPriority(NSLayoutPriorityRequired - 1.0);
        let this = Self::alloc(mtm).set_ivars(TurnIvars {
            turns: Cell::new(false),
            lines: Cell::new(false),
            least: Cell::new(0.0),
            layout: Cell::new(LayoutSpec::of(NodeKind::ListRow)),
            axis: Cell::new(Axis::Vertical),
            titled: Cell::new(false),
            described: Cell::new(false),
            title: title.retain(),
            spans: RefCell::new(Vec::new()),
            column,
            press: RefCell::new(None),
            fill: Cell::new(None),
            drags: Cell::new(false),
            drop_after: Cell::new(None),
        });
        // SAFETY: `this` is a freshly allocated subclass of `NSStackView`.
        let stack: Retained<Self> = unsafe { msg_send![super(this), init] };
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setAlignment(NSLayoutAttribute::Leading);
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        stack
    }

    /// Fills the row with `fill`, or leaves it bare: the rows of a list the reader picks from
    /// show the one chosen so.
    pub(in crate::peers) fn set_fill(&self, fill: Option<Tint>) {
        if self.ivars().fill.replace(fill) != fill {
            self.setNeedsDisplay(true);
        }
    }

    /// Whether the parts of the row fit one line of the room of the row, as the core breaks it
    /// (`flow_lines`): a part that spans the compact line takes the whole room, so it stands
    /// on a line of its own.
    pub(in crate::peers) fn parts_fit(&self) -> bool {
        let shown: Vec<_> = self
            .arrangedSubviews()
            .iter()
            .filter(|view| !view.isHidden())
            .collect();
        let insets = self.edgeInsets();
        let room = (self.frame().size.width - insets.left - insets.right).max(0.0);
        let spans = self.ivars().spans.borrow();
        let widths: Vec<u32> = shown
            .iter()
            .map(|view| {
                let width = if spans.contains(view) {
                    room
                } else {
                    view.fittingSize().width
                };
                width.ceil() as u32
            })
            .collect();
        let gap = self.spacing().round() as u32;
        flow_lines(&widths, room.floor() as u32, |_| gap, |_| false).len() <= 1
    }

    /// Keeps whether the node of `part` spans the compact line, so the row breaks before it.
    pub(in crate::peers) fn declare_span(&self, part: &NSView, node: &ResolvedNode) {
        let mut spans = self.ivars().spans.borrow_mut();
        spans.retain(|view| **view != *part);
        if child(node).own_line {
            spans.push(part.retain());
        }
        drop(spans);
        self.setNeedsLayout(true);
    }

    /// How the core says this row places its title and parts at the width it has now.
    pub(in crate::peers) fn form(&self) -> RowForm {
        let ivars = self.ivars();
        let least = ivars.least.get();
        let stack_under = (ivars.turns.get() && least > 0.0).then_some(least.round() as u32);
        // The width is that of the row, floored: a row 69.6 wide is under 70.
        row_form(
            ivars.axis.get(),
            &ivars.layout.get(),
            stack_under,
            self.frame().size.width.floor() as u32,
        )
    }

    /// Places the title as the core does. On one line, a row with columns leads with a title
    /// column as wide as `Columns::title_width` says for the room inside its insets, and the gap
    /// of the row after it; a row with no title keeps the column empty. Any other row, and a
    /// row that stacks, has no title column; a stacked row keeps the stacked gap after the title. A title that stands in
    /// the column of a description is placed by that column.
    pub(in crate::peers) fn fit_title(&self) {
        let ivars = self.ivars();
        let title: &NSView = &ivars.title;
        let views = self.arrangedSubviews();
        if !views.containsObject(title) {
            return;
        }
        let form = self.form();
        let columns = match form {
            RowForm::Columns(columns) => Some(columns),
            _ => None,
        };
        let trailing = form == RowForm::Trailing;
        let (distribution, hugging) = if trailing {
            (
                NSStackViewDistribution::Fill,
                NSLayoutPriorityDefaultLow - 1.0,
            )
        } else {
            (
                NSStackViewDistribution::GravityAreas,
                NSLayoutPriorityDefaultLow + 1.0,
            )
        };
        if self.distribution() != distribution {
            self.setDistribution(distribution);
        }
        if title.contentHuggingPriorityForOrientation(NSLayoutConstraintOrientation::Horizontal)
            != hugging
        {
            title.setContentHuggingPriority_forOrientation(
                hugging,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        // A column row reserves its title space even when there is no title.
        // An empty title stays out of the accessibility tree (decided from node at creation; no
        // control readback on layout updates).
        let keeps = columns.is_some() || (trailing && ivars.titled.get());
        if keeps && title.isHidden() {
            title.setHidden(false);
        }
        if self.detachesHiddenViews() != columns.is_none() {
            self.setDetachesHiddenViews(columns.is_none());
        }
        let after = match columns {
            Some(columns) => {
                let insets = self.edgeInsets();
                // The casts saturate at the ends of `u32`.
                let room = (self.frame().size.width - insets.left - insets.right).round() as u32;
                let gap = self.spacing();
                let parts = views
                    .iter()
                    .filter(|view| !view.isHidden() && **view != *title)
                    .count();
                let width = f64::from(columns.title_width(
                    room,
                    u32::try_from(parts).unwrap_or(u32::MAX),
                    gap.round() as u32,
                ));
                if ivars.column.constant() != width {
                    ivars.column.setConstant(width);
                }
                gap
            }
            None if trailing => self.spacing(),
            // The title gap the row declares stands after its title; a description first stands
            // the row-description gap under it, else the stacked form's gap
            // (`Solver::title_band`).
            None if form == RowForm::Stacked => {
                let ivars = self.ivars();
                let gap = match ivars.layout.get().title_gap {
                    Some(gap) => gap,
                    None if ivars.described.get() => Spacing::RowDescription,
                    None => Spacing::Stacked,
                };
                f64::from(AppKitTable.spacing(gap))
            }
            None => 0.0,
        };
        if ivars.column.isActive() != columns.is_some() {
            ivars.column.setActive(columns.is_some());
        }
        if self.customSpacingAfterView(title) != after {
            self.setCustomSpacing_afterView(after, title);
        }
    }

    /// Has a click and an Accessibility press on the row report a press on `node` to `events`.
    pub(in crate::peers) fn report_press(&self, node: &ResolvedNode, events: &EventSink) {
        self.ivars().press.replace(Some(CardPress {
            events: Rc::clone(events),
            id: node.id.clone(),
        }));
    }

    /// Reports a press on the row's node; answers whether the row takes a press.
    pub(in crate::peers) fn press(&self) -> bool {
        // The sink builds the tree again, so the press is read out before it runs.
        let press = self.ivars().press.borrow().clone();
        press
            .inspect(|press| {
                (press.events)(UiEvent::Control {
                    node: press.id.clone(),
                    input: Edit::Press,
                });
            })
            .is_some()
    }

    /// Lets the reader drag the row onto another row of its list, and take such a row.
    pub(in crate::peers) fn allow_drag(&self) {
        self.ivars().drags.set(true);
        self.registerForDraggedTypes(&NSArray::from_retained_slice(&[NSString::from_str(
            DRAGGED_ROW,
        )]));
    }

    /// The node of the row, once the row reports a press on it.
    fn node(&self) -> Option<NodeId> {
        self.ivars()
            .press
            .borrow()
            .as_ref()
            .map(|press| press.id.clone())
    }

    /// Starts a drag of the row: an image of the row follows the pointer.
    fn begin_drag(&self, event: &NSEvent) {
        let item = NSPasteboardItem::new();
        item.setString_forType(&NSString::new(), &NSString::from_str(DRAGGED_ROW));
        let dragged = NSDraggingItem::initWithPasteboardWriter(
            NSDraggingItem::alloc(),
            ProtocolObject::from_ref(&*item),
        );
        let bounds = self.bounds();
        let image = self
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .map(|bitmap| {
                self.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
                let image = NSImage::initWithSize(NSImage::alloc(), bounds.size);
                image.addRepresentation(&bitmap);
                image
            });
        // SAFETY: the contents of a dragging frame are an `NSImage`, or nothing.
        unsafe {
            dragged.setDraggingFrame_contents(bounds, image.as_deref().map(AsRef::as_ref));
        }
        self.beginDraggingSessionWithItems_event_source(
            &NSArray::from_retained_slice(&[dragged]),
            event,
            ProtocolObject::from_ref(self),
        );
    }

    /// The row of the same list that `info` drags, if it is not this row.
    fn dragged(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> Option<Retained<TurningStack>> {
        let source = info.draggingSource()?.downcast::<TurningStack>().ok()?;
        // SAFETY: both rows are views of this window, read on the main thread.
        let same_list = unsafe { source.superview() == self.superview() };
        (source.ivars().drags.get() && !std::ptr::eq(&*source, self) && same_list).then_some(source)
    }

    /// Shows where the row `info` drags would land, and answers whether the row takes it.
    fn hover(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
        let Some(source) = self.dragged(info) else {
            self.show_drop(None);
            return NSDragOperation::None;
        };
        // A row dragged down lands after this one, a row dragged up before it.
        let middle = |view: &NSView| {
            let frame = view.convertRect_toView(view.bounds(), None);
            frame.origin.y + frame.size.height / 2.0
        };
        // Window coordinates grow upwards.
        self.show_drop(Some(middle(&source) > middle(self)));
        NSDragOperation::Move
    }

    /// Draws the line where a dragged row would land, or clears it.
    fn show_drop(&self, after: Option<bool>) {
        if self.ivars().drop_after.replace(after) != after {
            self.setNeedsDisplay(true);
        }
    }
}
