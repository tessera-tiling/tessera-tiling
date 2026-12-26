// SPDX-License-Identifier: GPL-3.0-or-later
//! Stack containers and the nodes made of titled stacks.

use objc2::rc::Retained;
use objc2_app_kit::{
    NSFont, NSImage, NSImageView, NSLayoutAttribute, NSLayoutConstraintOrientation,
    NSLayoutPriorityDefaultHigh, NSLayoutPriorityDefaultLow, NSLayoutPriorityRequired, NSSlider,
    NSStackView, NSStackViewDistribution, NSTextField, NSUserInterfaceLayoutDirection,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSEdgeInsets, NSString};
use tessera_ui::toolkit::component::{Level, Look, NodeKind, Symbol};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{
    Align, Axis, GiveWay, Inset, ShellFrame, SizeRule, Span, TranslationTable,
};
use tessera_ui::toolkit::names::{Color, Measure, Text};

use super::board::{TurningStack, WrapBoard, hint_of, wraps};
use super::controls::sf_symbol;
use super::factory::AppKitFactory;
use super::helpers::{give_way, priority, system_color};
use super::native::{Built, Native, Slot};
use super::peer::AppKitPeer;
use super::text::heading_level;
use crate::peers::helpers::{child, container};
use crate::preferences::widgets::{self};
use crate::preferences::widgets::{scroll, stack};
use tessera_ui::toolkit::layout::child_form;
use tessera_ui_tables::macos::{AppKitTable, font_size};

mod configure;
pub(in crate::peers) use configure::*;

impl AppKitFactory {
    /// The glyph that leads a node of `symbol`, as wide and high as an icon beside a line of text.
    pub(in crate::peers) fn level_glyph(
        &self,
        node: &ResolvedNode,
        symbol: Symbol,
    ) -> Retained<NSImageView> {
        let glyph = NSImageView::new(self.mtm);
        paint_glyph(&glyph, node, symbol);
        let side = f64::from(self.table.metric(Measure::IconSide));
        widgets::activate(&[
            glyph.widthAnchor().constraintEqualToConstant(side),
            glyph.heightAnchor().constraintEqualToConstant(side),
        ]);
        widgets::decorative(&glyph);
        glyph
    }
}

/// Draws the leading `glyph` of `node`: the system's symbol, tinted with the colour of its level.
/// A symbol with no system symbol of its own shows the glyph of the node's level.
pub(in crate::peers) fn paint_glyph(glyph: &NSImageView, node: &ResolvedNode, symbol: Symbol) {
    let level = match symbol {
        Symbol::Level(level) => level,
        _ => node.level,
    };
    let name = match symbol {
        Symbol::StatusGranted | Symbol::StatusDenied | Symbol::Warning | Symbol::Level(_) => symbol,
        _ => Symbol::Level(level),
    };
    let name = sf_symbol(name).expect("a level symbol has an SF symbol");
    let tint = match level {
        Level::Failure => system_color(Color::Danger),
        Level::Warning => system_color(Color::Warning),
        Level::Success => system_color(Color::Success),
        // The band under the glyph follows the appearance of its view, not that of the app.
        Level::Info => super::helpers::declared_color(super::controls::accent_rgb),
    };
    glyph.setImage(
        NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(name),
            None,
        )
        .as_deref(),
    );
    glyph.setContentTintColor(Some(&tint));
}

impl AppKitFactory {
    /// `view` as the node draws it: inside the card of the node's surface when the tree
    /// declares the node boxed (a list or a table), else itself. The card is as wide as its
    /// column and as tall as what it holds.
    fn boxed(&self, node: &ResolvedNode, view: Retained<NSStackView>) -> Retained<NSView> {
        if node.look != Look::Boxed {
            return Retained::into_super(view);
        }
        let card = self.list_card(node);
        widgets::pad_content(&card, &view, 0.0, 0.0);
        card
    }

    /// A node without a native control of its own that holds its children in a stack.
    pub(super) fn container(&mut self, node: &ResolvedNode, kind: NodeKind) -> AppKitPeer {
        // A page scrolls in the window that shows it; a list scrolls vertically in its frame,
        // and a table scrolls horizontally when its columns exceed its room.
        if kind == NodeKind::List && child(node).scrolls {
            return self.scrolled(node, kind);
        }
        if kind == NodeKind::Table && child(node).scrolls {
            return self.scrolled_table(node, kind);
        }
        let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        // A line that puts its buttons at one end takes them there when they are placed.
        if let Some(end) = container(node).buttons {
            self.scene
                .borrow_mut()
                .button_ends
                .insert(node.id.clone(), end);
        }
        if kind == NodeKind::Header && container(node).trail {
            self.scene.borrow_mut().trailing.insert(node.id.clone());
        }
        let built = Built::view(self.boxed(node, stack.clone())).with_slot(Slot::Stack(stack));
        self.peer(node, kind, built)
    }

    /// A table whose rows scroll horizontally when their columns exceed the available width,
    /// while keeping the full height of the rows.
    fn scrolled_table(&mut self, node: &ResolvedNode, kind: NodeKind) -> AppKitPeer {
        let rows = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        let scroll = scroll::horizontal_scroll_view(&rows, self.mtm);
        let table = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        stack::add_wide(&table, &scroll);
        let built = Built::view(self.boxed(node, table)).with_slot(Slot::Stack(rows));
        self.peer(node, kind, built)
    }

    /// A list whose rows scroll inside its frame: they are the document of a scroll view as
    /// tall as they are, up to the height the compact form caps the list at, and the children
    /// that stay at its foot stand under the scroll view, out of the scroll.
    fn scrolled(&mut self, node: &ResolvedNode, kind: NodeKind) -> AppKitPeer {
        let gap = hint_of(node)
            .and_then(|hint| hint.gap)
            .map_or(0.0, |name| f64::from(self.table.spacing(name)));
        let rows = stack::stack(self.mtm, stack::Axis::Vertical, gap);
        // The rows are as tall as they are, against the pull of the scroll view's height: the
        // room the list has past them stays under its foot, as the core places what stays at
        // the foot right after the rows.
        rows.setHuggingPriority_forOrientation(
            NSLayoutPriorityDefaultHigh,
            NSLayoutConstraintOrientation::Vertical,
        );
        let sticky = stack::stack(self.mtm, stack::Axis::Vertical, gap);
        // The foot shows once a child stays in it, so an empty one keeps no gap.
        sticky.setHidden(true);
        let scroll = scroll::scroll_view(&rows, self.mtm);
        let list = stack::stack(self.mtm, stack::Axis::Vertical, gap);
        stack::add_wide(&list, &scroll);
        stack::add_wide(&list, &sticky);
        let tall = scroll
            .heightAnchor()
            .constraintEqualToAnchor(&rows.heightAnchor());
        // Under the cap the rows give way, never the children at the foot.
        tall.setPriority(NSLayoutPriorityDefaultHigh - 1.0);
        tall.setActive(true);
        if let Some(cap) = node
            .layout
            .max_height
            .or(child(node).compact_max_height.filter(|_| node.compact))
        {
            list.heightAnchor()
                .constraintLessThanOrEqualToConstant(f64::from(cap))
                .setActive(true);
        }
        let built = Built::view(self.boxed(node, list)).with_slot(Slot::Scrolled { rows, sticky });
        self.peer(node, kind, built)
    }

    /// A stack led by a label that shows the node's own text; the children follow the label.
    pub(super) fn titled(&mut self, node: &ResolvedNode, kind: NodeKind) -> AppKitPeer {
        // The title of a group or of a heading line is a heading at the level the node declares;
        // any other text is body text, in the weight the node declares when it is applied.
        let label = match heading_level(node) {
            Some(level) => widgets::heading_with_level(
                self.mtm,
                "",
                font_size(Text::Heading),
                level,
                super::text::heading_weight(node, level),
            ),
            None => widgets::label(self.mtm, "", false),
        };
        // A group that trails its parts after its own text is a titled row, as the core says.
        let titled_row = kind == NodeKind::ListRow
            || (kind == NodeKind::Group && container(node).trail && node.text.is_some());
        let stack = if titled_row {
            Retained::into_super(TurningStack::new(self.mtm, &label))
        } else if kind == NodeKind::Banner {
            Retained::into_super(super::band::BandStack::new(self.mtm))
        } else if kind == NodeKind::Toast {
            Retained::into_super(super::pill::PillStack::new(self.mtm))
        } else {
            stack::stack(self.mtm, stack::Axis::Vertical, 0.0)
        };
        label.setHidden(true);
        // A note is drawn in the size of the role it declares, the line the core lays it out
        // on: its help lines are smaller than the title they stand under.
        if kind == NodeKind::Note
            && let Some(role) = child(node).text.filter(|role| *role != Text::Body)
        {
            label.setFont(Some(&NSFont::systemFontOfSize(font_size(role))));
        }
        // The text gives way to the controls beside it, and wraps where it ends. An info part
        // of a row (a unit after a number) is one of those controls and never gives way: the
        // row's title gives way first, even past the least width it asks for at 999.
        label.setContentCompressionResistancePriority_forOrientation(
            if self.row_part(node, kind) {
                NSLayoutPriorityRequired
            // An info beside a note that takes the room (the verdict's `what`) keeps its width
            // past the 251 at which that note grows (`place`), or the note squeezes it.
            // So does the heading of a list beside a hint that takes the room.
            } else if (kind == NodeKind::Info && !titled_row && heading_level(node).is_none())
                || node.look == Look::Headed
            {
                252.0
            } else {
                priority(&self.table, Measure::RowTextCompressionResistance)
            },
            NSLayoutConstraintOrientation::Horizontal,
        );
        // The text is as wide as it draws, above the stack's trailing pin (250) and above the
        // 251 at which a part of the same line grows into the room (`place`): the room after
        // it stays after it, and the text's width and that part's growth do not tie.
        if !titled_row {
            label.setContentHuggingPriority_forOrientation(
                252.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        // It gives way, but never to a sliver: a long text keeps room to wrap in, as far as the
        // node declares it.
        if let Some(least) = child(node).min_width_name {
            let room = label
                .widthAnchor()
                .constraintGreaterThanOrEqualToConstant(f64::from(self.table.metric(least)));
            room.setPriority(give_way(GiveWay::Never));
            room.setActive(true);
        }
        // A note is as wide as its text: in a line that is wider (a line of a verdict), the room
        // after it stays after it. A note that takes a part of the room grows into it.
        if kind == NodeKind::Note && child(node).size != SizeRule::Fill {
            stack.setHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultHigh,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        // A note that takes the room stretches and shrinks before the text beside it in its
        // line, so that text keeps its width and the two never tie (`Fill` distribution).
        if kind == NodeKind::Note && child(node).size == SizeRule::Fill {
            stack.setHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultLow - 1.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
            label.setContentCompressionResistancePriority_forOrientation(
                NSLayoutPriorityDefaultLow - 2.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
            // Its text wraps in the room the line gives: it stretches with the stack, so the
            // stack's width and the text's own wish do not tie.
            label.setContentHuggingPriority_forOrientation(
                251.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        // The text is as high as it draws, above the stack's own pins (751): the stack takes
        // its height from the text and the two never tie.
        label.setContentHuggingPriority_forOrientation(
            NSLayoutPriorityDefaultHigh + 2.0,
            NSLayoutConstraintOrientation::Vertical,
        );
        // The stack is as high as its text: above the line's own edge pins (250), so the room
        // under it stays under it and no second layout fits the line.
        stack.setHuggingPriority_forOrientation(
            NSLayoutPriorityDefaultHigh + 1.0,
            NSLayoutConstraintOrientation::Vertical,
        );
        // A row of a drawn look (a row of a rule) is never shorter than the look's least height.
        if let Some(least) = hint_of(node).and_then(|hint| hint.min_height) {
            stack
                .heightAnchor()
                .constraintGreaterThanOrEqualToConstant(f64::from(least))
                .setActive(true);
        }
        stack.addArrangedSubview(&label);
        if kind == NodeKind::Note && child(node).size == SizeRule::Fill {
            // The stack is as wide as that text unless the line gives it more (`place`, 251):
            // AppKit's own pin to the text's end drops away once the text hugs above the stack.
            let fit = stack
                .trailingAnchor()
                .constraintEqualToAnchor(&label.trailingAnchor());
            fit.setPriority(NSLayoutPriorityDefaultLow);
            fit.setActive(true);
        }
        // A line that takes its column wraps where the column ends when that is before the cap
        // above: the lines its height holds follow the width the column gives.
        if child(node).wrap_at.is_some() && child(node).size == SizeRule::Fill {
            label
                .widthAnchor()
                .constraintLessThanOrEqualToAnchor(&stack.widthAnchor())
                .setActive(true);
        }
        // A banner leads with the glyph of its symbol: the system's symbol, tinted with the
        // colour of its level.
        if kind == NodeKind::Banner
            && let Some(symbol) = node.symbol
        {
            let glyph = self.level_glyph(node, symbol);
            if headed_column(node) {
                // Over the title and the line under it: the glyph stands before the column,
                // centred on it, in the room the stack leaves at its start.
                glyph.setTranslatesAutoresizingMaskIntoConstraints(false);
                stack.addSubview(&glyph);
                let gap = if node.look == Look::StatusBanner {
                    f64::from(node.drawn.banner_icon_gap)
                } else {
                    hint_of(node)
                        .and_then(|hint| hint.gap)
                        .map_or(0.0, |name| f64::from(self.table.spacing(name)))
                };
                widgets::activate(&[
                    glyph
                        .trailingAnchor()
                        .constraintEqualToAnchor_constant(&label.leadingAnchor(), -gap),
                    glyph
                        .centerYAnchor()
                        .constraintEqualToAnchor(&stack.centerYAnchor()),
                ]);
            } else {
                stack.insertArrangedSubview_atIndex(&glyph, 0);
            }
        }
        // The sign of a reason stands before its first word, in the room the core keeps for it.
        if kind == NodeKind::Note
            && let Some(symbol @ Symbol::Level(_)) = node.symbol
        {
            let sign = self.level_glyph(node, symbol);
            sign.setTranslatesAutoresizingMaskIntoConstraints(false);
            stack.addSubview(&sign);
            let room = tessera_ui::toolkit::layout::sign_room(kind, node.symbol, &self.table);
            widgets::activate(&[
                sign.leadingAnchor()
                    .constraintEqualToAnchor(&stack.leadingAnchor()),
                sign.topAnchor().constraintEqualToAnchor(&label.topAnchor()),
                stack
                    .bottomAnchor()
                    .constraintGreaterThanOrEqualToAnchor(&sign.bottomAnchor()),
                label
                    .leadingAnchor()
                    .constraintEqualToAnchor_constant(&stack.leadingAnchor(), f64::from(room)),
            ]);
        }
        if let Some(inset) = child(node).title_inset {
            // The title of a group stands in from the cards under it.
            label
                .leadingAnchor()
                .constraintEqualToAnchor_constant(
                    &stack.leadingAnchor(),
                    f64::from(self.table.spacing(inset)),
                )
                .setActive(true);
        }
        // A group whose children wrap has a board under its title: the board lays the cards
        // out in lines itself, as wide as the column of the group.
        let slot = if kind == NodeKind::Group && wraps(node) {
            // The board follows the node for the gap between its cards; it stands in the band
            // under the title with no gap of its own, as the cards keep their own margin.
            let board = WrapBoard::new(self.mtm);
            board.follow(node);
            stack.addArrangedSubview(&board);
            board
                .widthAnchor()
                .constraintEqualToAnchor(&stack.widthAnchor())
                .setActive(true);
            // A part that takes a line of its own in the compact form is the trailing part of
            // the wide line: it keeps the width of its cards, and the words beside it wrap.
            if child_form(&node.layout, true).form_span == Span::Full {
                board.keep_line();
            }
            Slot::Wrapped { board }
        } else {
            Slot::Titled(stack.clone())
        };
        let card = (node.look == Look::Boxed).then(|| self.boxed(node, stack.clone()));
        let built = Built {
            native: Native::Titled {
                outer: stack.clone(),
                label,
                text: matches!(kind, NodeKind::Note | NodeKind::Banner),
                card,
            },
            slot: Some(slot),
            owner: None,
        };
        self.peer(node, kind, built)
    }

    /// An info part of a row (a unit after a number): one of the row's controls, which never
    /// gives way to the row's text.
    pub(super) fn row_part(&self, node: &ResolvedNode, kind: NodeKind) -> bool {
        kind == NodeKind::Info
            && node.parent.as_ref().is_some_and(|parent| {
                self.scene
                    .borrow()
                    .made
                    .iter()
                    .any(|record| record.id == *parent && record.kind == NodeKind::ListRow)
            })
    }

    pub(super) fn realize_header(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let peer = self.container(node, NodeKind::Header);
        // A header with a text is never shorter than that line. The core lays the header out
        // at its own height (its band is what it holds), so it hugs that height past every part
        // that only takes the room left (a part of a window column hugs under 250).
        if let (Some(text), Some(view)) = (child(node).text, peer.native.outer()) {
            view.setTranslatesAutoresizingMaskIntoConstraints(false);
            view.heightAnchor()
                .constraintGreaterThanOrEqualToConstant(self.table.text(text))
                .setActive(true);
        }
        if child(node).size == SizeRule::Intrinsic
            && let Some(stack) = peer
                .native
                .outer()
                .and_then(|view| view.downcast_ref::<NSStackView>())
        {
            stack.setHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultLow + 1.0,
                NSLayoutConstraintOrientation::Vertical,
            );
        }
        peer
    }
}
