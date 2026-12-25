// SPDX-License-Identifier: GPL-3.0-or-later
//! The wrapping containers: the flow board of area cards and the stack that turns with the width.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBezierPath, NSEvent, NSLayoutAttribute, NSLayoutConstraint, NSLayoutConstraintOrientation,
    NSLayoutPriorityDefaultLow, NSLayoutPriorityRequired, NSRectFill, NSStackView,
    NSStackViewDistribution, NSTextField, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::areas::board_layout;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::layout::{
    Align, Axis, ContainerHint, FlowCard, FlowCards, GiveWay, Inset, LayoutSpec, RowForm, Size,
    SizeRule, Span, TranslationTable, Viewport, child_form, flow_lines, row_form,
};

use super::factory::AppKitFactory;
use super::native::{Built, Slot};
use super::peer::AppKitPeer;
use crate::peers::helpers::{child, container};
use crate::preferences::widgets::CardPress;
use tessera_ui::toolkit::names::{Measure, Spacing, Tint};
use tessera_ui_tables::macos::AppKitTable;

mod chord;
mod turning;
use chord::board_frames;
pub(in crate::peers) use turning::*;

/// What a wrapping flow of cards lays its cards out with: the container the node declares and the
/// drawn values the core reads for it, the rule its cards declare for their width, the margin
/// around each card, and the width of its widest line and the height its last layout needed.
pub(super) struct BoardIvars {
    hint: Cell<ContainerHint>,
    drawn: RefCell<Rc<DrawnValues>>,
    size: Cell<SizeRule>,
    /// What each card declares for its width, as its node says it; a card with no entry takes
    /// the rule of the board.
    declared: RefCell<Vec<(Retained<NSView>, FlowCard)>>,
    /// The cards that span the whole line in the compact form.
    spans: RefCell<Vec<Retained<NSView>>>,
    grid: Cell<Option<(Measure, u32)>>,
    width: Cell<f64>,
    /// Whether the board asks for the width of its cards on one line: its node is as wide as
    /// what it holds, or it is the trailing part of a wide line.
    asks_line: Cell<bool>,
    pub(super) height: Cell<f64>,
    pub(super) margin: Cell<f64>,
}

define_class!(
    // SAFETY: `NSView` is subclassed on the main thread; the ivars are plain numbers with no
    // `Drop` that reaches AppKit.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    /// The Objective-C class name is part of the surface the conformance tests find the
    /// view by; renaming it needs the tests changed with it.
    #[name = "TesseraWrapBoard"]
    #[ivars = BoardIvars]
    pub(super) struct WrapBoard;

    impl WrapBoard {
        // SAFETY: the signatures below are those of `NSView`.
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(layout))]
        fn layout(&self) {
            let line = self.line_width();
            let (width, height) = self.arrange();
            self.ivars().width.set(width);
            // A card with a shorter text answers for its new width only once it is placed.
            if (self.ivars().height.replace(height) - height).abs() > 0.5
                || (self.line_width() - line).abs() > 0.5
            {
                self.invalidateIntrinsicContentSize();
            }
            // SAFETY: forwarding to `NSView` keeps its own layout.
            unsafe {
                let _: () = msg_send![super(self), layout];
            }
        }

        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> CGSize {
            // The board takes the width it is given and reports the height its cards need. A
            // board that flows its cards along a line, in a row that gives it no width, wants
            // the width of its cards on one line, so the row does not squeeze it to nothing;
            // the width it is given wins, and the cards then wrap.
            CGSize::new(self.line_width(), self.ivars().height.get())
        }

        // A card that leaves takes its room along: the board asks for less, as `put` asks for more.
        #[unsafe(method(willRemoveSubview:))]
        fn will_remove_subview(&self, card: &NSView) {
            // SAFETY: forwarding to `NSView` keeps its own bookkeeping.
            unsafe {
                let _: () = msg_send![super(self), willRemoveSubview: card];
            }
            self.setNeedsLayout(true);
            self.invalidateIntrinsicContentSize();
        }
    }
);

/// What a card needs at the width it has now: an `NSBox` reports nothing of its own, so the
/// content it holds is asked as well. A hidden view takes no room, and a board in the card needs
/// its widest line. The size is that of the card's alignment rect, the one a stack lines up (a
/// label draws past it), as the core measures a node.
fn card_fit(card: &NSView) -> CGSize {
    let own = card.fittingSize();
    let fit = card
        .subviews()
        .iter()
        .filter(|inner| !inner.isHidden())
        .map(|inner| match inner.downcast_ref::<WrapBoard>() {
            Some(board) => CGSize::new(board.ivars().width.get(), inner.fittingSize().height),
            None => inner.fittingSize(),
        })
        .fold(own, |fit, inner| {
            CGSize::new(fit.width.max(inner.width), fit.height.max(inner.height))
        });
    card.alignmentRectForFrame(CGRect::new(CGPoint::ZERO, fit))
        .size
}

/// Lays `card` out `width` wide, so what it holds (a text that wraps, a board) answers for that
/// width when it is measured.
fn lay_out_at(card: &NSView, width: f64) {
    card.setFrameSize(CGSize::new(width, card.frame().size.height));
    // A text the board places by its frame never learns its width from a layout, so it is told.
    if let Some(text) = card.downcast_ref::<NSTextField>() {
        text.setPreferredMaxLayoutWidth(card.alignmentRectForFrame(card.frame()).size.width);
    }
    card.layoutSubtreeIfNeeded();
}

/// Measure the glyphs AppKit lays out on the final line, with the field's
/// font and paragraph style. The board already works in alignment rectangles.
fn last_line(view: &NSView, width: u32) -> Option<Size> {
    use objc2::AnyThread;
    use objc2_app_kit::{NSLayoutManager, NSTextContainer, NSTextStorage};
    let field = view.downcast_ref::<NSTextField>()?;
    let storage = NSTextStorage::new();
    storage.setAttributedString(&field.attributedStringValue());
    let manager = NSLayoutManager::new();
    let container = NSTextContainer::initWithSize(
        NSTextContainer::alloc(),
        CGSize::new(f64::from(width), f64::from(u32::MAX)),
    );
    container.setLineFragmentPadding(0.0);
    manager.addTextContainer(&container);
    storage.addLayoutManager(&manager);
    let range = manager.glyphRangeForTextContainer(&container);
    let glyph = range.location + range.length.checked_sub(1)?;
    // SAFETY: the glyph belongs to this manager's laid-out range. No range output is needed.
    let line = unsafe {
        manager.lineFragmentUsedRectForGlyphAtIndex_effectiveRange(glyph, std::ptr::null_mut())
    };
    Some(Size {
        width: line.size.width.ceil() as u32,
        height: line.size.height.ceil() as u32,
    })
}

/// The container the library gives the node, when it has one.
pub(super) fn hint_of(node: &ResolvedNode) -> Option<ContainerHint> {
    match node.position {
        Position::Container(hint) => Some(hint),
        Position::Frame(_) => None,
    }
}

/// Whether the children of the node go on lines: the flow that stacks has no lines.
pub(super) fn wraps(node: &ResolvedNode) -> bool {
    hint_of(node).is_some_and(|hint| hint.wrap)
}

/// The table the board lays its flow out with: the library's own, but for the least width of an
/// area card, which the core declares for the board (`board_layout`), and the least track of a
/// grid, which the core never makes narrower than the widest card on one line.
struct BoardTable {
    area_card: Option<u32>,
    grid_track: Option<(Measure, u32)>,
}

impl TranslationTable for BoardTable {
    fn spacing(&self, name: tessera_ui::toolkit::names::Spacing) -> u32 {
        AppKitTable.spacing(name)
    }

    fn control_size(&self, name: tessera_ui::toolkit::names::ControlSize) -> u32 {
        AppKitTable.control_size(name)
    }

    fn text(&self, name: tessera_ui::toolkit::names::Text) -> u32 {
        // The flow measures in whole points, as the core does; the lines a card draws keep
        // their fraction (`AppKitTable::text`).
        AppKitTable.text(name).ceil() as u32
    }

    fn metric(&self, name: Measure) -> u32 {
        match (name, self.area_card, self.grid_track) {
            (Measure::AreaCardMinWidth, Some(least), _) => least,
            (_, _, Some((track, widest))) if track == name => AppKitTable.metric(name).max(widest),
            _ => AppKitTable.metric(name),
        }
    }

    fn one_control(&self, look: tessera_ui::toolkit::component::Look) -> bool {
        AppKitTable.one_control(look)
    }

    fn rule_row_step(&self) -> u32 {
        AppKitTable.rule_row_step()
    }

    fn row_cards(&self) -> bool {
        AppKitTable.row_cards()
    }

    fn page_head_in_list(&self) -> bool {
        AppKitTable.page_head_in_list()
    }

    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        AppKitTable.shell_frame(role)
    }
}

impl WrapBoard {
    /// The width the cards need on one line, gaps and the declared start inset included; `-1`
    /// (no wish) for a board that does not flow along a line or has no cards.
    fn line_width(&self) -> f64 {
        let ivars = self.ivars();
        let hint = ivars.hint.get();
        if !ivars.asks_line.get()
            || hint.axis != Axis::Horizontal
            || !hint.wrap
            || ivars.size.get() != SizeRule::Intrinsic
        {
            return -1.0;
        }
        let cards: Vec<Retained<NSView>> = self
            .subviews()
            .iter()
            .filter(|card| !card.isHidden())
            .collect();
        if cards.is_empty() {
            return -1.0;
        }
        let gap = hint
            .gap
            .map_or(0.0, |name| f64::from(AppKitTable.spacing(name)));
        let lead = match hint.pad {
            Some(Inset::Start(name)) => f64::from(AppKitTable.spacing(name)),
            _ => 0.0,
        };
        let cards_width: f64 = cards.iter().map(|card| card_fit(card).width.ceil()).sum();
        let margin = ivars.margin.get();
        lead + cards_width + gap * (cards.len() - 1) as f64 + 2.0 * margin
    }
}

impl WrapBoard {
    /// Puts each card at the rect the core's flow gives it for the width of the board: the core
    /// breaks the lines, keeps the space, widens a card to its least width and stands it across
    /// its line; the board only tells it what a card needs, which is read from the card laid out
    /// at the room it is given, and sets the card there. A card is as tall as its content needs at
    /// its width: a text that wraps takes its lines. Answers the width of the widest line and
    /// the height the cards took, margins included.
    fn arrange(&self) -> (f64, f64) {
        let cards: Vec<Retained<NSView>> = self.subviews().iter().collect();
        let width = self.bounds().size.width;
        if cards.is_empty() || width <= 0.0 {
            return (0.0, 0.0);
        }
        let ivars = self.ivars();
        let margin = ivars.margin.get();
        let flow_cards: Vec<FlowCard> = {
            let mut declared = ivars.declared.borrow_mut();
            declared.retain(|(view, _)| cards.contains(view));
            cards
                .iter()
                .map(|card| {
                    declared.iter().find(|(view, _)| view == card).map_or(
                        FlowCard {
                            kind: NodeKind::Card,
                            layout: LayoutSpec {
                                size: ivars.size.get(),
                                ..LayoutSpec::of(NodeKind::Card)
                            },
                        },
                        |(_, declared)| *declared,
                    )
                })
                .collect()
        };
        // The core declares the least width of an area card.
        let table = BoardTable {
            area_card: flow_cards
                .iter()
                .any(|card| {
                    child_form(&card.layout, false).size
                        == SizeRule::AtLeast(Measure::AreaCardMinWidth)
                })
                .then(|| {
                    board_layout(
                        Viewport {
                            size: Size {
                                width: width as u32,
                                height: 0,
                            },
                            compact: false,
                        },
                        cards.len(),
                    )
                    .card_min_width
                }),
            // The core's track is never narrower than the widest card with its texts on one
            // line: the flow's cards hold no texts, so that width is read from the cards here.
            grid_track: ivars.grid.get().map(|(track, _)| {
                let widest = cards
                    .iter()
                    .filter(|card| !card.isHidden() && !ivars.spans.borrow().contains(*card))
                    .map(|card| {
                        let held = card.frame().size.width;
                        lay_out_at(card, f64::from(u16::MAX));
                        let fit = card_fit(card).width.ceil() as u32;
                        lay_out_at(card, held);
                        fit
                    })
                    .max()
                    .unwrap_or(0);
                (track, widest)
            }),
        };
        // What a card needs is read with the whole room to itself, as the core's flow measures a
        // child: a card measured at the width of an earlier layout would report that width and
        // never ask for more. A size the content needs is rounded up, so a text of a fractional
        // width is never cut; the room the board has is rounded down, so nothing reaches past it.
        let needs = |index: usize, room: u32| {
            let card = &cards[index];
            card.setTranslatesAutoresizingMaskIntoConstraints(true);
            let frame = card.frameForAlignmentRect(CGRect::new(
                CGPoint::ZERO,
                CGSize::new(f64::from(room), card.frame().size.height),
            ));
            // A bound, not a pin: a card that is narrower than the room (a button) reports its
            // own width, and a card with a text that wraps still wraps at the room.
            let measuring_width = card
                .widthAnchor()
                .constraintLessThanOrEqualToConstant(frame.size.width);
            measuring_width.setActive(true);
            lay_out_at(card, frame.size.width);
            let fit = card_fit(card);
            measuring_width.setActive(false);
            // The card's wish for width is the least its node declares: the popup and the
            // captions give way inside it, so the line count is the core's own count. Any other
            // child (a command) asks for its text.
            let least = match child_form(&flow_cards[index].layout, false).size {
                SizeRule::AtLeast(measure) if flow_cards[index].kind == NodeKind::Card => table
                    .metric(measure)
                    .saturating_sub(2 * margin.ceil() as u32),
                _ => u32::MAX,
            };
            if ivars.spans.borrow().contains(card) {
                return Size {
                    width: room,
                    height: fit.height.ceil() as u32,
                };
            }
            let width = (fit.width.ceil() as u32).min(least);
            // The card is placed at the width it asks for, and a text that wraps there is taller
            // than at the room: its height is read at that width.
            let height = if ivars.hint.get().align != Align::Stretch
                && f64::from(width) < frame.size.width
            {
                let at = card.frameForAlignmentRect(CGRect::new(
                    CGPoint::ZERO,
                    CGSize::new(f64::from(width), card.frame().size.height),
                ));
                lay_out_at(card, at.size.width);
                card_fit(card).height
            } else {
                fit.height
            };
            Size {
                width,
                height: height.ceil() as u32,
            }
        };
        let rects = board_frames(
            FlowCards {
                hint: ivars.hint.get(),
                cards: &flow_cards,
                margin: margin.ceil() as u32,
                grid: ivars.grid.get(),
            },
            &table,
            &ivars.drawn.borrow(),
            width as u32,
            needs,
            |index, width| last_line(&cards[index], width),
        );
        let (mut widest, mut tallest) = (0.0_f64, 0.0_f64);
        for (card, rect) in cards.iter().zip(rects) {
            // The margin of a card is outside its frame, on every side.
            let frame = card.frameForAlignmentRect(CGRect::new(
                CGPoint::new(f64::from(rect.x), f64::from(rect.y)),
                CGSize::new(f64::from(rect.width), f64::from(rect.height)),
            ));
            lay_out_at(card, frame.size.width);
            card.setFrame(frame);
            card.layoutSubtreeIfNeeded();
            widest = widest.max(f64::from(rect.x + rect.width) + margin);
            tallest = tallest.max(f64::from(rect.y + rect.height) + margin);
        }
        let bottom = match ivars.hint.get().pad {
            Some(Inset::Space(name)) => table.spacing(name),
            Some(Inset::Metric(name)) => table.metric(name),
            Some(Inset::Drawn { block, .. }) => block,
            Some(Inset::Start(_)) | None => 0,
        };
        (widest, tallest + f64::from(bottom))
    }

    /// A board of cards; the node says how they stand when the board follows it.
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(BoardIvars {
            // Until the node declares its container the cards wrap from the start.
            hint: Cell::new(ContainerHint {
                axis: Axis::Horizontal,
                align: Align::Start,
                gap: None,
                drawn_gap: None,
                pad: None,
                min_height: None,
                wrap: true,
                max_children_per_line: None,
                line_gap: None,
                shares: false,
                columns: None,
                trail: false,
                buttons: None,
                grid: None,
                title_gap: None,
                flush: false,
                pad_name: None,
            }),
            drawn: RefCell::new(Rc::new(DrawnValues::DEFAULT)),
            size: Cell::new(SizeRule::Intrinsic),
            declared: RefCell::new(Vec::new()),
            spans: RefCell::new(Vec::new()),
            grid: Cell::new(None),
            // The board takes the margin the core declares when a card is placed in it.
            margin: Cell::new(0.0),
            width: Cell::new(0.0),
            asks_line: Cell::new(false),
            height: Cell::new(0.0),
        });
        // SAFETY: `this` is a freshly allocated subclass of `NSView`.
        let board: Retained<Self> = unsafe { msg_send![super(this), init] };
        board.setTranslatesAutoresizingMaskIntoConstraints(false);
        // The height the cards need is a fact, not a wish: it outweighs the 750 with which a
        // stack holds its edges, so a row beside a shorter part (tabs) is as tall as the board.
        board.setContentCompressionResistancePriority_forOrientation(
            NSLayoutPriorityRequired - 1.0,
            NSLayoutConstraintOrientation::Vertical,
        );
        // The width of its cards on one line is a wish: over the 250 at which the words beside it
        // give way, under the 500 at which a window keeps its size, so it never widens a window.
        board.setContentCompressionResistancePriority_forOrientation(
            490.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        // Nor is it taller than its cards for the room of the row beside it: it keeps their
        // height over the 750 with which a row holds its children to its insets.
        board.setContentHuggingPriority_forOrientation(
            751.0,
            NSLayoutConstraintOrientation::Vertical,
        );
        board
    }

    /// Makes the board the trailing part of a wide line: it asks for the width of its cards on
    /// one line and holds it against the words beside it, which wrap instead.
    pub(super) fn keep_line(&self) {
        self.ask_line();
        self.setContentCompressionResistancePriority_forOrientation(
            NSLayoutPriorityRequired - 1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
    }

    fn ask_line(&self) {
        if !self.ivars().asks_line.replace(true) {
            self.invalidateIntrinsicContentSize();
        }
    }

    /// The rule the cards declare for their width, as the core gives it: the flow reads it.
    pub(super) fn at_least(&self, size: SizeRule) {
        if self.ivars().size.replace(size) != size {
            self.setNeedsLayout(true);
        }
    }

    /// Keeps what the node of `card` declares for its width, so the flow places it by that rule.
    pub(super) fn declare(&self, card: &NSView, node: &ResolvedNode) {
        // A card that spans the compact line takes a whole line (`flex: 1 0 100%`): `arrange`
        // asks it for the whole room.
        let mut spans = self.ivars().spans.borrow_mut();
        spans.retain(|view| **view != *card);
        if child(node).own_line {
            spans.push(card.retain());
        }
        drop(spans);
        let entry = FlowCard {
            kind: node.kind,
            layout: LayoutSpec {
                span_compact: if node.compact {
                    child_form(&node.layout, true).form_span
                } else {
                    Span::Content
                },
                ..node.layout
            },
        };
        let mut declared = self.ivars().declared.borrow_mut();
        match declared.iter_mut().find(|(view, _)| **view == *card) {
            Some((_, held)) => *held = entry,
            None => declared.push((card.retain(), entry)),
        }
        drop(declared);
        self.setNeedsLayout(true);
    }

    /// The margin of the drawn card, kept around each card of the board.
    pub(super) fn set_margin(&self, margin: f64) {
        if (self.ivars().margin.replace(margin) - margin).abs() > f64::EPSILON {
            self.setNeedsLayout(true);
        }
    }

    /// Puts `card` at `index` among the cards, so they stand in the order of the tree.
    pub(super) fn put(&self, card: &NSView, index: usize) {
        match self.subviews().iter().nth(index) {
            Some(next) => self.addSubview_positioned_relativeTo(
                card,
                objc2_app_kit::NSWindowOrderingMode::Below,
                Some(&next),
            ),
            None => self.addSubview(card),
        }
        self.setNeedsLayout(true);
        self.invalidateIntrinsicContentSize();
    }

    /// Takes the container `node` declares for its cards (axis, alignment, space, wrap) and the
    /// drawn values the core reads with it.
    pub(super) fn follow(&self, node: &ResolvedNode) {
        if let Some(hint) = hint_of(node) {
            self.ivars().hint.set(hint);
        }
        if node.layout.give_way == GiveWay::Early {
            self.setContentCompressionResistancePriority_forOrientation(
                AppKitTable.metric(Measure::RowTextCompressionResistance) as f32,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        // A board that fills its line takes the room it is given and asks for none.
        if child(node).size == SizeRule::Intrinsic {
            self.ask_line();
        }
        self.ivars().grid.set(container(node).grid);
        self.ivars().drawn.replace(Rc::clone(&node.drawn));
        self.setNeedsLayout(true);
    }
}

impl AppKitFactory {
    /// The board of the area cards. The cards are its children, so they are arranged as the
    /// node says; whatever the board tracks while a card is dragged stays in this peer and
    /// reaches the view model only as a neutral event.
    pub(super) fn realize_area_board(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let board = WrapBoard::new(self.mtm);
        board.follow(node);
        let built = Built::view(board.clone()).with_slot(Slot::Board(board));
        self.peer(node, NodeKind::AreaBoard, built)
    }
}

#[cfg(test)]
mod table_tests {
    use tessera_ui_test_support::test_support::assert_wrapper_forwards;

    use super::*;

    #[test]
    fn board_table_forwards_every_answer_but_its_declared_overrides() {
        let table = BoardTable {
            area_card: Some(1),
            grid_track: None,
        };
        assert_wrapper_forwards(&table, &AppKitTable, &["Measure::AreaCardMinWidth", "Text"]);
    }

    #[test]
    fn first_key_follows_the_last_line_at_430() {
        use tessera_ui::toolkit::{component::Look, layout::container_form};
        let drawn = DrawnValues::DEFAULT;
        let hint = container_form(
            &LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                wrap: true,
                gap: None,
                ..LayoutSpec::of(NodeKind::Group)
            },
            Look::Plain,
            true,
            &drawn,
        );
        let cards = [false, true].map(|inline_run| FlowCard {
            kind: NodeKind::Info,
            layout: LayoutSpec {
                inline_run,
                ..LayoutSpec::of(NodeKind::Info)
            },
        });
        let last = Size {
            width: 72,
            height: 18,
        };
        let frames = board_frames(
            FlowCards {
                hint,
                cards: &cards,
                margin: 0,
                grid: None,
            },
            &AppKitTable,
            &drawn,
            430 - 2 * 14,
            |index, _| {
                if index == 0 {
                    Size {
                        width: 370,
                        height: 36,
                    }
                } else {
                    Size {
                        width: 24,
                        height: 22,
                    }
                }
            },
            |index, _| (index == 0).then_some(last),
        );
        let (words, key) = (frames[0], frames[1]);
        tessera_ui_test_support::assert_eq!(key.x, words.x + last.width);
        tessera_ui_test_support::assert_eq!(key.y, words.y + words.height - last.height);
    }

    #[test]
    fn reorder_chord_stays_whole_in_german_and_english() {
        use tessera_ui::toolkit::{component::Look, layout::container_form, names::Text};
        let drawn = DrawnValues::DEFAULT;
        // No text line is lower than the body line of the table.
        let line = TranslationTable::text(&AppKitTable, Text::Body);
        let hint = container_form(
            &LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                wrap: true,
                gap: None,
                ..LayoutSpec::of(NodeKind::Group)
            },
            Look::Plain,
            false,
            &drawn,
        );
        let mut cards = [FlowCard {
            kind: NodeKind::Info,
            layout: LayoutSpec::of(NodeKind::Info),
        }; 7];
        cards[1].layout.inline_run = true;
        for language in ["de", "en"] {
            let text = tessera_i18n::Localizer::with_locale(language)
                .text("ui-layouts-reorder-hint-before-alt");
            // Synthetic advances keep the geometry independent of installed fonts.
            let prose = text.chars().count() as u32 * 6;
            for width in [320, 402] {
                let wrapped = prose > width;
                let words = if wrapped { 2 * line } else { line };
                let sizes = [prose.min(width), 24, 14, 24, 26, 24, 150];
                let frames = board_frames(
                    FlowCards {
                        hint,
                        cards: &cards,
                        margin: 0,
                        grid: None,
                    },
                    &AppKitTable,
                    &drawn,
                    width,
                    |index, _| Size {
                        width: sizes[index],
                        height: if index == 0 { words } else { line },
                    },
                    |index, _| {
                        (index == 0 && wrapped).then(|| Size {
                            width: prose - width,
                            height: line,
                        })
                    },
                );
                let x = if wrapped { prose - width } else { prose };
                let (x, y) = if x + 62 > width {
                    (0, words)
                } else {
                    (x, words - line)
                };
                for (frame, offset) in frames[1..4].iter().zip([0, 24, 38]) {
                    tessera_ui_test_support::assert_eq!((frame.x, frame.y), (x + offset, y));
                }
            }
        }
    }
}
